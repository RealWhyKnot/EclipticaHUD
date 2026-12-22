use crate::relay::Url;
use crate::relay::transport::{Handle, open_session, send_http, status};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::{Once, OnceLock, PoisonError, RwLock};
use std::time::Duration;
use tracing::info;
use windows_sys::Win32::Networking::WinHttp::WinHttpReadData;

const HOST: &str = "ecliptica.whyknot.dev";
const ORIGIN: &str = "https://ecliptica.whyknot.dev";
const MANIFEST_PATH: &str = "/wiki-data/art.tsv";
const MEDIA_PREFIX: &str = "/wiki-data/media/";
const HEADER: &str = "eart\t1";
const CACHE_NAME: &str = "wiki-art.tsv";
const MAX_BODY: usize = 256 * 1024;
const CHUNK: usize = 16 * 1024;
const MAX_KEY: usize = 64;
const MAX_PATH: usize = 200;
const MAX_AGE: Duration = Duration::from_hours(6);
const RETRY: Duration = Duration::from_mins(15);
const IMAGE_TYPES: &[&str] = &[".webp", ".png", ".jpg", ".jpeg", ".gif", ".avif"];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Kind {
    Boss,
    Class,
    Map,
}

impl Kind {
    fn parse(text: &str) -> Option<Kind> {
        match text {
            "boss" => Some(Kind::Boss),
            "class" => Some(Kind::Class),
            "map" => Some(Kind::Map),
            _ => None,
        }
    }
}

#[derive(Default, Debug)]
pub(super) struct Catalog(HashMap<(Kind, String), String>);

impl Catalog {
    fn path(&self, kind: Kind, key: &str) -> Option<&str> {
        self.0.get(&(kind, key.to_string())).map(String::as_str)
    }
}

const FALLBACK: &[(Kind, &str, &str)] = &[
    (Kind::Boss, "gilgamesh", "gilgameshrender.webp"),
    (Kind::Boss, "hakli", "haklirender.webp"),
    (Kind::Boss, "onyxpilot", "onyxpilotrender.webp"),
    (Kind::Boss, "queenvolt", "voltqueenrender.webp"),
    (Kind::Boss, "zaveah", "voltqueenrender.webp"),
    (Kind::Boss, "voltqueen", "voltqueenrender.webp"),
    (Kind::Boss, "steven", "stevennew.webp"),
    (Kind::Boss, "jimcbringer", "jim-c.-bringer-icon.webp"),
    (Kind::Map, "beginninglobby", "beginning-lobby.webp"),
    (Kind::Map, "hallofbeginnings", "map1.webp"),
    (Kind::Map, "map1", "map1.webp"),
    (Kind::Map, "balboaruins", "balboa-ruins.webp"),
    (Kind::Map, "calamitypalace", "calamity-palace.webp"),
    (Kind::Map, "calamitypalace2", "calpalace.webp"),
    (Kind::Map, "calamitypalacev2", "calpalace.webp"),
    (Kind::Map, "calpalace", "calpalace.webp"),
    (Kind::Map, "copiedcity", "copied-city.webp"),
    (Kind::Map, "gmbigcity", "gm-bigcity2.webp"),
    (Kind::Map, "gmbigcity2", "gm-bigcity2.webp"),
    (Kind::Map, "gmcarcon", "carcon.webp"),
    (Kind::Map, "gmfuncflat", "gmfuncflat.webp"),
    (Kind::Map, "gmfuncflat3", "gmfuncflat3.webp"),
    (Kind::Map, "geometriccitadel", "geometric-citadel.webp"),
    (Kind::Map, "hallow", "hallow.webp"),
    (Kind::Map, "lostelysia", "lost-elysia.webp"),
    (Kind::Map, "outerheaven", "outerheaven.webp"),
    (Kind::Map, "outerheven", "outerheaven.webp"),
    (Kind::Map, "protocolony", "proto-colony.webp"),
    (Kind::Map, "vrchub", "vrchat-hub.webp"),
    (Kind::Map, "vrchathub", "vrchat-hub.webp"),
    (Kind::Map, "halrammines", "halrammines.webp"),
    (Kind::Map, "crystalmines", "halrammines.webp"),
    (Kind::Map, "bringer", "jim.webp"),
    (Kind::Map, "bringersdesert", "jim.webp"),
    (Kind::Map, "jim", "jim.webp"),
    (Kind::Map, "bringermothership", "bringermothership.webp"),
    (Kind::Map, "groundzero", "groundzero.webp"),
    (Kind::Map, "altarofdestruction", "altardest.webp"),
    (Kind::Map, "altardest", "altardest.webp"),
    (Kind::Map, "endoftime", "end-of-time.webp"),
    (Kind::Map, "theendoftime", "end-of-time.webp"),
    (Kind::Map, "gilgamesh", "end-of-time.webp"),
    (Kind::Map, "theinbetween", "the-inbetween.webp"),
    (Kind::Map, "foresttest", "foresttest.webp"),
];

