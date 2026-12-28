mod parse;
mod query;

use super::library::Job;
use crate::relay::Url;
use crate::relay::transport::{Handle, header, open_session, send_http, status};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Once, OnceLock, PoisonError, RwLock};
use std::time::Duration;
use tracing::info;
use windows_sys::Win32::Networking::WinHttp::WinHttpReadData;

use parse::parse_catalog_tsv;
use query::MusicCatalog;

pub(super) const DEFAULT_CATALOG_TSV: &str = include_str!("../default_catalog.tsv");

const HOST: &str = "ecliptica.whyknot.dev";
const MANIFEST_PATH: &str = "/music/manifest.tsv";
const CACHE_NAME: &str = "music-catalog.tsv";
const MAX_BODY: usize = 512 * 1024;
const CHUNK: usize = 16 * 1024;
const REFRESH_INTERVAL: Duration = Duration::from_mins(30);
const RETRY_INTERVAL: Duration = Duration::from_mins(15);

static LIVE: OnceLock<RwLock<Arc<MusicCatalog>>> = OnceLock::new();
static GENERATION: AtomicU64 = AtomicU64::new(1);
static SYNC_STARTED: Once = Once::new();

fn builtin_catalog() -> Arc<MusicCatalog> {
    Arc::new(
        parse_catalog_tsv(DEFAULT_CATALOG_TSV).expect("compiled-in default_catalog.tsv is valid"),
    )
}

fn cache_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(base).join("EclipticaHUD").join(CACHE_NAME))
}

fn load_startup_pair(path: Option<&Path>) -> (Arc<MusicCatalog>, String) {
    let builtin = builtin_catalog();
    let Some(path) = path else {
        return (builtin, DEFAULT_CATALOG_TSV.to_string());
    };
    let Ok(text) = std::fs::read_to_string(path) else {
        return (builtin, DEFAULT_CATALOG_TSV.to_string());
    };
    let Some(cached) = parse_catalog_tsv(&text) else {
        return (builtin, DEFAULT_CATALOG_TSV.to_string());
    };
    if cached.revision >= builtin.revision {
        (Arc::new(cached), text)
    } else {
        (builtin, DEFAULT_CATALOG_TSV.to_string())
    }
}

fn live() -> &'static RwLock<Arc<MusicCatalog>> {
    LIVE.get_or_init(|| {
        let initial = if cfg!(test) {
            builtin_catalog()
        } else {
            load_startup_pair(cache_path().as_deref()).0
        };
        RwLock::new(initial)
    })
}

pub(crate) fn snapshot() -> Arc<MusicCatalog> {
    let guard = live().read().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(&guard)
}

pub(crate) fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

pub(crate) fn spawn_refresh(library: Sender<Job>) {
    if cfg!(test) {
        return;
    }
    let Some(path) = cache_path() else {
        return;
    };
    SYNC_STARTED.call_once(move || {
        let _ = std::thread::Builder::new()
            .name("music-catalog".into())
            .spawn(move || sync_loop(&path, &library));
    });
}

enum FetchResult {
    Updated { body: String, etag: Option<String> },
    NotModified,
    Failed,
}

struct CatalogSlot<'slot> {
    live: &'slot RwLock<Arc<MusicCatalog>>,
    generation: &'slot AtomicU64,
    min_revision: u64,
}

fn sync_loop(path: &Path, library: &Sender<Job>) {
    let mut etag: Option<String> = None;
    let mut last_body = load_startup_pair(Some(path)).1;
    let slot = CatalogSlot {
        live: live(),
        generation: &GENERATION,
        min_revision: builtin_catalog().revision,
    };
    loop {
        let wait = match fetch(etag.as_deref()) {
            FetchResult::NotModified => REFRESH_INTERVAL,
            FetchResult::Updated {
                body,
                etag: new_etag,
            } => {
                if apply_remote_into(&slot, path, &body, &last_body, library) {
                    if let Some(new_etag) = new_etag {
                        etag = Some(new_etag);
                    }
                    last_body = body;
                    REFRESH_INTERVAL
                } else {
                    RETRY_INTERVAL
                }
            }
            FetchResult::Failed => {
                info!("music catalog refresh failed; keeping cached catalog");
                RETRY_INTERVAL
            }
        };
        std::thread::sleep(wait);
    }
}

fn bodies_match(left: &str, right: &str) -> bool {
    left.lines()
        .map(|line| line.trim_end_matches('\r'))
        .eq(right.lines().map(|line| line.trim_end_matches('\r')))
}

fn apply_remote_into(
    slot: &CatalogSlot<'_>,
    path: &Path,
    body: &str,
    previous_body: &str,
    library: &Sender<Job>,
) -> bool {
    let Some(parsed) = parse_catalog_tsv(body) else {
        info!("music catalog manifest rejected");
        return false;
    };
    if parsed.revision < slot.min_revision {
        info!(
            "music catalog manifest rev {} is older than built-in rev {}; ignoring",
            parsed.revision, slot.min_revision
        );
        return false;
    }
    if !bodies_match(previous_body, body) {
        if let Err(error) = crate::relay::write_atomic(path, body.as_bytes()) {
            info!("music catalog cache write failed: {error}");
        }
        info!(
            "music catalog synced rev {} ({} tracks, {} bosses)",
            parsed.revision,
            parsed.all_ids().len(),
            parsed.boss_order.len(),
        );
        *slot.live.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(parsed);
        slot.generation.fetch_add(1, Ordering::Release);
        let _ = library.send(Job::ReloadCatalog);
    }
    true
}

