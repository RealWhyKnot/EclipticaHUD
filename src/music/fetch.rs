use super::decode::opus_cache_window;
use super::id::is_youtube_id;
use super::resolve::{ResolveError, Resolved, host, resolve};
use super::tracks::{VideoId, all, cache_window};
use crate::update::system_command;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tracing::debug;

const HOSTED_BASE: &str = "https://ecliptica.whyknot.dev/music";
const MAX_DOWNLOAD_BYTES: &str = "60000000";
const CONNECT_TIMEOUT_SECS: &str = "15";
const DOWNLOAD_TIMEOUT_SECS: &str = "180";
const DOWNLOAD_POLL: Duration = Duration::from_millis(100);
const STALE_PART: Duration = Duration::from_mins(10);
const MAX_TOP_BOXES: usize = 256;
const MAX_MOOV_BYTES: u64 = 4 * 1024 * 1024;
const MAX_MP4_DEPTH: usize = 8;

static NEXT_PART: AtomicU64 = AtomicU64::new(0);
static CACHE_GATE: Mutex<()> = Mutex::new(());

pub(super) fn with_cache_lock<Out>(action: impl FnOnce() -> Out) -> Out {
    let _guard = CACHE_GATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    action()
}

#[derive(Debug)]
pub(crate) enum FetchError {
    NoFolder,
    Disk(std::io::Error),
    Resolve(ResolveError),
    Download(Option<i32>),
    NotMedia,
    Cancelled,
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::NoFolder => write!(formatter, "there's no app data folder"),
            FetchError::Disk(error) => write!(formatter, "couldn't write the cache ({error})"),
            FetchError::Resolve(error) => write!(formatter, "{error}"),
            FetchError::Download(Some(code)) => {
                write!(formatter, "download failed (curl exit {code})")
            }
            FetchError::Download(None) => write!(formatter, "download couldn't start"),
            FetchError::NotMedia => write!(formatter, "download wasn't an audio file"),
            FetchError::Cancelled => write!(formatter, "download was cancelled"),
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub(crate) fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

pub(crate) fn cache_directory() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(base).join("EclipticaHUD").join("music"))
}

pub(crate) fn cached(directory: &Path, id: VideoId) -> PathBuf {
    directory.join(format!("{id}.m4a"))
}

pub(crate) fn cached_opus(directory: &Path, id: &str) -> PathBuf {
    directory.join(format!("{id}.opus"))
}

pub(crate) fn is_opus_cached(directory: &Path, id: &str) -> bool {
    let path = cached_opus(directory, id);
    opus_cache_window(&path).is_some_and(|window| window.covers(cache_window(id)))
}

pub(crate) fn cached_ready(directory: &Path, id: VideoId) -> Option<PathBuf> {
    if is_opus_cached(directory, id.as_str()) {
        return Some(cached_opus(directory, id.as_str()));
    }
    let m4a = cached(directory, id);
    is_media(&m4a).then_some(m4a)
}

fn hosted_url(id: &str) -> Option<String> {
    is_youtube_id(id).then(|| format!("{HOSTED_BASE}/{id}.m4a"))
}

pub(crate) fn is_media(path: &Path) -> bool {
    let mut head = [0u8; 8];
    std::fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut head))
        .is_ok()
        && &head[4..8] == b"ftyp"
}

fn is_stale(entry: &std::fs::DirEntry) -> bool {
    entry
        .metadata()
        .and_then(|metadata| metadata.modified())
        .is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age >= STALE_PART))
}

pub(crate) fn sweep_parts(directory: &Path) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if is_stale(&entry)
            && path
                .extension()
                .is_some_and(|extension| extension == "part")
        {
            let _ = std::fs::remove_file(&path);
        }
    }
}

struct Mp4TopBox {
    box_type: [u8; 4],
    payload_len: u64,
    next: u64,
}

fn read_top_mp4_box(file: &mut std::fs::File, offset: u64, file_len: u64) -> Option<Mp4TopBox> {
    let remaining = file_len.checked_sub(offset)?;
    if remaining < 8 {
        return None;
    }
    let mut header = [0_u8; 8];
    file.read_exact(&mut header).ok()?;
    let size32 = u32::from_be_bytes([header[0], header[1], header[2], header[3]]);
    let box_type = [header[4], header[5], header[6], header[7]];
    let (header_len, total_size) = match size32 {
        0 => (8_u64, remaining),
        1 => {
            if remaining < 16 {
                return None;
            }
            let mut extended = [0_u8; 8];
            file.read_exact(&mut extended).ok()?;
            let large = u64::from_be_bytes(extended);
            if large < 16 {
                return None;
            }
            (16_u64, large)
        }
        2..=7 => return None,
        size => (8_u64, u64::from(size)),
    };
    let next = offset.checked_add(total_size)?;
    if next > file_len {
        return None;
    }
    let payload_len = total_size.checked_sub(header_len)?;
    Some(Mp4TopBox {
        box_type,
        payload_len,
        next,
    })
}