static LIVE: OnceLock<RwLock<Catalog>> = OnceLock::new();
static REFRESH: Once = Once::new();

pub(super) fn key(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

fn is_key(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_KEY
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

fn is_media_path(text: &str) -> bool {
    let Some(file) = text.strip_prefix(MEDIA_PREFIX) else {
        return false;
    };
    text.len() <= MAX_PATH
        && !file.starts_with('.')
        && !file.contains("..")
        && file.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte)
        })
        && IMAGE_TYPES
            .iter()
            .any(|extension| file.len() > extension.len() && file.ends_with(extension))
}

pub(super) fn parse_art_tsv(text: &str) -> Option<Catalog> {
    let mut lines = text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .lines()
        .map(|line| line.strip_suffix('\r').unwrap_or(line));
    if lines.next()? != HEADER {
        return None;
    }
    let mut catalog = Catalog::default();
    for line in lines.filter(|line| !line.is_empty()) {
        let mut fields = line.split('\t');
        let (Some(kind), Some(name), Some(path), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let Some(kind) = Kind::parse(kind) else {
            continue;
        };
        if is_key(name) && is_media_path(path) {
            catalog
                .0
                .entry((kind, name.to_string()))
                .or_insert_with(|| path.to_string());
        }
    }
    Some(catalog)
}

fn fallback(kind: Kind, name: &str) -> Option<String> {
    FALLBACK
        .iter()
        .find(|(entry_kind, entry_key, _)| *entry_kind == kind && *entry_key == name)
        .map(|(_, _, file)| format!("{MEDIA_PREFIX}{file}"))
}

pub(super) fn resolve(catalog: &Catalog, kind: Kind, names: &[&str]) -> Option<String> {
    let keys: Vec<String> = names
        .iter()
        .map(|name| key(name))
        .filter(|name| !name.is_empty())
        .collect();
    keys.iter()
        .find_map(|name| catalog.path(kind, name).map(str::to_string))
        .or_else(|| keys.iter().find_map(|name| fallback(kind, name)))
        .map(|path| format!("{ORIGIN}{path}"))
}

fn cache_path() -> Option<PathBuf> {
    crate::hud::win32::data_file(CACHE_NAME)
}

fn load_cache() -> Catalog {
    if cfg!(test) {
        return Catalog::default();
    }
    cache_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| parse_art_tsv(&text))
        .unwrap_or_default()
}

fn live() -> &'static RwLock<Catalog> {
    LIVE.get_or_init(|| RwLock::new(load_cache()))
}

fn lookup(kind: Kind, names: &[&str]) -> Option<String> {
    let catalog = live().read().unwrap_or_else(PoisonError::into_inner);
    resolve(&catalog, kind, names)
}

pub(super) fn boss_image(base: &str, display: &str) -> Option<String> {
    lookup(Kind::Boss, &[base, display])
}

pub(super) fn class_image(name: &str) -> Option<String> {
    lookup(Kind::Class, &[name])
}

pub(super) fn map_image(stage: &str, display: &str) -> Option<String> {
    lookup(Kind::Map, &[stage, display])
}

pub(super) fn spawn_refresh() {
    if cfg!(test) {
        return;
    }
    REFRESH.call_once(|| {
        let spawned = std::thread::Builder::new()
            .name("wiki-art".to_string())
            .spawn(refresh_loop);
        if let Err(error) = spawned {
            info!("wiki art refresh did not start: {error}");
        }
    });
}

fn cache_age(path: &Path) -> Option<Duration> {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
}

