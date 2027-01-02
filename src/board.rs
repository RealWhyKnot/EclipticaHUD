use crate::game::event::{Event, parse_message};
use crate::game::names::boss_name;
use crate::game::run::base_name;
use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

const MAGIC: &str = "eboard 2";
const MAX_TEXT: usize = 40;
const MAX_WORLD_LABEL: usize = 32;
const MAX_MESSAGE: usize = 1000;
const MAX_LINES: usize = 4000;
const MAX_BYTES: usize = 200 * 1024;
const MAX_QUEUE: usize = 900;
const FRESH: u64 = 60;
const EVERY: Duration = Duration::from_secs(1);
const BACKOFF: [u64; 4] = [1, 2, 4, 8];

const STREAM: &[&str] = &[
    "ECLIPTICA",
    "ENEMY ",
    "Enemy ",
    "Boss ",
    "Tracking boss",
    "Backup Active",
    "No backup active",
    "Advancing Stage",
    "fading out music",
    "Local controller",
    "STRIKE DMG",
    "NON-STRIKE DMG",
    "Dealing ",
    "damage has been taken",
    "spawn token",
    "Initializing Enemy",
    "Retiring Enemy",
    "[Behaviour] OnLeftRoom",
    "VRCApplication: HandleApplicationQuit",
];

pub(crate) const OK: u8 = 0;
pub(crate) const FAILING: u8 = 1;
pub(crate) const TAKEN: u8 = 2;

pub(crate) static IS_ENABLED: AtomicBool = AtomicBool::new(false);
pub(crate) static STATUS: AtomicU8 = AtomicU8::new(OK);
pub(crate) static IS_DELETING: AtomicBool = AtomicBool::new(false);

pub(crate) fn is_streamed(message: &str) -> bool {
    STREAM.iter().any(|prefix| message.starts_with(prefix))
}

fn clean(message: &str) -> String {
    message
        .trim_end()
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .take(MAX_MESSAGE)
        .collect()
}

fn short(text: &str) -> String {
    clip(text, MAX_TEXT)
}

fn world_label(text: &str) -> String {
    let label = clip(text, MAX_WORLD_LABEL);
    if label.to_ascii_lowercase().contains("usr_") {
        String::new()
    } else {
        label
    }
}