fn next_mp4_box(data: &[u8]) -> Option<([u8; 4], &[u8], &[u8])> {
    let header: [u8; 8] = data.get(..8)?.try_into().ok()?;
    let size32 = u32::from_be_bytes([header[0], header[1], header[2], header[3]]);
    let box_type = [header[4], header[5], header[6], header[7]];
    let (header_len, total_size) = match size32 {
        0 => (8_usize, data.len()),
        1 => {
            let extended: [u8; 8] = data.get(8..16)?.try_into().ok()?;
            let large = usize::try_from(u64::from_be_bytes(extended)).ok()?;
            if large < 16 {
                return None;
            }
            (16_usize, large)
        }
        2..=7 => return None,
        size => (8_usize, usize::try_from(size).ok()?),
    };
    let (box_bytes, rest) = data.split_at_checked(total_size)?;
    let payload = box_bytes.get(header_len..)?;
    Some((box_type, payload, rest))
}

fn scan_mp4_boxes(mut data: &[u8], containers: &[[u8; 4]], depth: usize) -> bool {
    if depth >= MAX_MP4_DEPTH {
        return false;
    }
    while let Some((box_type, payload, rest)) = next_mp4_box(data) {
        if let Some((expected, nested)) = containers.split_first() {
            if &box_type == expected && scan_mp4_boxes(payload, nested, depth + 1) {
                return true;
            }
        } else if &box_type == b"hdlr" && payload.get(8..12) == Some(b"vide".as_slice()) {
            return true;
        }
        data = rest;
    }
    false
}

fn has_video_track(path: &Path) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let Ok(metadata) = file.metadata() else {
        return false;
    };
    let file_len = metadata.len();
    let mut offset = 0_u64;
    for _ in 0..MAX_TOP_BOXES {
        let Some(top_box) = read_top_mp4_box(&mut file, offset, file_len) else {
            return false;
        };
        if &top_box.box_type == b"moov" {
            if top_box.payload_len > MAX_MOOV_BYTES {
                return false;
            }
            let Ok(moov_len) = usize::try_from(top_box.payload_len) else {
                return false;
            };
            let mut moov = vec![0_u8; moov_len];
            if file.read_exact(&mut moov).is_err() {
                return false;
            }
            return scan_mp4_boxes(&moov, &[*b"trak", *b"mdia"], 0);
        }
        offset = top_box.next;
        if offset >= file_len || file.seek(SeekFrom::Start(offset)).is_err() {
            return false;
        }
    }
    false
}

fn should_prune_cache_file(directory: &Path, path: &Path, name: &str, active: &[VideoId]) -> bool {
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return false;
    };
    if !is_youtube_id(stem) {
        return false;
    }
    let is_active = active.iter().any(|id| id == stem);
    match extension {
        "opus" => {
            !is_active
                || !opus_cache_window(path).is_some_and(|window| window.covers(cache_window(stem)))
        }
        "m4a" => {
            if !is_active || is_opus_cached(directory, stem) {
                return true;
            }
            if has_video_track(path) {
                debug!("{stem} cache file has a video track, pruning for re-fetch");
                return true;
            }
            false
        }
        "mp4" | "webm" | "ogg" => true,
        _ => false,
    }
}

pub(crate) fn prune_unused(directory: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return false;
    };
    let active = all();
    if active.is_empty() {
        return false;
    }
    let mut removed = false;
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|file_type| file_type.is_file()) {
            continue;
        }
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|file_name| file_name.to_str()) else {
            continue;
        };
        if should_prune_cache_file(directory, &path, name, &active)
            && std::fs::remove_file(&path).is_ok()
        {
            removed = true;
        }
    }
    removed
}

fn is_cache_audio_file(name: &str) -> bool {
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return false;
    };
    if extension == "part" {
        return true;
    }
    is_youtube_id(stem) && matches!(extension, "m4a" | "mp4" | "webm" | "opus" | "ogg")
}

pub(crate) fn cache_size_bytes(directory: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|file_type| file_type.is_file()) {
            continue;
        }
        let Some(name) = entry.file_name().into_string().ok() else {
            continue;
        };
        if is_cache_audio_file(&name)
            && let Ok(metadata) = entry.metadata()
        {
            total = total.saturating_add(metadata.len());
        }
    }
    total
}

pub(crate) fn clear_cache_dir(directory: &Path) -> u64 {
    with_cache_lock(|| {
        let Ok(entries) = std::fs::read_dir(directory) else {
            return 0;
        };
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|file_type| file_type.is_file()) {
                continue;
            }
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|file_name| file_name.to_str()) else {
                continue;
            };
            if is_cache_audio_file(name) {
                let _ = std::fs::remove_file(&path);
            }
        }
        cache_size_bytes(directory)
    })
}

fn curl_config(url: &str) -> String {
    let escaped = url.replace('\\', "\\\\").replace('"', "\\\"");
    format!("url = \"{escaped}\"\n")
}

