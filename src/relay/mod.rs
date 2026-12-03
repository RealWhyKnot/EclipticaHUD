pub(crate) mod client;
pub(crate) mod party;
pub(crate) mod proto;
pub(crate) mod sha256;

use crate::game::state::Summary;
use proto::{Claim, Member, Message, Room, Totals};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub(crate) const DEFAULT_URL: &str = "wss://ecliptica.whyknot.dev/ws";
const SNAPSHOT_QUEUE: usize = 8;
const RUN_QUEUE: usize = 8;
const SEND_GAP_MS: u64 = 1000;
const RUN_GAP_MS: u64 = 5000;
const MAX_BACKOFF_SECONDS: u64 = 60;
const MAX_STEP: u32 = 5;
const STABLE_SECS: u64 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Want {
    pub url: String,
    pub location: String,
    pub user_id: String,
}

impl Want {
    pub(crate) fn room(&self) -> Room {
        proto::room_hash(&self.location)
    }

    pub(crate) fn member(&self) -> Member {
        proto::member_hash(&self.location, &self.user_id)
    }

    pub(crate) fn claim(&self) -> Claim {
        proto::claim_hash(key(), &self.location)
    }
}

fn key() -> &'static [u8; 32] {
    static KEY: OnceLock<[u8; 32]> = OnceLock::new();
    KEY.get_or_init(|| {
        if cfg!(test) {
            [0x42; 32]
        } else {
            let path = std::env::var_os("APPDATA")
                .map(|base| PathBuf::from(base).join("EclipticaHUD").join("relay.key"));
            load_or_make_key(path.as_deref(), fresh_key)
        }
    })
}

pub(crate) fn load_or_make_key(path: Option<&Path>, fresh: impl FnOnce() -> [u8; 32]) -> [u8; 32] {
    if let Some(key) = path
        .and_then(|key_path| std::fs::read_to_string(key_path).ok())
        .and_then(|text| key_from_hex(&text))
    {
        return key;
    }
    let key = fresh();
    if let Some(key_path) = path {
        if let Some(directory) = key_path.parent() {
            let _ = std::fs::create_dir_all(directory);
        }
        let _ = std::fs::write(key_path, sha256::hex(&key));
    }
    key
}

pub(crate) fn key_from_hex(text: &str) -> Option<[u8; 32]> {
    let bytes = text.trim().as_bytes();
    if bytes.len() != 64 || !bytes.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let mut out = [0u8; 32];
    for (index, pair) in bytes.chunks(2).enumerate() {
        let pair_text = std::str::from_utf8(pair).ok()?;
        out[index] = u8::from_str_radix(pair_text, 16).ok()?;
    }
    Some(out)
}

fn fresh_key() -> [u8; 32] {
    use windows_sys::Win32::Security::Cryptography::{
        BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
    };
    let mut key = [0u8; 32];
    // SAFETY: the buffer pointer and length describe `k`, which outlives the call.
    let is_ok = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            key.as_mut_ptr(),
            crate::numeric::to_u32(key.len()),
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } >= 0;
    if is_ok {
        key
    } else {
        let seed: Vec<u8> = (0..8).flat_map(|_| random().to_le_bytes()).collect();
        sha256::sha256(&[&seed])
    }
}

pub(crate) fn want(is_active: bool, location: Option<&str>, user_id: Option<&str>) -> Option<Want> {
    if !is_active {
        return None;
    }
    let location = location.filter(|candidate| candidate.starts_with("wrld_"))?;
    let user_id = user_id.filter(|candidate| candidate.starts_with("usr_"))?;
    Some(Want {
        url: relay_url().to_string(),
        location: location.to_string(),
        user_id: user_id.to_string(),
    })
}

fn relay_url() -> &'static str {
    static URL: OnceLock<String> = OnceLock::new();
    URL.get_or_init(|| url_from(std::env::var("EHUD_RELAY_URL").ok().as_deref()))
}

