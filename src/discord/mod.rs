mod activity;
mod art;
mod assets;
mod catalog;
mod ipc;
mod log;
mod redact;

pub(crate) use activity::{Activity, activity};
use activity::{clip, escape_json, is_valid_location};
use assets::AssetCache;
use ipc::{Connection, DIAGNOSTIC_CLIP, set_activity_command};
pub(crate) use log::init as log_init;
use redact::redact;

use crate::game::names::{boss_name, phase_name, stage_name};
use crate::game::run::base_name;
use crate::game::state::{GameState, Life, Mode};
use crate::update::{REPOSITORY, json_str};
use std::fs::File;
use std::io::{self, Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use tracing::info;

pub(crate) const APP_ID: &str = "1549108707449905243";

const RETRY: Duration = Duration::from_secs(15);

const SEND_GAP: Duration = Duration::from_secs(15);

const POLL: Duration = Duration::from_millis(250);

const JOIN_WAIT: Duration = Duration::from_secs(45);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Link {
    Off,
    Waiting,
    Connected,
    Rejected,
}

static LINK: AtomicU8 = AtomicU8::new(0);

pub(crate) fn link() -> Link {
    match LINK.load(Ordering::Relaxed) {
        1 => Link::Waiting,
        2 => Link::Connected,
        3 => Link::Rejected,
        _ => Link::Off,
    }
}

pub(super) fn set_link(link: Link) {
    let value = match link {
        Link::Off => 0,
        Link::Waiting => 1,
        Link::Connected => 2,
        Link::Rejected => 3,
    };
    if LINK.swap(value, Ordering::Relaxed) != value {
        info!("link {link:?}");
    }
}

fn launch_vrchat(location: &str) {
    if !is_valid_location(location) {
        info!("ignored join with an unexpected location");
        return;
    }
    info!("joining {}", location.split(':').next().unwrap_or_default());
    #[cfg(not(test))]
    {
        let uri = format!("vrchat://launch?ref=vrchat.com&id={location}");
        if let Err(error) = std::process::Command::new("explorer.exe").arg(uri).spawn() {
            info!("launching VRChat failed: {error}");
        }
    }
}

fn connect() -> Option<Connection> {
    if cfg!(test) { None } else { Connection::open() }
}

#[derive(Clone, PartialEq, Eq)]
enum Message {
    Show(Option<Box<Activity>>),
    Off,
}

struct PresenceSlot {
    want: Message,
    version: u64,
    is_closed: bool,
}

pub(crate) struct Presence {
    slot: Arc<(Mutex<PresenceSlot>, Condvar)>,
    last: Message,
    start_anchor: Option<(u64, u64)>,
}

impl Presence {
    pub(crate) fn new() -> Presence {
        catalog::spawn_refresh();
        let slot = Arc::new((
            Mutex::new(PresenceSlot {
                want: Message::Off,
                version: 0,
                is_closed: false,
            }),
            Condvar::new(),
        ));
        let worker_slot = Arc::clone(&slot);
        std::thread::spawn(move || worker(&worker_slot));
        Presence {
            slot,
            last: Message::Off,
            start_anchor: None,
        }
    }

    fn publish(&self, next: Message) {
        let mut guard = self
            .slot
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.want = next;
        guard.version = guard.version.wrapping_add(1);
        drop(guard);
        self.slot.1.notify_one();
    }

    pub(crate) fn show(&mut self, mut activity: Option<Activity>) {
        if let Some(item) = activity.as_mut() {
            item.stabilize_start(&mut self.start_anchor);
        } else {
            self.start_anchor = None;
        }
        let next = Message::Show(activity.map(Box::new));
        if self.last != next {
            self.publish(next.clone());
            self.last = next;
        }
    }

    pub(crate) fn off(&mut self) {
        self.publish(Message::Off);
        self.last = Message::Off;
        self.start_anchor = None;
    }
}

impl Drop for Presence {
    fn drop(&mut self) {
        let mut guard = self
            .slot
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.is_closed = true;
        drop(guard);
        self.slot.1.notify_one();
    }
}

struct WorkerState {
    sent: Message,
    sent_payload: Option<String>,
    assets: AssetCache,
    next_send: Instant,
}

impl WorkerState {
    fn new() -> WorkerState {
        WorkerState {
            sent: Message::Off,
            sent_payload: None,
            assets: AssetCache::default(),
            next_send: Instant::now(),
        }
    }

    fn reset_connection(&mut self) {
        self.sent = Message::Off;
        self.sent_payload = None;
        self.assets.reset_connection();
    }

    fn pump_and_send(
        &mut self,
        active: &mut Connection,
        activity: Option<&Activity>,
    ) -> io::Result<()> {
        let pumped = active.pump()?;
        let now = Instant::now();
        for join in &pumped.joins {
            launch_vrchat(join);
        }
        for reply in &pumped.replies {
            self.assets.on_reply(reply, now);
        }
        let is_recovering = self.assets.recovery_ready(now);
        let is_retry_due = activity.is_some_and(|item| self.assets.has_expired_cooldown(item, now));
        let is_shown = matches!(&self.sent, Message::Show(shown) if shown.as_deref() == activity);
        let should_send = if is_recovering {
            true
        } else if !is_shown || is_retry_due {
            now >= self.next_send
        } else {
            false
        };
        if !should_send {
            return Ok(());
        }
        let process_id = std::process::id();
        let rendered = activity.map(|item| {
            let (large, small) = self.assets.pick_images(item, now);
            let json = item.render_json(&large, small.as_deref());
            (json, large, small)
        });
        let next_json = rendered.as_ref().map(|(json, _, _)| json.as_str());
        let is_duplicate_payload = !is_recovering
            && !is_retry_due
            && self.sent_payload.as_deref() == next_json
            && is_shown;
        if is_duplicate_payload {
            return Ok(());
        }
        let nonce = active.command(|nonce| set_activity_command(process_id, nonce, next_json))?;
        if let (Some(item), Some((_, large, small))) = (activity, &rendered) {
            self.assets
                .record_sent(nonce, item, large, small.as_deref());
        } else {
            self.assets.reset_connection();
        }
        info!(
            "set_activity {}",
            next_json.map_or_else(
                || "clear".to_string(),
                |detail| redact(detail).chars().take(DIAGNOSTIC_CLIP).collect()
            )
        );
        self.sent = Message::Show(activity.cloned().map(Box::new));
        self.sent_payload = next_json.map(str::to_string);
        self.next_send = now + SEND_GAP;
        Ok(())
    }
}

fn worker(slot: &(Mutex<PresenceSlot>, Condvar)) {
    let mut seen_version = 0u64;
    let mut state = WorkerState::new();
    let mut connection: Option<Connection> = None;
    let mut next_try = Instant::now();
    loop {
        let want = {
            let mut guard = slot
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if guard.version == seen_version && !guard.is_closed {
                guard = slot
                    .1
                    .wait_timeout(guard, POLL)
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .0;
            }
            if guard.is_closed {
                return;
            }
            seen_version = guard.version;
            guard.want.clone()
        };
        let Message::Show(activity) = &want else {
            if let Some(mut active) = connection.take() {
                if matches!(state.sent, Message::Show(Some(_))) {
                    let process_id = std::process::id();
                    let _ = active.command(|nonce| set_activity_command(process_id, nonce, None));
                }
                state.reset_connection();
            }
            set_link(Link::Off);
            continue;
        };
        if connection.is_none() {
            if Instant::now() < next_try {
                continue;
            }
            if let Some(active) = connect() {
                connection = Some(active);
                state.reset_connection();
                set_link(Link::Connected);
            } else {
                next_try = Instant::now() + RETRY;
                set_link(Link::Waiting);
                continue;
            }
        }
        let Some(active) = connection.as_mut() else {
            continue;
        };
        if let Err(error) = state.pump_and_send(active, activity.as_deref()) {
            info!("connection lost: {error}");
            connection = None;
            state.assets.reset_connection();
            next_try = Instant::now() + RETRY;
            set_link(Link::Waiting);
        }
    }
}

pub(crate) fn join_listener() {
    let deadline = Instant::now() + JOIN_WAIT;
    let mut connection = None;
    while Instant::now() < deadline {
        if connection.is_none() {
            connection = connect();
        }
        match connection.as_mut().map(Connection::pump) {
            Some(Ok(pumped)) => {
                if let Some(join) = pumped.joins.first() {
                    launch_vrchat(join);
                    return;
                }
            }
            Some(Err(error)) => {
                info!("join listener lost Discord: {error}");
                connection = None;
            }
            None => {}
        }
        std::thread::sleep(POLL);
    }
    info!("join listener gave up waiting");
}

pub(crate) fn register_scheme() {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
    if cfg!(test) {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe = exe.display().to_string();
    let key = format!(r"Software\Classes\discord-{APP_ID}");
    let values = [
        (key.clone(), None, format!("URL:Run game {APP_ID} protocol")),
        (key.clone(), Some("URL Protocol"), String::new()),
        (format!(r"{key}\DefaultIcon"), None, exe.clone()),
        (
            format!(r"{key}\shell\open\command"),
            None,
            format!("\"{exe}\" --discord-join"),
        ),
    ];
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain(std::iter::once(0)).collect() };
    for (sub, name, data) in values {
        let sub = wide(&sub);
        let name = name.map(wide);
        let data = wide(&data);
        // SAFETY: every pointer is a NUL-terminated UTF-16 buffer that outlives the call, and the size is its byte length.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                sub.as_ptr(),
                name.as_ref()
                    .map_or(std::ptr::null(), std::vec::Vec::as_ptr),
                REG_SZ,
                data.as_ptr().cast(),
                crate::numeric::to_u32(data.len() * 2),
            )
        };
        if status != 0 {
            info!("registering the join handler failed: {status}");
            return;
        }
    }
}