fn download(url: &str, part: &Path, cancel: &Cancel) -> Result<(), FetchError> {
    let mut child = system_command("curl.exe")
        .args([
            "-fsSL",
            "--proto",
            "=https,http",
            "--proto-redir",
            "=https,http",
        ])
        .args([
            "--connect-timeout",
            CONNECT_TIMEOUT_SECS,
            "--max-time",
            DOWNLOAD_TIMEOUT_SECS,
            "--max-filesize",
            MAX_DOWNLOAD_BYTES,
        ])
        .args(["-K", "-", "-o"])
        .arg(part)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| {
            debug!("curl didn't start: {error}");
            FetchError::Download(None)
        })?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(curl_config(url).as_bytes());
    }
    loop {
        if let Some(status) = child.try_wait().map_err(FetchError::Disk)? {
            return if status.success() {
                Ok(())
            } else {
                Err(FetchError::Download(status.code()))
            };
        }
        if cancel.is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(FetchError::Cancelled);
        }
        std::thread::sleep(DOWNLOAD_POLL);
    }
}

fn download_to_cache(
    directory: &Path,
    id: VideoId,
    path: &Path,
    url: &str,
    cancel: &Cancel,
    mut downloader: impl FnMut(&str, &Path, &Cancel) -> Result<(), FetchError>,
) -> Result<(), FetchError> {
    if cancel.is_cancelled() {
        return Err(FetchError::Cancelled);
    }
    let serial = NEXT_PART.fetch_add(1, Ordering::Relaxed);
    let part = directory.join(format!("{id}.{}.{serial}.part", std::process::id()));
    let fetched = downloader(url, &part, cancel).and_then(|()| {
        if !is_media(&part) {
            return Err(FetchError::NotMedia);
        }
        with_cache_lock(|| {
            if cancel.is_cancelled() {
                return Err(FetchError::Cancelled);
            }
            match std::fs::rename(&part, path) {
                Ok(()) => Ok(()),
                Err(_) if is_media(path) => Ok(()),
                Err(error) => Err(FetchError::Disk(error)),
            }
        })
    });
    if part.exists() {
        let _ = std::fs::remove_file(&part);
    }
    if cancel.is_cancelled() {
        return Err(FetchError::Cancelled);
    }
    fetched
}

fn replace_cache_file(part: &Path, path: &Path) -> Result<(), FetchError> {
    let serial = NEXT_PART.fetch_add(1, Ordering::Relaxed);
    let backup = path.with_extension(format!("m4a.{}.{serial}.part", std::process::id()));
    let has_backup = std::fs::rename(path, &backup).is_ok();
    match std::fs::rename(part, path) {
        Ok(()) => {
            if has_backup {
                let _ = std::fs::remove_file(&backup);
            }
            Ok(())
        }
        Err(error) => {
            if has_backup {
                let _ = std::fs::rename(&backup, path);
            }
            Err(FetchError::Disk(error))
        }
    }
}

fn refresh_hosted_audio(
    directory: &Path,
    id: VideoId,
    path: &Path,
    url: &str,
    cancel: &Cancel,
    mut downloader: impl FnMut(&str, &Path, &Cancel) -> Result<(), FetchError>,
) -> Result<(), FetchError> {
    if cancel.is_cancelled() {
        return Err(FetchError::Cancelled);
    }
    let serial = NEXT_PART.fetch_add(1, Ordering::Relaxed);
    let part = directory.join(format!("{id}.{}.{serial}.part", std::process::id()));
    let refreshed = downloader(url, &part, cancel).and_then(|()| {
        if !is_media(&part) || has_video_track(&part) {
            return Err(FetchError::NotMedia);
        }
        with_cache_lock(|| {
            if cancel.is_cancelled() {
                return Err(FetchError::Cancelled);
            }
            replace_cache_file(&part, path)
        })
    });
    if part.exists() {
        let _ = std::fs::remove_file(&part);
    }
    if cancel.is_cancelled() {
        return Err(FetchError::Cancelled);
    }
    refreshed
}

fn fetch_with(
    directory: &Path,
    id: VideoId,
    cancel: &Cancel,
    mut downloader: impl FnMut(&str, &Path, &Cancel) -> Result<(), FetchError>,
    lookup: impl FnOnce(VideoId, &Cancel) -> Result<Resolved, ResolveError>,
) -> Result<PathBuf, FetchError> {
    if let Some(ready) = with_cache_lock(|| cached_ready(directory, id)) {
        return Ok(ready);
    }
    let path = cached(directory, id);
    if cancel.is_cancelled() {
        return Err(FetchError::Cancelled);
    }
    std::fs::create_dir_all(directory).map_err(FetchError::Disk)?;
    if let Some(url) = hosted_url(id.as_str()) {
        match download_to_cache(directory, id, &path, &url, cancel, &mut downloader) {
            Ok(()) => {
                if has_video_track(&path) {
                    debug!("{id} hosted download had a video track, retrying audio-only");
                    let retry_url = format!("{url}?audio=1");
                    match refresh_hosted_audio(
                        directory,
                        id,
                        &path,
                        &retry_url,
                        cancel,
                        &mut downloader,
                    ) {
                        Ok(()) => {}
                        Err(FetchError::Cancelled) => return Err(FetchError::Cancelled),
                        Err(error) => {
                            debug!("{id} audio-only retry failed ({error}), keeping hosted file");
                        }
                    }
                }
                debug!("{id} fetched from {}", host(&url));
                return Ok(path);
            }
            Err(FetchError::Cancelled) => return Err(FetchError::Cancelled),
            Err(error @ (FetchError::Disk(_) | FetchError::Download(None))) => return Err(error),
            Err(error) => {
                debug!(
                    "{id} direct download from {} failed ({error}), falling back to vrcresolver",
                    host(&url)
                );
            }
        }
    }
    let resolved = match lookup(id, cancel) {
        Ok(resolved) => resolved,
        Err(ResolveError::Cancelled) => return Err(FetchError::Cancelled),
        Err(_) if cancel.is_cancelled() => return Err(FetchError::Cancelled),
        Err(error) => return Err(FetchError::Resolve(error)),
    };
    if cancel.is_cancelled() {
        return Err(FetchError::Cancelled);
    }
    debug!(
        "{id} resolved via {:?} on {}",
        resolved.via,
        host(&resolved.url)
    );
    download_to_cache(directory, id, &path, &resolved.url, cancel, downloader).map(|()| path)
}