pub(crate) fn url_from(environment: Option<&str>) -> String {
    environment
        .map(str::trim)
        .filter(|candidate| Url::parse(candidate).is_some())
        .unwrap_or(DEFAULT_URL)
        .to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Url {
    pub is_secure: bool,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl Url {
    pub(crate) fn parse(text: &str) -> Option<Url> {
        let (is_secure, rest) = if let Some(without_scheme) = text.strip_prefix("wss://") {
            (true, without_scheme)
        } else {
            (false, text.strip_prefix("ws://")?)
        };
        let (authority, path) = match rest.find('/') {
            Some(split_at) => (&rest[..split_at], &rest[split_at..]),
            None => (rest, "/"),
        };
        let default = if is_secure { 443 } else { 80 };
        let (host, port) = if let Some(ipv6) = authority.strip_prefix('[') {
            let (bracketed_host, tail) = ipv6.split_once(']')?;
            let port = match tail.strip_prefix(':') {
                Some(port_text) => port_text.parse().ok()?,
                None if tail.is_empty() => default,
                None => return None,
            };
            (bracketed_host, port)
        } else {
            match authority.rsplit_once(':') {
                Some((bracketed_host, port_text)) => (bracketed_host, port_text.parse().ok()?),
                None => (authority, default),
            }
        };
        let is_host_ok = !host.is_empty()
            && host.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | ':')
            });
        let is_path_ok = path.chars().all(|character| character.is_ascii_graphic());
        let is_scheme_ok = is_secure || is_loopback(host);
        (is_host_ok && is_path_ok && is_scheme_ok && port != 0).then(|| Url {
            is_secure,
            host: host.to_string(),
            port,
            path: path.to_string(),
        })
    }
}

