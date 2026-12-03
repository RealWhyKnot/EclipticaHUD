use super::resolve::{ResolveError, host, resolve};
use super::tracks::{VideoId, all};
use crate::update::system_command;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tracing::debug;

const MAX_DOWNLOAD_BYTES: &str = "60000000";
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

pub(crate) fn fetch(directory: &Path, id: VideoId, cancel: &Cancel) -> Result<PathBuf, FetchError> {
    let path = cached(directory, id);
    if is_media(&path) {
        return Ok(path);
    }
    std::fs::create_dir_all(directory).map_err(FetchError::Disk)?;
    let resolved = resolve(id).map_err(FetchError::Resolve)?;
    if cancel.is_cancelled() {
        return Err(FetchError::Cancelled);
    }
    debug!(
        "{id} resolved via {:?} on {}",
        resolved.via,
        host(&resolved.url)
    );
    let serial = NEXT_PART.fetch_add(1, Ordering::Relaxed);
    let part = directory.join(format!("{id}.{}.{serial}.part", std::process::id()));
    let fetched = download(&resolved.url, &part, cancel).and_then(|()| {
        if !is_media(&part) {
            return Err(FetchError::NotMedia);
        }
        match std::fs::rename(&part, &path) {
            Ok(()) => Ok(()),
            Err(_) if is_media(&path) => Ok(()),
            Err(error) => Err(FetchError::Disk(error)),
        }
    });
    if part.exists() {
        let _ = std::fs::remove_file(&part);
    }
    fetched.map(|()| path)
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
}
