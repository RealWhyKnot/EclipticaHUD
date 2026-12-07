mod activity;
mod art;
mod catalog;
mod ipc;
mod log;
mod redact;

pub(crate) use activity::activity;
use activity::{clip, escape_json, is_valid_location};
use ipc::{Connection, DIAGNOSTIC_CLIP, set_activity_command};
pub(crate) use log::init as log_init;
use redact::redact;

use crate::game::names::{boss_name, phase_name, stage_name};
use crate::game::run::base_name;
use crate::game::state::{GameState, Life, Mode};
use crate::update::{REPOSITORY, json_str};
use std::fs::File;
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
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

#[derive(Clone, PartialEq)]
enum Message {
    Show(Option<String>),
    Off,
}

pub(crate) struct Presence {
    sender: Sender<Message>,
    last: Message,
}

impl Presence {
    pub(crate) fn new() -> Presence {
        catalog::spawn_refresh();
        let (sender, receiver) = channel();
        std::thread::spawn(move || worker(&receiver));
        Presence {
            sender,
            last: Message::Off,
        }
    }

    pub(crate) fn show(&mut self, activity: Option<String>) {
        let next = Message::Show(activity);
        if self.last != next {
            let _ = self.sender.send(next.clone());
            self.last = next;
        }
    }

    pub(crate) fn off(&mut self) {
        let _ = self.sender.send(Message::Off);
        self.last = Message::Off;
    }
}

fn worker(receiver: &Receiver<Message>) {
    let mut want = Message::Off;
    let mut sent = Message::Off;
    let mut connection: Option<Connection> = None;
    let mut next_try = Instant::now();
    let mut next_send = Instant::now();
    loop {
        match receiver.recv_timeout(POLL) {
            Ok(message) => {
                want = message;
                while let Ok(newer) = receiver.try_recv() {
                    want = newer;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let Message::Show(activity) = &want else {
            if let Some(mut active) = connection.take() {
                if matches!(sent, Message::Show(Some(_))) {
                    let process_id = std::process::id();
                    let _ = active.command(|nonce| set_activity_command(process_id, nonce, None));
                }
                sent = Message::Off;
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
                sent = Message::Off;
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
        let result = active.pump().and_then(|joins| {
            for join in &joins {
                launch_vrchat(join);
            }
            let is_shown = matches!(&sent, Message::Show(shown) if shown == activity);
            if !is_shown && Instant::now() >= next_send {
                let process_id = std::process::id();
                active.command(|nonce| {
                    set_activity_command(process_id, nonce, activity.as_deref())
                })?;
                info!(
                    "set_activity {}",
                    activity.as_deref().map_or_else(
                        || "clear".to_string(),
                        |detail| redact(detail).chars().take(DIAGNOSTIC_CLIP).collect()
                    )
                );
                sent = Message::Show(activity.clone());
                next_send = Instant::now() + SEND_GAP;
            }
            Ok(())
        });
        if let Err(error) = result {
            info!("connection lost: {error}");
            connection = None;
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
            Some(Ok(joins)) => {
                if let Some(join) = joins.first() {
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