fn fetch(etag: Option<&str>) -> FetchResult {
    let url = Url {
        is_secure: true,
        host: HOST.to_string(),
        port: 443,
        path: MANIFEST_PATH.to_string(),
    };
    let Some(session) = open_session() else {
        return FetchResult::Failed;
    };
    let wide_headers: Option<Vec<u16>> = etag
        .filter(|value| !value.is_empty() && !value.chars().any(char::is_control))
        .map(|value| {
            format!("If-None-Match: {value}\r\n")
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect()
        });
    let Some((_connect, request)) =
        send_http(&session, &url, "GET", wide_headers.as_deref(), &[], false)
    else {
        return FetchResult::Failed;
    };
    match status(&request) {
        Some(304) => FetchResult::NotModified,
        Some(200) => {
            let new_etag = header(&request, "ETag");
            let Some(bytes) = read_body(&request) else {
                return FetchResult::Failed;
            };
            let Ok(body) = String::from_utf8(bytes) else {
                return FetchResult::Failed;
            };
            FetchResult::Updated {
                body,
                etag: new_etag,
            }
        }
        _ => FetchResult::Failed,
    }
}

fn read_body(request: &Handle) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let mut chunk = vec![0u8; CHUNK];
    let chunk_len = u32::try_from(chunk.len()).ok()?;
    loop {
        let mut read = 0u32;
        // SAFETY: the request handle is live, `chunk` is writable for `chunk_len` bytes, and `read` is a valid out pointer.
        let is_ok = unsafe {
            WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast::<c_void>(),
                chunk_len,
                &raw mut read,
            )
        } != 0;
        let read = usize::try_from(read).ok()?;
        if !is_ok || body.len() + read > MAX_BODY {
            return None;
        }
        if read == 0 {
            return Some(body);
        }
        body.extend_from_slice(chunk.get(..read)?);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_prefers_newer_valid_disk_cache_and_falls_back_on_stale_or_corrupt() {
        let dir = std::env::temp_dir().join(format!(
            "ecliptica-music-catalog-test-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("music-catalog.tsv");

        let _ = std::fs::remove_file(&path);
        let (fallback, _) = load_startup_pair(Some(&path));
        assert_eq!(fallback.revision, builtin_catalog().revision);

        std::fs::write(&path, "not a valid manifest").expect("write corrupt");
        let (after_corrupt, _) = load_startup_pair(Some(&path));
        assert_eq!(after_corrupt.revision, builtin_catalog().revision);

        let stale = DEFAULT_CATALOG_TSV.replacen("2026122801", "2026010101", 1);
        std::fs::write(&path, stale).expect("write stale");
        let (after_stale, _) = load_startup_pair(Some(&path));
        assert_eq!(after_stale.revision, builtin_catalog().revision);

        let newer = DEFAULT_CATALOG_TSV
            .replacen("2026122801", "2026122999", 1)
            .replace("Contact With You", "Server Override Title");
        std::fs::write(&path, newer).expect("write newer");
        let (after_newer, _) = load_startup_pair(Some(&path));
        assert_eq!(after_newer.revision, 2_026_122_999);
        assert_eq!(
            after_newer
                .track_info("aCu93MKq7ec")
                .expect("override meta")
                .title
                .as_ref(),
            "Server Override Title"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn remote_update_rejects_corrupt_or_stale_and_hot_swaps_valid_manifests() {
        let dir = std::env::temp_dir().join(format!(
            "ecliptica-music-remote-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join("music-catalog.tsv");
        let initial = builtin_catalog();
        let target = RwLock::new(Arc::clone(&initial));
        let generation = AtomicU64::new(1);
        let slot = CatalogSlot {
            live: &target,
            generation: &generation,
            min_revision: initial.revision,
        };
        let (sender, receiver) = std::sync::mpsc::channel();

        assert!(!apply_remote_into(
            &slot,
            &path,
            "corrupted payload",
            DEFAULT_CATALOG_TSV,
            &sender,
        ));
        assert!(!path.exists());
        assert_eq!(generation.load(Ordering::Acquire), 1);
        assert!(receiver.try_recv().is_err());

        let stale = DEFAULT_CATALOG_TSV.replacen("2026122801", "2026010101", 1);
        assert!(!apply_remote_into(
            &slot,
            &path,
            &stale,
            DEFAULT_CATALOG_TSV,
            &sender,
        ));
        assert!(!path.exists());
        assert_eq!(generation.load(Ordering::Acquire), 1);
        assert!(receiver.try_recv().is_err());

        let crlf_same = DEFAULT_CATALOG_TSV.replace('\n', "\r\n");
        assert!(apply_remote_into(
            &slot,
            &path,
            &crlf_same,
            DEFAULT_CATALOG_TSV,
            &sender,
        ));
        assert!(!path.exists());
        assert_eq!(generation.load(Ordering::Acquire), 1);
        assert!(receiver.try_recv().is_err());

        let updated = DEFAULT_CATALOG_TSV
            .replacen("2026122801", "2026122901", 1)
            .replace("Contact With You", "Live Swapped Title");
        assert!(apply_remote_into(
            &slot,
            &path,
            &updated,
            DEFAULT_CATALOG_TSV,
            &sender,
        ));
        assert_eq!(generation.load(Ordering::Acquire), 2);
        assert!(matches!(receiver.try_recv(), Ok(Job::ReloadCatalog)));
        assert_eq!(
            std::fs::read_to_string(&path).expect("cached manifest written"),
            updated
        );
        assert_eq!(
            target
                .read()
                .expect("read lock")
                .track_info("aCu93MKq7ec")
                .expect("updated meta")
                .title
                .as_ref(),
            "Live Swapped Title"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
