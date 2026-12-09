use crate::game::event::civil;
use crate::history::History;
use std::fmt::Write;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

mod lines;
mod scrub;

use lines::{Out, day, log_lines, party_line, unix};
use scrub::Scrub;

pub(crate) const MAX_TEXT: usize = 2 * 1024 * 1024;
pub(crate) const MAX_BODY: usize = 240 * 1024;
const MAX_STRING: usize = 1000;
const MAX_ROWS: usize = 82;
const MAX_PACK: usize = 200;
const MAX_PARTY: usize = 500;
const MAX_BATCHES: usize = 8;
const FIRST_WAIT: Duration = Duration::from_secs(90);
const EVERY: Duration = Duration::from_secs(600);
const PARTY: &str = "#party";
const PARTY_AT: &str = "";
const MIN_TIMESTAMP: u64 = 86_400 * 366 * 1000;
const UNIX_DAYS: u64 = 719_590;

pub(crate) static IS_ENABLED: AtomicBool = AtomicBool::new(false);
pub(crate) static IS_FAILING: AtomicBool = AtomicBool::new(false);

pub(crate) struct Batch {
    pub text: String,
    pub cursors: Vec<(String, u64)>,
}

pub(crate) fn utc_unix(timestamp: u64) -> u64 {
    (unix(timestamp).cast_signed() - utc_offset_at(timestamp) * 60)
        .max(0)
        .cast_unsigned()
}

fn sha256(data: &[u8]) -> Option<[u8; 32]> {
    use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
    let mut out = [0u8; 32];
    // SAFETY: the input and output pointers and lengths describe `data` and `out`, which outlive the call.
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            std::ptr::null(),
            0,
            data.as_ptr(),
            u32::try_from(data.len()).ok()?,
            out.as_mut_ptr(),
            32,
        )
    };
    (status == 0).then_some(out)
}