fn time_left(age: Option<Duration>) -> Option<Duration> {
    age.and_then(|age| MAX_AGE.checked_sub(age))
        .filter(|left| !left.is_zero())
}

fn refresh_loop() {
    let Some(path) = cache_path() else {
        return;
    };
    let _ = live();
    loop {
        let wait = time_left(cache_age(&path))
            .unwrap_or_else(|| if refresh(&path) { MAX_AGE } else { RETRY });
        std::thread::sleep(wait);
    }
}

fn refresh(path: &Path) -> bool {
    let Some(text) = fetch() else {
        info!("wiki art refresh failed");
        return false;
    };
    let Some(catalog) = parse_art_tsv(&text) else {
        info!("wiki art manifest rejected");
        return false;
    };
    if let Err(error) = crate::relay::write_atomic(path, text.as_bytes()) {
        info!("wiki art cache write failed: {error}");
    }
    info!("wiki art synced {} entries", catalog.0.len());
    *live().write().unwrap_or_else(PoisonError::into_inner) = catalog;
    true
}

fn fetch() -> Option<String> {
    let url = Url {
        is_secure: true,
        host: HOST.to_string(),
        port: 443,
        path: MANIFEST_PATH.to_string(),
    };
    let session = open_session()?;
    let (_connect, request) = send_http(&session, &url, "GET", None, &[], false)?;
    if status(&request) != Some(200) {
        return None;
    }
    String::from_utf8(read_body(&request)?).ok()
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

    const ROWS: &str = "eart\t1\r\nboss\tcorus\t/wiki-data/media/corus.webp\r\n\nmap\thallow\t/wiki-data/media/hallow-new.webp\nclass\tspellhammer\t/wiki-data/media/spellhammer.png\n";

    #[test]
    fn parses_valid_rows() {
        let catalog = parse_art_tsv(ROWS).expect("valid manifest");
        assert_eq!(catalog.0.len(), 3);
        assert_eq!(
            catalog.path(Kind::Boss, "corus"),
            Some("/wiki-data/media/corus.webp")
        );
        assert_eq!(
            catalog.path(Kind::Class, "spellhammer"),
            Some("/wiki-data/media/spellhammer.png")
        );
        assert_eq!(catalog.path(Kind::Map, "corus"), None);
        let bom = format!("\u{feff}{ROWS}");
        assert_eq!(parse_art_tsv(&bom).map(|parsed| parsed.0.len()), Some(3));
    }

    #[test]
    fn rejects_bad_headers() {
        assert!(parse_art_tsv("").is_none());
        assert!(parse_art_tsv("eart\t2\nboss\tcorus\t/wiki-data/media/corus.webp").is_none());
        assert!(parse_art_tsv("boss\tcorus\t/wiki-data/media/corus.webp").is_none());
        assert!(parse_art_tsv("EART\t1\n").is_none());
        assert_eq!(
            parse_art_tsv("eart\t1").map(|parsed| parsed.0.len()),
            Some(0)
        );
    }

    #[test]
    fn rejects_unsafe_rows() {
        let rows = [
            "boss\tcorus\t/wiki-data/media/../secret.webp",
            "boss\tcorus\t/wiki-data/media/sub/corus.webp",
            "boss\tcorus\t/wiki-data/media/.hidden.webp",
            "boss\tcorus\t/wiki-data/other/corus.webp",
            "boss\tcorus\thttps://evil.example/corus.webp",
            "boss\tcorus\t/wiki-data/media/Corus.webp",
            "boss\tcorus\t/wiki-data/media/corus.webp?x=1",
            "boss\tcorus\t/wiki-data/media/corus file.webp",
            "boss\tcorus\t/wiki-data/media/corus.svg",
            "boss\tcorus\t/wiki-data/media/.webp",
            "boss\tCorus\t/wiki-data/media/corus.webp",
            "boss\tco rus\t/wiki-data/media/corus.webp",
            "boss\t\t/wiki-data/media/corus.webp",
            "Boss\tcorus\t/wiki-data/media/corus.webp",
            "npc\tcorus\t/wiki-data/media/corus.webp",
            "boss\tcorus\t/wiki-data/media/corus.webp\textra",
            "boss\tcorus",
        ];
        for row in rows {
            let catalog = parse_art_tsv(&format!("{HEADER}\n{row}")).expect("header is valid");
            assert!(catalog.0.is_empty(), "{row}");
        }
        let long = format!(
            "{HEADER}\nboss\tcorus\t{MEDIA_PREFIX}{}.webp",
            "a".repeat(MAX_PATH)
        );
        assert!(parse_art_tsv(&long).expect("header is valid").0.is_empty());
    }

    #[test]
    fn lookups_normalize_and_prefer_the_synced_catalog() {
        let empty = Catalog::default();
        assert_eq!(
            resolve(&empty, Kind::Map, &["Beginning Lobby"]).as_deref(),
            Some("https://ecliptica.whyknot.dev/wiki-data/media/beginning-lobby.webp")
        );
        assert_eq!(
            resolve(&empty, Kind::Map, &["Hall of Beginnings"]).as_deref(),
            Some("https://ecliptica.whyknot.dev/wiki-data/media/map1.webp")
        );
        assert_eq!(
            resolve(&empty, Kind::Map, &["Bringer", "Bringer's Desert"]).as_deref(),
            Some("https://ecliptica.whyknot.dev/wiki-data/media/jim.webp")
        );
        assert_eq!(
            resolve(&empty, Kind::Map, &["Gilgamesh"]).as_deref(),
            Some("https://ecliptica.whyknot.dev/wiki-data/media/end-of-time.webp")
        );
        assert_eq!(
            resolve(&empty, Kind::Boss, &["QueenVolt", "Zaveah"]).as_deref(),
            Some("https://ecliptica.whyknot.dev/wiki-data/media/voltqueenrender.webp")
        );
        assert_eq!(
            resolve(&empty, Kind::Boss, &["JimBringer", "Jim C. Bringer"]).as_deref(),
            Some("https://ecliptica.whyknot.dev/wiki-data/media/jim-c.-bringer-icon.webp")
        );
        assert_eq!(
            resolve(&empty, Kind::Boss, &["NXObsidian", "NX-Obsidian"]),
            None
        );
        assert_eq!(resolve(&empty, Kind::Boss, &["", "!!"]), None);
        assert_eq!(resolve(&empty, Kind::Map, &["Steven"]), None);
        let synced = parse_art_tsv(&format!(
            "{HEADER}\nmap\thallow\t/wiki-data/media/hallow-new.webp\nboss\tnxobsidian\t/wiki-data/media/nx.webp"
        ))
        .expect("valid manifest");
        assert_eq!(
            resolve(&synced, Kind::Map, &["HALLOW"]).as_deref(),
            Some("https://ecliptica.whyknot.dev/wiki-data/media/hallow-new.webp")
        );
        assert_eq!(
            resolve(&synced, Kind::Boss, &["NXObsidian", "NX-Obsidian"]).as_deref(),
            Some("https://ecliptica.whyknot.dev/wiki-data/media/nx.webp")
        );
        assert_eq!(
            resolve(&synced, Kind::Map, &["Outer Heven"]).as_deref(),
            Some("https://ecliptica.whyknot.dev/wiki-data/media/outerheaven.webp")
        );
    }

    #[test]
    fn live_display_name_beats_fallback_base_name() {
        let synced = parse_art_tsv(&format!(
            "{HEADER}\nboss\tzaveah\t/wiki-data/media/zaveah-live.webp"
        ))
        .expect("valid manifest");
        assert_eq!(
            resolve(&synced, Kind::Boss, &["QueenVolt", "Zaveah"]).as_deref(),
            Some("https://ecliptica.whyknot.dev/wiki-data/media/zaveah-live.webp")
        );
        assert_eq!(
            resolve(&synced, Kind::Boss, &["QueenVolt", "Unknown"]).as_deref(),
            Some("https://ecliptica.whyknot.dev/wiki-data/media/voltqueenrender.webp")
        );
    }

    #[test]
    fn refresh_waits_out_fresh_caches_only() {
        assert_eq!(time_left(None), None);
        assert_eq!(time_left(Some(MAX_AGE)), None);
        assert_eq!(time_left(Some(MAX_AGE + RETRY)), None);
        assert_eq!(time_left(Some(Duration::ZERO)), Some(MAX_AGE));
        assert_eq!(
            time_left(Some(Duration::from_hours(5))),
            Some(Duration::from_hours(1))
        );
    }
}