fn clip(text: &str, max: usize) -> String {
    text.trim()
        .chars()
        .filter(|character| !character.is_control())
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

pub(crate) fn label(message: &str) -> Option<(String, String)> {
    let Some(Event::BossFight { name, .. }) = parse_message(message) else {
        return None;
    };
    let base = base_name(&name);
    let is_ok = !base.is_empty()
        && base.len() <= MAX_TEXT
        && base
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    let shown = short(&boss_name(base));
    (is_ok && !shown.is_empty()).then(|| (base.to_string(), shown))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Header {
    pub name: String,
    pub party: u32,
    pub room: String,
    pub should_share_name: bool,
    pub world_version: Option<u32>,
    pub world_label: String,
    pub world_updated: String,
}

impl Header {
    pub(crate) fn is_valid(&self) -> bool {
        !self.name.is_empty() && !self.name.to_ascii_lowercase().contains("usr_")
    }
}

pub(crate) fn body(
    key: &str,
    stream: &str,
    seq: u64,
    now_ms: u64,
    header: &Header,
    lines: &[(u64, String)],
) -> String {
    let mut out = format!(
        "{MAGIC}\nkey {key}\nname {}\nstream {stream}\nseq {seq}\nnow {now_ms}\nparty {}\nroom {}\n",
        short(&header.name),
        header.party.max(1),
        header.room
    );
    if header.should_share_name {
        out.push_str("share name\n");
    }
    let world_label = world_label(&header.world_label);
    if header.world_version.is_some() || !world_label.is_empty() {
        let _ = writeln!(
            out,
            "world {}\t{}\t{}",
            header.world_version.unwrap_or(0),
            world_label,
            short(&header.world_updated)
        );
    }
    let labels: BTreeMap<String, String> = lines
        .iter()
        .filter_map(|(_, message)| label(message))
        .collect();
    for (base, shown) in labels {
        let _ = writeln!(out, "label {base}\t{shown}");
    }
    for (timestamp, message) in lines {
        let _ = writeln!(out, "{timestamp}\t{message}");
    }
    out
}

pub(crate) fn forget_body(key: &str) -> String {
    format!("{MAGIC}\nkey {key}\nforget\n")
}

pub(crate) fn is_valid_key(key: &str) -> bool {
    key.len() == 64 && key.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(crate) fn random_hex(bytes: usize) -> String {
    use windows_sys::Win32::Security::Cryptography::{
        BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
    };
    let mut buf = vec![0u8; bytes];
    // SAFETY: the buffer pointer and length describe `buf`, which outlives the call.
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            buf.as_mut_ptr(),
            crate::numeric::to_u32(buf.len()),
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status != 0 {
        for chunk in buf.chunks_mut(8) {
            let random_bytes = crate::relay::random().to_le_bytes();
            chunk.copy_from_slice(&random_bytes[..chunk.len()]);
        }
    }
    crate::relay::sha256::hex(&buf)
}

pub(crate) fn new_key() -> String {
    random_hex(32)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reply {
    Done,
    Taken,
    Refused,
    Retry,
}

pub(crate) fn reply(status: Option<u32>) -> Reply {
    match status {
        Some(200..=299) => Reply::Done,
        Some(409) => Reply::Taken,
        Some(400..=499) => Reply::Refused,
        _ => Reply::Retry,
    }
}

pub(crate) struct Outbox {
    stream: String,
    sequence: u64,
    lines: Vec<(u64, String)>,
    flushed: Option<Instant>,
    queue: VecDeque<String>,
    should_forget: bool,
    fails: usize,
}

impl Default for Outbox {
    fn default() -> Outbox {
        Outbox {
            stream: random_hex(8),
            sequence: 0,
            lines: Vec::new(),
            flushed: None,
            queue: VecDeque::new(),
            should_forget: false,
            fails: 0,
        }
    }
}

pub(crate) enum Job {
    Forget,
    Send(String),
}

impl Outbox {
    pub(crate) fn restart(&mut self) {
        self.stream = random_hex(8);
        self.sequence = 0;
        self.lines.clear();
        self.queue.clear();
    }

    pub(crate) fn push(&mut self, lines: impl IntoIterator<Item = (u64, String)>) {
        if self.should_forget {
            return;
        }
        self.lines.extend(lines);
    }

    pub(crate) fn flush(
        &mut self,
        key: &str,
        header: impl FnOnce() -> Header,
        now_ms: u64,
        at: Instant,
    ) {
        if self.should_forget {
            self.lines.clear();
            return;
        }
        if self.lines.is_empty()
            || self
                .flushed
                .is_some_and(|flushed_at| at.duration_since(flushed_at) < EVERY)
        {
            return;
        }
        self.flushed = Some(at);
        let built = header();
        if !built.is_valid() {
            self.lines.clear();
            return;
        }
        while !self.lines.is_empty() {
            let mut bytes = 0;
            let count = self
                .lines
                .iter()
                .take(MAX_LINES)
                .take_while(|(_, message)| {
                    bytes += message.len() + 24;
                    bytes <= MAX_BYTES
                })
                .count()
                .max(1);
            let part: Vec<(u64, String)> = self.lines.drain(..count).collect();
            self.queue.push_back(body(
                key,
                &self.stream,
                self.sequence,
                now_ms,
                &built,
                &part,
            ));
            self.sequence += 1;
        }
        if self.queue.len() > MAX_QUEUE {
            self.restart();
        }
    }

    pub(crate) fn forget(&mut self) {
        self.restart();
        self.should_forget = true;
    }

    pub(crate) fn job(&self, is_enabled: bool) -> Option<Job> {
        if self.should_forget {
            return Some(Job::Forget);
        }
        if !is_enabled {
            return None;
        }
        self.queue.front().cloned().map(Job::Send)
    }

    pub(crate) fn done(&mut self, job: &Job, reply: Reply) -> (u8, Option<Duration>) {
        if reply == Reply::Retry {
            let wait = BACKOFF[self.fails.min(BACKOFF.len() - 1)];
            self.fails += 1;
            return (FAILING, Some(Duration::from_secs(wait)));
        }
        self.fails = 0;
        match job {
            Job::Forget => {
                self.should_forget = false;
                self.restart();
                let status = if reply == Reply::Done { OK } else { FAILING };
                return (status, None);
            }
            Job::Send(text) => {
                if self.queue.front() == Some(text) {
                    self.queue.pop_front();
                }
            }
        }
        (if reply == Reply::Taken { TAKEN } else { OK }, None)
    }
}

static OUTBOX: Mutex<Option<Outbox>> = Mutex::new(None);
static KEY: Mutex<String> = Mutex::new(String::new());
static WAKE: Condvar = Condvar::new();

fn with<Out>(action: impl FnOnce(&mut Outbox) -> Out) -> Out {
    let mut guard = OUTBOX
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let out = action(guard.get_or_insert_with(Outbox::default));
    drop(guard);
    WAKE.notify_all();
    out
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| crate::numeric::to_u64(elapsed.as_millis()))
}

pub(crate) fn is_fresh(utc: u64, now: u64) -> bool {
    utc.saturating_add(FRESH) >= now
}

fn live_stage(lines: &[(u64, String)], now: u64) -> usize {
    let mut from = lines.len();
    for (index, (utc, message)) in lines.iter().enumerate() {
        match parse_message(message) {
            Some(Event::Stage { .. }) => from = index,
            Some(Event::Intermission | Event::Lobby | Event::RoomLeft) => from = lines.len(),
            Some(Event::BossFight { .. }) if !is_fresh(*utc, now) => from = lines.len(),
            _ => {}
        }
    }
    from
}

pub(crate) fn sendable(mut lines: Vec<(u64, String)>, now: u64) -> Vec<(u64, String)> {
    let mut current = lines.split_off(live_stage(&lines, now));
    lines.retain(|(utc, _)| is_fresh(*utc, now));
    lines.append(&mut current);
    lines
}

pub(crate) fn feed(kept: &[(u64, String)], header: impl FnOnce() -> Header) {
    if !IS_ENABLED.load(Ordering::Acquire) || IS_DELETING.load(Ordering::Acquire) {
        return;
    }
    let now_ms = unix_ms();
    let now = now_ms / 1000;
    let lines = kept
        .iter()
        .filter(|(_, message)| is_streamed(message))
        .map(|(timestamp, message)| (crate::usage::utc_unix(*timestamp), clean(message)))
        .collect();
    let lines = sendable(lines, now);
    let key = KEY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let mut guard = OUTBOX
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let outbox = guard.get_or_insert_with(Outbox::default);
    if outbox.should_forget {
        return;
    }
    outbox.push(lines);
    let had = outbox.queue.len();
    outbox.flush(&key, header, now_ms, Instant::now());
    let has_grown = outbox.queue.len() != had;
    drop(guard);
    if has_grown {
        WAKE.notify_all();
    }
}

pub(crate) fn forget() {
    IS_DELETING.store(true, Ordering::SeqCst);
    with(Outbox::forget);
}

pub(crate) fn spawn(key: String, forgot: impl Fn() + Send + 'static) {
    KEY.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone_from(&key);
    let _ = std::thread::Builder::new()
        .name("board".into())
        .spawn(move || {
            let mut guard = OUTBOX
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut until = Some(Instant::now());
            loop {
                guard = match until {
                    Some(deadline) => {
                        WAKE.wait_timeout(guard, deadline.saturating_duration_since(Instant::now()))
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .0
                    }
                    None => WAKE
                        .wait(guard)
                        .unwrap_or_else(std::sync::PoisonError::into_inner),
                };
                if until.is_some_and(|deadline| Instant::now() < deadline) {
                    continue;
                }
                let outbox = guard.get_or_insert_with(Outbox::default);
                let is_enabled = IS_ENABLED.load(Ordering::Relaxed);
                if !is_enabled && !outbox.should_forget {
                    outbox.restart();
                }
                let Some(job) = outbox.job(is_enabled) else {
                    until = None;
                    if !is_enabled {
                        STATUS.store(OK, Ordering::Relaxed);
                    }
                    continue;
                };
                let text = match &job {
                    Job::Forget => forget_body(&key),
                    Job::Send(text) => text.clone(),
                };
                drop(guard);
                let outcome = reply(crate::relay::post_board(text.as_bytes()));
                guard = OUTBOX
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let outbox = guard.get_or_insert_with(Outbox::default);
                let (status, retry) = outbox.done(&job, outcome);
                let forget_finished = matches!(job, Job::Forget) && !outbox.should_forget;
                STATUS.store(status, Ordering::Relaxed);
                until = Some(Instant::now() + retry.unwrap_or(Duration::ZERO));
                if forget_finished {
                    IS_DELETING.store(false, Ordering::SeqCst);
                    drop(guard);
                    forgot();
                    guard = OUTBOX
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                }
            }
        });
}