pub(crate) fn fetch(directory: &Path, id: VideoId, cancel: &Cancel) -> Result<PathBuf, FetchError> {
    fetch_with(directory, id, cancel, download, resolve)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curl_config_quotes_the_url() {
        assert_eq!(
            curl_config(r#"https://a.example/x?q="1"\2"#),
            "url = \"https://a.example/x?q=\\\"1\\\"\\\\2\"\n"
        );
    }

    #[test]
    fn only_files_with_an_mp4_header_count_as_cached() {
        let directory = std::env::temp_dir().join(format!("ehud-music-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("temp dir is writable");
        let good = directory.join("good.m4a");
        let bad = directory.join("bad.m4a");
        let short = directory.join("short.m4a");
        std::fs::write(&good, b"\0\0\0\x18ftypdash").expect("temp file is writable");
        std::fs::write(&bad, b"<html>error</html>").expect("temp file is writable");
        std::fs::write(&short, b"ftyp").expect("temp file is writable");
        assert!(is_media(&good));
        assert!(!is_media(&bad));
        assert!(!is_media(&short));
        assert!(!is_media(&directory.join("missing.m4a")));
        for path in [&good, &bad, &short] {
            std::fs::remove_file(path).expect("temp file was created above");
        }
        std::fs::remove_dir(&directory).expect("temp dir is empty");
    }

    #[test]
    fn a_fresh_part_file_survives_the_sweep() {
        let directory =
            std::env::temp_dir().join(format!("ehud-music-sweep-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("temp dir is writable");
        let part = directory.join("abc.1.0.part");
        std::fs::write(&part, b"partial").expect("temp file is writable");
        sweep_parts(&directory);
        assert!(part.exists());
        std::fs::remove_file(&part).expect("temp file was created above");
        std::fs::remove_dir(&directory).expect("temp dir is empty");
    }

    #[test]
    fn prune_unused_removes_only_unknown_youtube_m4a_files() {
        let directory =
            std::env::temp_dir().join(format!("ehud-music-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(directory.join("nested")).expect("temp dir is writable");
        let active = directory.join("_ysPpT7-f4o.m4a");
        let obsolete = directory.join("lhuJa0xypYc.m4a");
        let custom = directory.join("custom_track.m4a");
        let fresh_part = directory.join("lhuJa0xypYc.1.0.part");
        let note = directory.join("readme.txt");
        for file in [&active, &obsolete, &custom, &fresh_part, &note] {
            std::fs::write(file, b"data").expect("temp file is writable");
        }
        prune_unused(&directory);
        assert!(active.exists());
        assert!(!obsolete.exists());
        assert!(custom.exists());
        assert!(fresh_part.exists());
        assert!(note.exists());
        assert!(directory.join("nested").exists());
        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn a_cancel_is_seen_by_every_copy() {
        let cancel = Cancel::default();
        let copy = cancel.clone();
        assert!(!copy.is_cancelled());
        cancel.cancel();
        assert!(copy.is_cancelled());
    }

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(name: &str) -> TestDir {
            let path =
                std::env::temp_dir().join(format!("ehud-music-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("temp dir is writable");
            TestDir(path)
        }

        fn has_parts(&self) -> bool {
            std::fs::read_dir(&self.0)
                .expect("temp dir is readable")
                .flatten()
                .any(|entry| {
                    entry
                        .path()
                        .extension()
                        .is_some_and(|extension| extension == "part")
                })
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn hosted_url_formats_valid_ids_and_rejects_invalid_ones() {
        assert_eq!(
            hosted_url("VKfyq_hOL0c").as_deref(),
            Some("https://ecliptica.whyknot.dev/music/VKfyq_hOL0c.m4a")
        );
        assert_eq!(
            hosted_url("_ysPpT7-f4o").as_deref(),
            Some("https://ecliptica.whyknot.dev/music/_ysPpT7-f4o.m4a")
        );
        for invalid in [
            "short",
            "too_long_123",
            "../etc/pass",
            "bad id here",
            "a/b/c/d/e/f",
        ] {
            assert_eq!(hosted_url(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn hosted_download_succeeds_without_calling_resolver() {
        let directory = TestDir::new("hosted-ok");
        let cancel = Cancel::default();
        let mut requested = Vec::new();
        let result = fetch_with(
            &directory.0,
            VideoId::new("VKfyq_hOL0c"),
            &cancel,
            |url, part, _| {
                requested.push(url.to_string());
                std::fs::write(part, b"\0\0\0\x18ftypdash").expect("part is writable");
                Ok(())
            },
            |_, _| panic!("resolver should not run when hosted download succeeds"),
        );
        let path = result.expect("hosted download should succeed");
        assert_eq!(path, cached(&directory.0, VideoId::new("VKfyq_hOL0c")));
        assert!(is_media(&path));
        assert!(!directory.has_parts());
        assert_eq!(
            requested,
            vec!["https://ecliptica.whyknot.dev/music/VKfyq_hOL0c.m4a"]
        );
    }

    #[test]
    fn cancelled_hosted_download_does_not_fall_back_to_resolver() {
        let directory = TestDir::new("hosted-cancel");
        let cancel = Cancel::default();
        let result = fetch_with(
            &directory.0,
            VideoId::new("VKfyq_hOL0c"),
            &cancel,
            |_, part, token| {
                std::fs::write(part, b"partial").expect("part is writable");
                token.cancel();
                Err(FetchError::Cancelled)
            },
            |_, _| panic!("resolver should not run after cancellation"),
        );
        assert!(matches!(result, Err(FetchError::Cancelled)));
        assert!(!cached(&directory.0, VideoId::new("VKfyq_hOL0c")).exists());
        assert!(!directory.has_parts());

        let pre_cancelled = Cancel::default();
        pre_cancelled.cancel();
        let result = fetch_with(
            &directory.0,
            VideoId::new("VKfyq_hOL0c"),
            &pre_cancelled,
            |_, _, _| panic!("download should not start when already cancelled"),
            |_, _| panic!("resolver should not start when already cancelled"),
        );
        assert!(matches!(result, Err(FetchError::Cancelled)));
    }

    #[test]
    fn hosted_error_and_non_media_fall_back_to_resolver_and_clean_parts() {
        use super::super::resolve::Via;

        for (name, hosted_outcome) in [
            ("fallback-404", Err(FetchError::Download(Some(22)))),
            ("fallback-html", Ok(b"<html>not found</html>".as_slice())),
        ] {
            let directory = TestDir::new(name);
            let cancel = Cancel::default();
            let mut urls = Vec::new();
            let result = fetch_with(
                &directory.0,
                VideoId::new("Sqhi0qWnftk"),
                &cancel,
                |url, part, _| {
                    urls.push(url.to_string());
                    if urls.len() == 1 {
                        match hosted_outcome {
                            Ok(bytes) => {
                                std::fs::write(part, bytes).expect("part is writable");
                                Ok(())
                            }
                            Err(FetchError::Download(code)) => {
                                std::fs::write(part, b"partial").expect("part is writable");
                                Err(FetchError::Download(code))
                            }
                            Err(_) => unreachable!(),
                        }
                    } else {
                        std::fs::write(part, b"\0\0\0\x18ftypM4A ").expect("part is writable");
                        Ok(())
                    }
                },
                |id, _| {
                    assert_eq!(id, "Sqhi0qWnftk");
                    Ok(Resolved {
                        url: "https://fallback.example/audio.m4a".to_string(),
                        via: Via::Mesh,
                    })
                },
            );
            let path = result.expect("fallback download should succeed");
            assert_eq!(path, cached(&directory.0, VideoId::new("Sqhi0qWnftk")));
            assert!(is_media(&path));
            assert!(!directory.has_parts());
            assert_eq!(
                urls,
                vec![
                    "https://ecliptica.whyknot.dev/music/Sqhi0qWnftk.m4a",
                    "https://fallback.example/audio.m4a",
                ]
            );
        }
    }

    #[test]
    fn concurrent_cancel_during_hosted_failure_skips_resolver() {
        let directory = TestDir::new("hosted-cancel-race");
        let cancel = Cancel::default();
        let result = fetch_with(
            &directory.0,
            VideoId::new("Sqhi0qWnftk"),
            &cancel,
            |_, part, token| {
                std::fs::write(part, b"partial").expect("part is writable");
                token.cancel();
                Err(FetchError::Download(Some(22)))
            },
            |_, _| panic!("resolver should not run once cancelled"),
        );
        assert!(matches!(result, Err(FetchError::Cancelled)));
        assert!(!directory.has_parts());
    }

    #[test]
    fn real_curl_download_handles_404_and_valid_media_over_loopback() {
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").expect("loopback listener binds");
        let address = listener.local_addr().expect("listener has local addr");
        let server = std::thread::spawn(move || {
            for response in [
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\nConnection: close\r\n\r\nnot found"
                    .as_slice(),
                b"HTTP/1.1 200 OK\r\nContent-Length: 12\r\nConnection: close\r\n\r\n\0\0\0\x18ftypM4A "
                    .as_slice(),
            ] {
                let (mut stream, _) = listener.accept().expect("client connects");
                let mut request = [0u8; 512];
                let _ = stream.read(&mut request);
                stream.write_all(response).expect("response writes");
                stream.flush().expect("response flushes");
            }
        });

        let directory = TestDir::new("loopback-curl");
        let cancel = Cancel::default();
        let miss_url = format!("http://{address}/missing.m4a");
        let hit_url = format!("http://{address}/hit.m4a");
        let path = cached(&directory.0, VideoId::new("VKfyq_hOL0c"));

        let miss = download_to_cache(
            &directory.0,
            VideoId::new("VKfyq_hOL0c"),
            &path,
            &miss_url,
            &cancel,
            download,
        );
        assert!(matches!(miss, Err(FetchError::Download(Some(22)))));
        assert!(!path.exists());
        assert!(!directory.has_parts());

        let hit = download_to_cache(
            &directory.0,
            VideoId::new("VKfyq_hOL0c"),
            &path,
            &hit_url,
            &cancel,
            download,
        );
        assert!(hit.is_ok());
        assert!(is_media(&path));
        assert!(!directory.has_parts());

        server.join().expect("loopback server exits cleanly");
    }

    fn mp4_box(box_type: [u8; 4], payload: &[u8]) -> Vec<u8> {
        let size = u32::try_from(8 + payload.len()).expect("test box fits in u32");
        let mut out = Vec::with_capacity(8 + payload.len());
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(&box_type);
        out.extend_from_slice(payload);
        out
    }

    fn mp4_extended_box(box_type: [u8; 4], payload: &[u8]) -> Vec<u8> {
        let size = u64::try_from(16 + payload.len()).expect("test box fits in u64");
        let mut out = Vec::with_capacity(16 + payload.len());
        out.extend_from_slice(&1_u32.to_be_bytes());
        out.extend_from_slice(&box_type);
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(payload);
        out
    }

    fn mp4_hdlr_box(handler: [u8; 4]) -> Vec<u8> {
        let mut payload = Vec::with_capacity(25);
        payload.extend_from_slice(&[0_u8; 8]);
        payload.extend_from_slice(&handler);
        payload.extend_from_slice(&[0_u8; 13]);
        mp4_box(*b"hdlr", &payload)
    }

    fn mp4_track_box(handler: [u8; 4]) -> Vec<u8> {
        let mut mdia_payload = mp4_box(*b"mdhd", &[0_u8; 16]);
        mdia_payload.extend_from_slice(&mp4_hdlr_box(handler));
        let mut track_box_payload = mp4_box(*b"tkhd", &[0_u8; 16]);
        track_box_payload.extend_from_slice(&mp4_box(*b"mdia", &mdia_payload));
        mp4_box(*b"trak", &track_box_payload)
    }

    #[test]
    fn prune_unused_keeps_valid_audio_only_active_m4a_with_moov_after_mdat() {
        let directory = TestDir::new("prune-audio-only");
        let moov = mp4_box(*b"moov", &mp4_track_box(*b"soun"));
        let mut moov_after_mdat = mp4_box(*b"ftyp", b"M4A \0\0\0\0M4A isom");
        moov_after_mdat.extend_from_slice(&mp4_box(*b"mdat", &[0xAB_u8; 256]));
        moov_after_mdat.extend_from_slice(&moov);

        let mut moov_before_mdat = mp4_box(*b"ftyp", b"M4A \0\0\0\0M4A isom");
        moov_before_mdat.extend_from_slice(&moov);
        moov_before_mdat.extend_from_slice(&mp4_box(*b"mdat", &[0xCD_u8; 128]));

        let after_path = directory.0.join("_ysPpT7-f4o.m4a");
        let before_path = directory.0.join("VKfyq_hOL0c.m4a");
        std::fs::write(&after_path, &moov_after_mdat).expect("temp file is writable");
        std::fs::write(&before_path, &moov_before_mdat).expect("temp file is writable");

        assert!(!has_video_track(&after_path));
        assert!(!has_video_track(&before_path));
        prune_unused(&directory.0);
        assert!(after_path.exists());
        assert!(before_path.exists());
    }

    #[test]
    fn prune_unused_deletes_active_m4a_with_video_track_including_extended_mdat() {
        let directory = TestDir::new("prune-muxed-video");
        let mut moov_payload = mp4_box(*b"mvhd", &[0_u8; 24]);
        moov_payload.extend_from_slice(&mp4_track_box(*b"soun"));
        moov_payload.extend_from_slice(&mp4_track_box(*b"vide"));
        let moov = mp4_box(*b"moov", &moov_payload);

        let mut standard = mp4_box(*b"ftyp", b"isom\0\0\x02\0isommp41");
        standard.extend_from_slice(&mp4_box(*b"mdat", &[0x11_u8; 128]));
        standard.extend_from_slice(&moov);

        let mut extended = mp4_box(*b"ftyp", b"isom\0\0\x02\0isommp41");
        extended.extend_from_slice(&mp4_extended_box(*b"mdat", &[0x22_u8; 128]));
        extended.extend_from_slice(&moov);

        let standard_path = directory.0.join("_ysPpT7-f4o.m4a");
        let extended_path = directory.0.join("VKfyq_hOL0c.m4a");
        std::fs::write(&standard_path, &standard).expect("temp file is writable");
        std::fs::write(&extended_path, &extended).expect("temp file is writable");

        assert!(has_video_track(&standard_path));
        assert!(has_video_track(&extended_path));
        prune_unused(&directory.0);
        assert!(!standard_path.exists());
        assert!(!extended_path.exists());
    }

    #[test]
    fn prune_unused_deletes_legacy_youtube_formats_and_preserves_unrelated_files() {
        let directory = TestDir::new("prune-legacy-formats");
        let legacy = [
            directory.0.join("_ysPpT7-f4o.mp4"),
            directory.0.join("VKfyq_hOL0c.webm"),
            directory.0.join("Sqhi0qWnftk.opus"),
            directory.0.join("lhuJa0xypYc.ogg"),
        ];
        let unrelated = [
            directory.0.join("notes.txt"),
            directory.0.join("custom.mp4"),
            directory.0.join("short.webm"),
            directory.0.join("too_long_id_123.ogg"),
            directory.0.join("_ysPpT7-f4o.txt"),
        ];
        for path in legacy.iter().chain(&unrelated) {
            std::fs::write(path, b"placeholder").expect("temp file is writable");
        }

        prune_unused(&directory.0);

        for path in &legacy {
            assert!(!path.exists(), "{} should be pruned", path.display());
        }
        for path in &unrelated {
            assert!(path.exists(), "{} should remain", path.display());
        }
    }

    #[test]
    fn has_video_track_returns_false_on_malformed_truncated_and_looping_boxes() {
        let directory = TestDir::new("mp4-malformed");
        assert!(!has_video_track(&directory.0.join("missing.m4a")));

        let valid_moov_payload = mp4_track_box(*b"vide");
        let mut truncated_moov = u32::try_from(8 + valid_moov_payload.len() + 64)
            .expect("test size fits in u32")
            .to_be_bytes()
            .to_vec();
        truncated_moov.extend_from_slice(b"moov");
        truncated_moov.extend_from_slice(&valid_moov_payload);

        let truncated_hdlr = mp4_box(
            *b"moov",
            &mp4_box(
                *b"trak",
                &mp4_box(*b"mdia", &mp4_box(*b"hdlr", &[0_u8; 10])),
            ),
        );
        let misplaced_in_moov = mp4_box(*b"moov", &mp4_hdlr_box(*b"vide"));
        let misplaced_in_track_box = mp4_box(*b"moov", &mp4_box(*b"trak", &mp4_hdlr_box(*b"vide")));
        let looping_ext = [0, 0, 0, 1, b'f', b'r', b'e', b'e', 0, 0, 0, 0, 0, 0, 0, 0];
        let small_ext = [0, 0, 0, 1, b'f', b'r', b'e', b'e', 0, 0, 0, 0, 0, 0, 0, 8];
        let overflow_ext = [
            0, 0, 0, 1, b'f', b'r', b'e', b'e', 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        ];
        let nested_looping_ext = mp4_box(*b"moov", &looping_ext);
        let mut too_many_top_boxes = Vec::new();
        for _ in 0..=MAX_TOP_BOXES {
            too_many_top_boxes.extend_from_slice(&mp4_box(*b"free", &[]));
        }
        too_many_top_boxes.extend_from_slice(&mp4_box(*b"moov", &valid_moov_payload));

        let cases: &[(&str, &[u8])] = &[
            ("empty", b""),
            ("short-header", b"\0\0\0\x10fty"),
            ("truncated-top", b"\0\0\0\x40ftypisom"),
            ("zero-size-mdat", b"\0\0\0\0mdatpayload"),
            ("all-zeros", &[0_u8; 64]),
            ("size-smaller-than-header", b"\0\0\0\x04free1234"),
            ("truncated-ext", b"\0\0\0\x01free1234"),
            ("looping-ext", &looping_ext),
            ("small-ext", &small_ext),
            ("overflow-ext", &overflow_ext),
            ("nested-looping-ext", &nested_looping_ext),
            ("truncated-moov", &truncated_moov),
            ("truncated-hdlr", &truncated_hdlr),
            ("misplaced-in-moov", &misplaced_in_moov),
            ("misplaced-in-trak", &misplaced_in_track_box),
            ("too-many-top-boxes", &too_many_top_boxes),
        ];

        for &(name, bytes) in cases {
            let path = directory.0.join(format!("{name}.m4a"));
            std::fs::write(&path, bytes).expect("temp file is writable");
            assert!(!has_video_track(&path), "case {name} should return false");
        }
    }

    #[test]
    fn cancelled_resolver_fallback_returns_cancelled() {
        let directory = TestDir::new("resolver-cancel");
        let cancel = Cancel::default();
        let result = fetch_with(
            &directory.0,
            VideoId::new("Sqhi0qWnftk"),
            &cancel,
            |_, _, _| Err(FetchError::Download(Some(22))),
            |id, token| {
                assert_eq!(id, "Sqhi0qWnftk");
                assert!(!token.is_cancelled());
                token.cancel();
                Err(ResolveError::Cancelled)
            },
        );
        assert!(matches!(result, Err(FetchError::Cancelled)));
        assert!(!cached(&directory.0, VideoId::new("Sqhi0qWnftk")).exists());
    }

    #[test]
    fn cache_size_bytes_and_clear_cache_dir_only_touch_audio_cache_files() {
        let directory = TestDir::new("cache-size-clear");
        let track_a = directory.0.join("_ysPpT7-f4o.m4a");
        let track_b = directory.0.join("VKfyq_hOL0c.m4a");
        let part = directory.0.join("Sqhi0qWnftk.1.0.part");
        let unrelated = directory.0.join("notes.txt");
        let custom = directory.0.join("custom_track.m4a");
        std::fs::write(&track_a, vec![1u8; 100]).expect("temp file is writable");
        std::fs::write(&track_b, vec![2u8; 250]).expect("temp file is writable");
        std::fs::write(&part, vec![3u8; 50]).expect("temp file is writable");
        std::fs::write(&unrelated, vec![4u8; 999]).expect("temp file is writable");
        std::fs::write(&custom, vec![5u8; 333]).expect("temp file is writable");

        assert_eq!(cache_size_bytes(&directory.0), 400);
        assert_eq!(clear_cache_dir(&directory.0), 0);
        assert_eq!(cache_size_bytes(&directory.0), 0);
        assert!(!track_a.exists());
        assert!(!track_b.exists());
        assert!(!part.exists());
        assert!(unrelated.exists());
        assert!(custom.exists());
    }

    #[test]
    fn hosted_video_track_retries_audio_only_query_and_replaces_cache() {
        let directory = TestDir::new("hosted-video-retry");
        let cancel = Cancel::default();
        let mut muxed_moov = mp4_box(*b"mvhd", &[0_u8; 24]);
        muxed_moov.extend_from_slice(&mp4_track_box(*b"soun"));
        muxed_moov.extend_from_slice(&mp4_track_box(*b"vide"));
        let mut muxed = mp4_box(*b"ftyp", b"isom\0\0\x02\0isommp41");
        muxed.extend_from_slice(&mp4_box(*b"moov", &muxed_moov));

        let mut clean = mp4_box(*b"ftyp", b"M4A \0\0\0\0M4A isom");
        clean.extend_from_slice(&mp4_box(*b"moov", &mp4_track_box(*b"soun")));

        let mut urls = Vec::new();
        let path = fetch_with(
            &directory.0,
            VideoId::new("fmuyHQHXlxA"),
            &cancel,
            |url, part, _| {
                urls.push(url.to_string());
                let bytes = if url.ends_with("?audio=1") {
                    &clean
                } else {
                    &muxed
                };
                std::fs::write(part, bytes).expect("part is writable");
                Ok(())
            },
            |_, _| panic!("resolver should not run when hosted retry succeeds"),
        )
        .expect("hosted retry should succeed");

        assert_eq!(
            urls,
            vec![
                "https://ecliptica.whyknot.dev/music/fmuyHQHXlxA.m4a",
                "https://ecliptica.whyknot.dev/music/fmuyHQHXlxA.m4a?audio=1",
            ]
        );
        assert!(is_media(&path));
        assert!(!has_video_track(&path));
        assert!(!directory.has_parts());

        let fallback_dir = TestDir::new("hosted-video-retry-fallback");
        let fallback_path = fetch_with(
            &fallback_dir.0,
            VideoId::new("fmuyHQHXlxA"),
            &cancel,
            |url, part, _| {
                if url.ends_with("?audio=1") {
                    Err(FetchError::Download(Some(22)))
                } else {
                    std::fs::write(part, &muxed).expect("part is writable");
                    Ok(())
                }
            },
            |_, _| panic!("resolver should not run when initial hosted file is kept"),
        )
        .expect("initial hosted file should be kept if retry fails");

        assert!(is_media(&fallback_path));
        assert!(has_video_track(&fallback_path));
        assert!(!fallback_dir.has_parts());
    }

    #[test]
    fn prune_unused_keeps_covering_opus_and_removes_redundant_m4a_or_stale_opus() {
        let directory = TestDir::new("prune-opus");
        let pcm = vec![1_000i16; super::super::pcm::MIN_FRAMES * super::super::pcm::CHANNELS];
        let covered_id = "C6Ir95oKIzg";
        let covered_opus = cached_opus(&directory.0, covered_id);
        let redundant_m4a = cached(&directory.0, VideoId::new(covered_id));
        super::super::compress::encode_pcm_to_opus(
            &pcm,
            super::super::tracks::cache_window(covered_id),
            &covered_opus,
        )
        .expect("covering opus writes");
        std::fs::write(&redundant_m4a, b"\0\0\0\x18ftypdash").expect("m4a writes");

        let stale_id = "dSpYUpBYhwA";
        let stale_opus = cached_opus(&directory.0, stale_id);
        super::super::compress::encode_pcm_to_opus(
            &pcm,
            super::super::tracks::CacheWindow {
                start_ms: 50_000,
                end_ms: 60_000,
            },
            &stale_opus,
        )
        .expect("stale opus writes");

        let corrupt_opus = cached_opus(&directory.0, "VOvAN-b2nJI");
        std::fs::write(&corrupt_opus, b"not-an-opus").expect("corrupt opus writes");

        assert!(prune_unused(&directory.0));
        assert!(covered_opus.exists());
        assert!(!redundant_m4a.exists());
        assert!(!stale_opus.exists());
        assert!(!corrupt_opus.exists());
        assert!(!prune_unused(&directory.0));
    }
}