pub(crate) fn hash(parts: &[&str], word_count: usize) -> String {
    let mut data = Vec::new();
    for part in parts {
        data.extend_from_slice(&crate::numeric::to_u64(part.len()).to_le_bytes());
        data.extend_from_slice(part.as_bytes());
    }
    let digest = sha256(&data).unwrap_or_else(|| {
        let mut hasher = DefaultHasher::new();
        parts.hash(&mut hasher);
        let mut out = [0u8; 32];
        for (index, chunk) in out.chunks_mut(8).enumerate() {
            let mut hasher = hasher.clone();
            index.hash(&mut hasher);
            chunk.copy_from_slice(&hasher.finish().to_le_bytes());
        }
        out
    });
    let mut out = String::new();
    for byte in &digest[..(word_count * 8).min(32)] {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

pub(crate) fn utc_offset_at(timestamp: u64) -> i64 {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::Time::TzSpecificLocalTimeToSystemTime;
    if timestamp < MIN_TIMESTAMP {
        return 0;
    }
    let (year, month, day_of_month) = civil(timestamp);
    let secs = timestamp % 86_400;
    let local = SYSTEMTIME {
        wYear: crate::numeric::to_u16(year),
        wMonth: crate::numeric::to_u16(month),
        wDayOfWeek: 0,
        wDay: crate::numeric::to_u16(day_of_month),
        wHour: crate::numeric::to_u16(secs / 3600),
        wMinute: crate::numeric::to_u16(secs / 60 % 60),
        wSecond: crate::numeric::to_u16(secs % 60),
        wMilliseconds: 0,
    };
    let mut utc = SYSTEMTIME::default();
    // SAFETY: both pointers are live SYSTEMTIME values, and a null time zone means the current one.
    if unsafe { TzSpecificLocalTimeToSystemTime(std::ptr::null(), &raw const local, &raw mut utc) }
        == 0
    {
        return 0;
    }
    let minutes = |time: &SYSTEMTIME| i64::from(time.wHour) * 60 + i64::from(time.wMinute);
    let date = |time: &SYSTEMTIME| (time.wYear, time.wMonth, time.wDay);
    let day = match date(&local).cmp(&date(&utc)) {
        std::cmp::Ordering::Less => -1440,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1440,
    };
    minutes(&local) - minutes(&utc) + day
}

pub(crate) fn build(database: &History, version: &str, limit: usize) -> Option<Batch> {
    let salt = database.salt();
    database.snapshot(|| build_from(database, version, limit, &salt))
}

fn build_from(database: &History, version: &str, limit: usize, salt: &str) -> Option<Batch> {
    let cursors = database.usage_cursors();
    let floors = database.usage_floors();
    if !cursors.contains_key(PARTY) {
        return None;
    }
    let newest_known = cursors
        .keys()
        .filter(|key| key.as_str() != PARTY && key.as_str() != PARTY_AT)
        .max()
        .cloned();
    let ends = database.log_ends();
    let newest = ends.last().map(|(log_name, _)| log_name.clone());
    let (own_names, others) = database.known_names();
    let mut scrub = Scrub::new(&own_names, &others);
    salt.clone_into(&mut scrub.salt);
    let mut out = Out {
        text: String::new(),
        previous: None,
        first: None,
        limit,
        retire: None,
    };
    let mut moved = Vec::new();
    let mut world_meta: Option<Option<String>> = None;
    for (name, end) in ends {
        let is_closed = newest.as_ref() != Some(&name);
        let end = end + u64::from(is_closed);
        let from = match cursors.get(&name) {
            Some(&log_name) => log_name,
            None if newest_known.as_ref().is_some_and(|key| name < *key) => end,
            None => 0,
        };
        if from >= end {
            world_meta = None;
            if !cursors.contains_key(&name) {
                moved.push((name, end));
            }
            continue;
        }
        if out.is_full() {
            break;
        }
        let seed = world_meta.get_or_insert_with(|| database.last_world_meta_before(&name));
        let floor = floors.get(&name).copied().unwrap_or(0);
        let to = log_lines(
            database,
            &name,
            (from, floor),
            is_closed,
            seed,
            &mut out,
            &mut scrub,
        );
        moved.push((name, to));
    }
    let party_from = cursors[PARTY];
    let mut party_to = party_from;
    let mut party_at = 0;
    let mut party = String::new();
    if !out.is_full() {
        for (sequence, record) in database.party_saved_after(party_from, MAX_PARTY) {
            if out.text.len() + party.len() >= limit {
                break;
            }
            party_to = sequence;
            party_at = party_at.max(record.at);
            out.first.get_or_insert(record.at);
            if let Some(line) = party_line(sequence, &record, &mut scrub) {
                party.push_str(&line);
                party.push('\n');
            }
        }
    }
    if party_to != party_from {
        moved.push((PARTY.to_string(), party_to));
        moved.push((PARTY_AT.to_string(), party_at));
    }
    if moved.is_empty() {
        return None;
    }
    out.text.push_str(&party);
    Some(sealed(version, salt, &out, moved))
}

fn sealed(version: &str, salt: &str, out: &Out, moved: Vec<(String, u64)>) -> Batch {
    let Some(first) = out.first else {
        return Batch {
            text: String::new(),
            cursors: moved,
        };
    };
    let version: String = version
        .chars()
        .filter(char::is_ascii_graphic)
        .take(32)
        .collect();
    let version = if version.is_empty() {
        "dev".to_string()
    } else {
        version
    };
    let id = hash(&[salt, &out.text], 2);
    let head = format!(
        "v2\t{version}\t{id}\t{}\t{}\t{}\n",
        day(first),
        unix(first),
        utc_offset_at(first)
    );
    Batch {
        text: head + &out.text,
        cursors: moved,
    }
}

pub(crate) fn compress(text: &str) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(text.as_bytes(), 6)
}

pub(crate) fn next(database: &History, version: &str) -> Option<(Batch, Vec<u8>)> {
    let mut limit = MAX_TEXT;
    loop {
        let batch = build(database, version, limit)?;
        let body = if batch.text.is_empty() {
            Vec::new()
        } else {
            compress(&batch.text)
        };
        if body.len() <= MAX_BODY || limit < 4096 {
            return Some((batch, body));
        }
        limit /= 2;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sent {
    Kept,
    Dropped,
    Retry,
}

pub(crate) fn outcome(status: Option<u32>) -> Sent {
    match status {
        Some(200..=299) => Sent::Kept,
        Some(400 | 413) => Sent::Dropped,
        _ => Sent::Retry,
    }
}

pub(crate) fn pass(
    database: &mut History,
    version: &str,
    is_on: &AtomicBool,
    pending: &mut Option<(Batch, Vec<u8>)>,
    mut post: impl FnMut(&[u8]) -> Option<u32>,
) {
    for _ in 0..MAX_BATCHES {
        if !is_on.load(Ordering::Relaxed) {
            *pending = None;
            return;
        }
        if pending.is_none() {
            *pending = next(database, version);
        }
        let Some((batch, body)) = pending.as_ref() else {
            return;
        };
        let sent = if body.is_empty() {
            Sent::Kept
        } else {
            outcome(post(body))
        };
        if sent == Sent::Retry {
            return;
        }
        if !is_on.load(Ordering::Relaxed) || !database.usage_commit(&batch.cursors) {
            *pending = None;
            return;
        }
        *pending = None;
    }
}

pub(crate) fn spawn(path: Option<PathBuf>) {
    let Some(path) = path else {
        return;
    };
    let _ = std::thread::Builder::new()
        .name("usage".into())
        .spawn(move || {
            std::thread::sleep(FIRST_WAIT);
            let mut database = None;
            let mut pending = None;
            loop {
                if IS_ENABLED.load(Ordering::Relaxed) {
                    if database.is_none() {
                        database = History::open(&path);
                    }
                    let mut has_failed = database.is_none();
                    if let Some(database) = database.as_mut() {
                        pass(
                            database,
                            crate::update::VERSION,
                            &IS_ENABLED,
                            &mut pending,
                            |body| {
                                let status = crate::relay::post_usage(body);
                                has_failed = outcome(status) == Sent::Retry;
                                status
                            },
                        );
                    }
                    IS_FAILING.store(
                        has_failed && IS_ENABLED.load(Ordering::Relaxed),
                        Ordering::Relaxed,
                    );
                } else {
                    pending = None;
                    IS_FAILING.store(false, Ordering::Relaxed);
                }
                std::thread::sleep(EVERY);
            }
        });
}
