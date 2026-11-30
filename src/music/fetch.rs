use super::resolve::{ResolveError, host, resolve};
use super::tracks::VideoId;
use crate::update::sys_cmd;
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
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::NoFolder => write!(f, "there's no app data folder"),
            FetchError::Disk(e) => write!(f, "couldn't write the cache ({e})"),
            FetchError::Resolve(e) => write!(f, "{e}"),
            FetchError::Download(Some(code)) => write!(f, "download failed (curl exit {code})"),
            FetchError::Download(None) => write!(f, "download couldn't start"),
            FetchError::NotMedia => write!(f, "download wasn't an audio file"),
            FetchError::Cancelled => write!(f, "download was cancelled"),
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

pub(crate) fn cache_dir() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(base).join("EclipticaHUD").join("music"))
}

pub(crate) fn cached(dir: &Path, id: VideoId) -> PathBuf {
    dir.join(format!("{id}.m4a"))
}

pub(crate) fn is_media(path: &Path) -> bool {
    let mut head = [0u8; 8];
    std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && &head[4..8] == b"ftyp"
}

pub(crate) fn sweep_parts(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let is_stale = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|age| age >= STALE_PART));
        if is_stale && path.extension().is_some_and(|e| e == "part") {
            let _ = std::fs::remove_file(&path);
        }
    }
}

fn curl_config(url: &str) -> String {
    let escaped = url.replace('\\', "\\\\").replace('"', "\\\"");
    format!("url = \"{escaped}\"\n")
}

fn download(url: &str, part: &Path, cancel: &Cancel) -> Result<(), FetchError> {
    let mut child = sys_cmd("curl.exe")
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
        .map_err(|e| {
            debug!("curl didn't start: {e}");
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

pub(crate) fn fetch(dir: &Path, id: VideoId, cancel: &Cancel) -> Result<PathBuf, FetchError> {
    let path = cached(dir, id);
    if is_media(&path) {
        return Ok(path);
    }
    std::fs::create_dir_all(dir).map_err(FetchError::Disk)?;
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
    let part = dir.join(format!("{id}.{}.{serial}.part", std::process::id()));
    let fetched = download(&resolved.url, &part, cancel).and_then(|()| {
        if !is_media(&part) {
            return Err(FetchError::NotMedia);
        }
        match std::fs::rename(&part, &path) {
            Ok(()) => Ok(()),
            Err(_) if is_media(&path) => Ok(()),
            Err(e) => Err(FetchError::Disk(e)),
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
        let dir = std::env::temp_dir().join(format!("ehud-music-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir is writable");
        let good = dir.join("good.m4a");
        let bad = dir.join("bad.m4a");
        let short = dir.join("short.m4a");
        std::fs::write(&good, b"\0\0\0\x18ftypdash").expect("temp file is writable");
        std::fs::write(&bad, b"<html>error</html>").expect("temp file is writable");
        std::fs::write(&short, b"ftyp").expect("temp file is writable");
        assert!(is_media(&good));
        assert!(!is_media(&bad));
        assert!(!is_media(&short));
        assert!(!is_media(&dir.join("missing.m4a")));
        for path in [&good, &bad, &short] {
            std::fs::remove_file(path).expect("temp file was created above");
        }
        std::fs::remove_dir(&dir).expect("temp dir is empty");
    }

    #[test]
    fn a_fresh_part_file_survives_the_sweep() {
        let dir = std::env::temp_dir().join(format!("ehud-music-sweep-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir is writable");
        let part = dir.join("abc.1.0.part");
        std::fs::write(&part, b"partial").expect("temp file is writable");
        sweep_parts(&dir);
        assert!(part.exists());
        std::fs::remove_file(&part).expect("temp file was created above");
        std::fs::remove_dir(&dir).expect("temp dir is empty");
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
