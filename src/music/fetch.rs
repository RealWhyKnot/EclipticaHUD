use super::resolve::{ResolveError, Resolved, host, resolve};
use super::tracks::{VideoId, all};
use crate::update::system_command;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tracing::debug;

const HOSTED_BASE: &str = "https://ecliptica.whyknot.dev/music";
const MAX_DOWNLOAD_BYTES: &str = "60000000";
const CONNECT_TIMEOUT_SECS: &str = "15";
const DOWNLOAD_TIMEOUT_SECS: &str = "180";
const DOWNLOAD_POLL: Duration = Duration::from_millis(100);
const STALE_PART: Duration = Duration::from_mins(10);

static NEXT_PART: AtomicU64 = AtomicU64::new(0);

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

pub(super) fn is_youtube_id(stem: &str) -> bool {
    stem.len() == 11
        && stem
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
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

pub(crate) fn prune_unused(directory: &Path) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    let active = all();
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|file_type| file_type.is_file()) {
            continue;
        }
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|file_name| file_name.to_str()) else {
            continue;
        };
        let unused_m4a = name
            .strip_suffix(".m4a")
            .is_some_and(|stem| is_youtube_id(stem) && !active.contains(&stem));
        if unused_m4a {
            let _ = std::fs::remove_file(&path);
        }
    }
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
        if cancel.is_cancelled() {
            return Err(FetchError::Cancelled);
        }
        if !is_media(&part) {
            return Err(FetchError::NotMedia);
        }
        match std::fs::rename(&part, path) {
            Ok(()) => Ok(()),
            Err(_) if is_media(path) => Ok(()),
            Err(error) => Err(FetchError::Disk(error)),
        }
    });
    if part.exists() {
        let _ = std::fs::remove_file(&part);
    }
    if cancel.is_cancelled() {
        return Err(FetchError::Cancelled);
    }
    fetched
}

fn fetch_with(
    directory: &Path,
    id: VideoId,
    cancel: &Cancel,
    mut downloader: impl FnMut(&str, &Path, &Cancel) -> Result<(), FetchError>,
    lookup: impl FnOnce(VideoId) -> Result<Resolved, ResolveError>,
) -> Result<PathBuf, FetchError> {
    let path = cached(directory, id);
    if is_media(&path) {
        return Ok(path);
    }
    if cancel.is_cancelled() {
        return Err(FetchError::Cancelled);
    }
    std::fs::create_dir_all(directory).map_err(FetchError::Disk)?;
    if let Some(url) = hosted_url(id) {
        match download_to_cache(directory, id, &path, &url, cancel, &mut downloader) {
            Ok(()) => {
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
    let resolved = match lookup(id) {
        Ok(resolved) => resolved,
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
            "VKfyq_hOL0c",
            &cancel,
            |url, part, _| {
                requested.push(url.to_string());
                std::fs::write(part, b"\0\0\0\x18ftypdash").expect("part is writable");
                Ok(())
            },
            |_| panic!("resolver should not run when hosted download succeeds"),
        );
        let path = result.expect("hosted download should succeed");
        assert_eq!(path, cached(&directory.0, "VKfyq_hOL0c"));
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
            "VKfyq_hOL0c",
            &cancel,
            |_, part, token| {
                std::fs::write(part, b"partial").expect("part is writable");
                token.cancel();
                Err(FetchError::Cancelled)
            },
            |_| panic!("resolver should not run after cancellation"),
        );
        assert!(matches!(result, Err(FetchError::Cancelled)));
        assert!(!cached(&directory.0, "VKfyq_hOL0c").exists());
        assert!(!directory.has_parts());

        let pre_cancelled = Cancel::default();
        pre_cancelled.cancel();
        let result = fetch_with(
            &directory.0,
            "VKfyq_hOL0c",
            &pre_cancelled,
            |_, _, _| panic!("download should not start when already cancelled"),
            |_| panic!("resolver should not start when already cancelled"),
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
                "Sqhi0qWnftk",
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
                |id| {
                    assert_eq!(id, "Sqhi0qWnftk");
                    Ok(Resolved {
                        url: "https://fallback.example/audio.m4a".to_string(),
                        via: Via::Mesh,
                    })
                },
            );
            let path = result.expect("fallback download should succeed");
            assert_eq!(path, cached(&directory.0, "Sqhi0qWnftk"));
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
            "Sqhi0qWnftk",
            &cancel,
            |_, part, token| {
                std::fs::write(part, b"partial").expect("part is writable");
                token.cancel();
                Err(FetchError::Download(Some(22)))
            },
            |_| panic!("resolver should not run once cancelled"),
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
        let path = cached(&directory.0, "VKfyq_hOL0c");

        let miss = download_to_cache(
            &directory.0,
            "VKfyq_hOL0c",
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
            "VKfyq_hOL0c",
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
}