fn is_loopback(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost")
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

#[derive(Debug, Default)]
pub(crate) struct Backoff {
    fails: u32,
}

impl Backoff {
    pub(crate) fn next_ms(&mut self, random: u64) -> u64 {
        let base = (2u64 << self.fails.min(MAX_STEP)).min(MAX_BACKOFF_SECONDS) * 1000;
        self.fails = self.fails.saturating_add(1);
        base + random % (base / 4 + 1)
    }

    pub(crate) fn max_ms(&mut self, random: u64) -> u64 {
        self.fails = self.fails.max(MAX_STEP);
        self.next_ms(random)
    }

    pub(crate) fn reset(&mut self) {
        self.fails = 0;
    }

    pub(crate) fn after_session(&mut self, lived: Duration) {
        if lived.as_secs() >= STABLE_SECS {
            self.reset();
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Throttle {
    sent: Option<Totals>,
    at: Option<u64>,
    pub downgrade_dmg2: bool,
}

fn same_sent(sent: Option<Totals>, next: Option<Totals>, downgrade_dmg2: bool) -> bool {
    match (sent, next) {
        (None, None) => true,
        (Some(previous), Some(current)) if downgrade_dmg2 => {
            (previous.dealt, previous.taken, previous.life)
                == (current.dealt, current.taken, current.life)
        }
        (Some(previous), Some(current)) => previous == current,
        _ => false,
    }
}

fn end_flags(totals: Option<Totals>) -> u8 {
    totals.map_or(0, |value| value.flags & proto::BOSS_END_FLAGS)
}

impl Throttle {
    pub(crate) fn new(downgrade_dmg2: bool) -> Self {
        Throttle {
            downgrade_dmg2,
            ..Throttle::default()
        }
    }

    pub(crate) fn is_already_sent(&self, damage: Option<Totals>) -> bool {
        same_sent(self.sent, damage.map(Totals::capped), self.downgrade_dmg2)
    }

    pub(crate) fn due(&mut self, now_ms: u64, damage: Option<Totals>) -> Option<Message> {
        let capped = damage.map(Totals::capped);
        if same_sent(self.sent, capped, self.downgrade_dmg2) {
            return None;
        }
        let is_urgent = !self.downgrade_dmg2 && (end_flags(capped) & !end_flags(self.sent)) != 0;
        if !is_urgent
            && self
                .at
                .is_some_and(|sent_at| now_ms < sent_at + SEND_GAP_MS)
        {
            return None;
        }
        self.sent = capped;
        self.at = Some(now_ms);
        Some(match capped {
            None => Message::End,
            Some(totals) if self.downgrade_dmg2 => Message::Damage(totals),
            Some(totals) => Message::Damage3(totals),
        })
    }

    pub(crate) fn wait_ms(&self, now_ms: u64, damage: Option<Totals>) -> u64 {
        let capped = damage.map(Totals::capped);
        let is_pending = !same_sent(self.sent, capped, self.downgrade_dmg2);
        if is_pending && !self.downgrade_dmg2 && (end_flags(capped) & !end_flags(self.sent)) != 0 {
            return 1;
        }
        match (is_pending, self.at) {
            (true, Some(sent_at)) => (sent_at + SEND_GAP_MS).saturating_sub(now_ms).max(1),
            (true, None) => 1,
            (false, _) => SEND_GAP_MS,
        }
    }
}

#[derive(Debug, Default, PartialEq)]
enum LastRun {
    #[default]
    Never,
    Sent(Option<Summary>),
}

impl LastRun {
    fn matches(&self, run: Option<&Summary>) -> bool {
        matches!(self, LastRun::Sent(sent) if sent.as_ref() == run)
    }
}

#[derive(Debug, Default)]
pub(crate) struct RunThrottle {
    sent: LastRun,
    at: Option<u64>,
}

impl RunThrottle {
    pub(crate) fn is_due(&mut self, now_ms: u64, run: Option<&Summary>) -> bool {
        if self.sent.matches(run) || self.at.is_some_and(|sent_at| now_ms < sent_at + RUN_GAP_MS) {
            return false;
        }
        self.sent = LastRun::Sent(run.cloned());
        self.at = Some(now_ms);
        true
    }

    pub(crate) fn wait_ms(&self, now_ms: u64, run: Option<&Summary>) -> u64 {
        let is_pending = !self.sent.matches(run);
        match (is_pending, self.at) {
            (true, Some(sent_at)) => (sent_at + RUN_GAP_MS).saturating_sub(now_ms).max(1),
            (true, None) => 1,
            (false, _) => RUN_GAP_MS,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct OwnRun {
    pub summary: Summary,
    pub now: u64,
    pub at: Instant,
}

impl OwnRun {
    pub(crate) fn encode(&self) -> Vec<u8> {
        let now = self.now + self.at.elapsed().as_secs();
        proto::encode_run(&self.summary, now)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct PeerRun {
    pub at: Instant,
    pub room: Room,
    pub held: u32,
    pub payload: Vec<u8>,
}

impl PeerRun {
    pub(crate) fn summary(&self, now: u64) -> Option<Summary> {
        let held = u64::from(self.held) + self.at.elapsed().as_secs();
        proto::decode_run(&self.payload, now.saturating_sub(held))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Link {
    #[default]
    Off,
    Connecting,
    Connected,
    Retrying,
    Full,
    Taken,
}

#[derive(Debug, Clone)]
pub(crate) struct Snapshot {
    pub at: Instant,
    pub room: Room,
    pub entries: Vec<(Member, Totals)>,
}

#[derive(Default)]
struct Shared {
    want: Option<Want>,
    damage: Option<Totals>,
    pending_end: Option<Totals>,
    is_running: bool,
    link: Link,
    session: u64,
    snapshots: VecDeque<Snapshot>,
    run: Option<OwnRun>,
    runs: VecDeque<PeerRun>,
}

impl Shared {
    fn end_session(&mut self) {
        self.session += 1;
        self.snapshots.clear();
        self.runs.clear();
        self.pending_end = None;
    }
}

pub(crate) struct Hub {
    shared: Mutex<Shared>,
    condition: Condvar,
}

pub(crate) static HUB: Hub = Hub::new();

#[derive(Default)]
pub(crate) struct Poll {
    pub link: Link,
    pub session: u64,
    pub snapshots: Vec<Snapshot>,
    pub runs: Vec<PeerRun>,
}

pub(crate) trait Relay: Sync {
    fn sync(&'static self, want: Option<Want>, damage: Option<Totals>);
    fn poll(&self) -> Poll;
    fn share_run(&self, _run: Option<Summary>, _now: u64) {}
}

impl Relay for Hub {
    fn sync(&'static self, want: Option<Want>, damage: Option<Totals>) {
        Hub::sync(self, want, damage);
    }

    fn share_run(&self, run: Option<Summary>, now: u64) {
        Hub::share_run(self, run, now);
    }

    fn poll(&self) -> Poll {
        Hub::poll(self)
    }
}

impl Hub {
    pub(crate) const fn new() -> Self {
        Hub {
            shared: Mutex::new(Shared {
                want: None,
                damage: None,
                pending_end: None,
                is_running: false,
                link: Link::Off,
                session: 0,
                snapshots: VecDeque::new(),
                run: None,
                runs: VecDeque::new(),
            }),
            condition: Condvar::new(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) fn sync(&'static self, want: Option<Want>, damage: Option<Totals>) {
        let mut state = self.lock();
        let has_changed = state.want != want || state.damage != damage;
        if state.want != want {
            state.pending_end = None;
        } else if damage.is_none()
            && let Some(previous) = state.damage
            && previous.flags & (proto::BOSS_END_FLAGS | proto::FLAG_IS_KILL) != 0
        {
            state.pending_end = Some(previous);
        }
        state.want = want;
        state.damage = damage;
        if state.want.is_some() && !state.is_running {
            let spawned = std::thread::Builder::new()
                .name("ehud-relay".into())
                .spawn(move || client::run(self));
            if spawned.is_ok() {
                state.is_running = true;
                state.link = Link::Connecting;
            } else {
                state.link = Link::Retrying;
            }
        }
        drop(state);
        if has_changed {
            self.condition.notify_all();
        }
    }

    pub(crate) fn share_run(&self, run: Option<Summary>, now: u64) {
        let mut state = self.lock();
        if state.run.as_ref().map(|shared_run| &shared_run.summary) == run.as_ref() {
            return;
        }
        state.run = run.map(|summary| OwnRun {
            summary,
            now,
            at: Instant::now(),
        });
        drop(state);
        self.condition.notify_all();
    }

    pub(crate) fn poll(&self) -> Poll {
        let mut state = self.lock();
        Poll {
            link: state.link,
            session: state.session,
            snapshots: state.snapshots.drain(..).collect(),
            runs: state.runs.drain(..).collect(),
        }
    }

    pub(crate) fn shutdown(&'static self, wait: Duration) -> bool {
        self.sync(None, None);
        let deadline = Instant::now() + wait;
        let mut state = self.lock();
        while state.is_running {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            state = self
                .condition
                .wait_timeout(state, left)
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
        drop(state);
        true
    }

    fn push_snapshot(&self, session: u64, snapshot: Snapshot) {
        let mut state = self.lock();
        if state.session != session || state.link != Link::Connected {
            return;
        }
        if state.snapshots.len() >= SNAPSHOT_QUEUE {
            state.snapshots.pop_front();
        }
        state.snapshots.push_back(snapshot);
    }

    fn push_run(&self, session: u64, run: PeerRun) {
        let mut state = self.lock();
        if state.session != session || state.link != Link::Connected {
            return;
        }
        if state.runs.len() >= RUN_QUEUE {
            state.runs.pop_front();
        }
        state.runs.push_back(run);
    }

    fn set_link(&self, link: Link) -> u64 {
        let mut state = self.lock();
        if link == Link::Connected || state.link == Link::Connected {
            state.end_session();
        }
        state.link = link;
        state.session
    }
}

pub(crate) fn usage_url(relay: &str) -> Option<Url> {
    let url = Url::parse(relay)?;
    Some(Url {
        path: "/usage".to_string(),
        ..url
    })
}

pub(crate) fn post_usage(body: &[u8]) -> Option<u32> {
    client::post(&usage_url(relay_url())?, body)
}

pub(crate) fn post_board(body: &[u8]) -> Option<u32> {
    let url = usage_url(relay_url())?;
    client::post(
        &Url {
            path: "/board".to_string(),
            ..url
        },
        body,
    )
}

pub(crate) fn random() -> u64 {
    use std::hash::BuildHasher;
    std::collections::hash_map::RandomState::new().hash_one(Instant::now())
}

#[cfg(test)]
pub(crate) mod tests;
