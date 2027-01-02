use super::proto::{MAX_RECEIVE, Message, RELEASE, RUNS, Room, SNAPSHOT3};
use super::transport::{Connection, GOING_AWAY, NORMAL, WebSocket};
use super::{Backoff, Hub, Link, PeerRun, RunThrottle, Snapshot, Throttle, Url, Want, random};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Networking::WinHttp::{
    WINHTTP_WEB_SOCKET_BINARY_FRAGMENT_BUFFER_TYPE, WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE,
    WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE,
};

const CLOSE_WAIT: Duration = Duration::from_secs(2);
const DOWNGRADE_RETRY: Duration = Duration::from_secs(300);
const POLICY: u16 = 1008;
pub(super) const ROOM_FULL: u16 = 4000;
pub(super) const MEMBER_TAKEN: u16 = 4001;

#[derive(Default)]
struct ReceiveState {
    has_ended: AtomicBool,
    is_done: AtomicBool,
    saw_snapshot_v3: AtomicBool,
    code: AtomicU16,
    peer: AtomicU16,
}

impl ReceiveState {
    fn raise(hub: &Hub, flag: &AtomicBool) {
        let _guard = hub.lock();
        flag.store(true, Ordering::Release);
        hub.condition.notify_all();
    }
}

#[derive(Default)]
struct ProtoState {
    downgrade_at: Option<Instant>,
    saw_snapshot_v3: bool,
    last_url: String,
}

impl ProtoState {
    fn is_downgraded(&mut self, url: &str) -> bool {
        if url != self.last_url {
            self.last_url = url.to_string();
            self.downgrade_at = None;
            self.saw_snapshot_v3 = false;
        }
        self.downgrade_at = self
            .downgrade_at
            .filter(|at| at.elapsed() < DOWNGRADE_RETRY);
        self.downgrade_at.is_some()
    }
}

enum Outcome {
    Failed,
    Lost,
    Downgraded,
    Refused(Link),
    Changed,
}

fn current(hub: &Hub) -> Option<Want> {
    let mut state = hub.lock();
    if state.want.is_none() {
        if state.link == Link::Connected {
            state.end_session();
        }
        state.is_running = false;
        state.link = Link::Off;
        hub.condition.notify_all();
    }
    state.want.clone()
}

fn wait_until(
    hub: &Hub,
    deadline: Instant,
    max_step: Duration,
    mut keep_waiting: impl FnMut(&super::Shared) -> bool,
) -> bool {
    let mut state = hub.lock();
    while keep_waiting(&state) {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        state = hub
            .condition
            .wait_timeout(state, left.min(max_step))
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0;
    }
    drop(state);
    true
}

pub(super) fn socket_url(relay: &str) -> Option<Url> {
    let mut url = Url::parse(relay)?;
    if !url.path.contains('?') {
        url.path.push_str("?releases");
    }
    Some(url)
}

pub(super) fn run(hub: &'static Hub) {
    let mut backoff = Backoff::default();
    let mut refused = None;
    let mut proto = ProtoState::default();
    while let Some(want) = current(hub) {
        let use_damage_v2 = proto.is_downgraded(&want.url);
        if refused.as_ref() != Some(&want) {
            hub.set_link(Link::Connecting);
        }
        let started = Instant::now();
        let outcome = match socket_url(&want.url).and_then(|url| Connection::open_with(&url, None))
        {
            Some(connection) => {
                if let Some(tag) = &connection.release {
                    crate::update::announce(tag);
                }
                session(hub, &connection, &want, use_damage_v2, &mut proto)
            }
            None => Outcome::Failed,
        };
        refused = None;
        let (delay, link) = match outcome {
            Outcome::Changed => {
                backoff.reset();
                continue;
            }
            Outcome::Downgraded => {
                proto.downgrade_at = Some(Instant::now());
                backoff.reset();
                continue;
            }
            Outcome::Refused(link) => {
                refused = Some(want.clone());
                (backoff.max_ms(random()), link)
            }
            Outcome::Lost | Outcome::Failed => {
                if matches!(outcome, Outcome::Lost) {
                    backoff.after_session(started.elapsed());
                }
                (backoff.next_ms(random()), Link::Retrying)
            }
        };
        hub.set_link(link);
        let delay = Duration::from_millis(delay);
        if wait_until(hub, Instant::now() + delay, delay, |state| {
            state.want.as_ref() == Some(&want)
        }) {
            backoff.reset();
        }
    }
}

fn session(
    hub: &'static Hub,
    connection: &Connection,
    want: &Want,
    use_damage_v2: bool,
    proto: &mut ProtoState,
) -> Outcome {
    let (room, member, claim) = (want.room(), want.member(), want.claim());
    let join = Message::Join {
        room,
        member,
        claim,
    }
    .encode();
    if hub.lock().want.as_ref() != Some(want) {
        return Outcome::Changed;
    }
    if !connection.web_socket().send(&join) {
        return Outcome::Failed;
    }
    let id = hub.set_link(Link::Connected);
    let receive_state = Arc::new(ReceiveState::default());
    receive_state.code.store(NORMAL, Ordering::Relaxed);
    let web_socket = Arc::clone(connection.web_socket());
    let reader_state = Arc::clone(&receive_state);
    let Ok(reader) = std::thread::Builder::new()
        .name("ehud-relay-rx".into())
        .spawn(move || receive(hub, &web_socket, &reader_state, id, room))
    else {
        return Outcome::Failed;
    };
    let (outcome, sent_damage_v3) =
        session_loop(hub, connection, want, &receive_state, use_damage_v2);
    let code = receive_state.code.load(Ordering::Relaxed);
    connection.web_socket().shutdown(code);
    if !wait_until(
        hub,
        Instant::now() + CLOSE_WAIT,
        Duration::from_millis(50),
        |_| !receive_state.is_done.load(Ordering::Acquire),
    ) {
        connection.web_socket().abort(code);
    }
    let _ = reader.join();
    proto.saw_snapshot_v3 |= receive_state.saw_snapshot_v3.load(Ordering::Acquire);
    match (outcome, receive_state.peer.load(Ordering::Acquire)) {
        (Outcome::Lost, ROOM_FULL) => Outcome::Refused(Link::Full),
        (Outcome::Lost, MEMBER_TAKEN) => Outcome::Refused(Link::Taken),
        (Outcome::Lost, POLICY) if sent_damage_v3 && !use_damage_v2 && !proto.saw_snapshot_v3 => {
            Outcome::Downgraded
        }
        (other, _) => other,
    }
}

fn session_loop(
    hub: &'static Hub,
    connection: &Connection,
    want: &Want,
    receive_state: &ReceiveState,
    use_damage_v2: bool,
) -> (Outcome, bool) {
    let epoch = Instant::now();
    let mut throttle = Throttle::new(use_damage_v2);
    let mut sent_damage_v3 = false;
    let mut runs = RunThrottle::default();
    let outcome = loop {
        let mut state = hub.lock();
        if state.want.as_ref() != Some(want) {
            if state.want.is_none() {
                receive_state.code.store(GOING_AWAY, Ordering::Relaxed);
            }
            break Outcome::Changed;
        }
        if receive_state.has_ended.load(Ordering::Acquire) {
            break Outcome::Lost;
        }
        let now = crate::numeric::to_u64(epoch.elapsed().as_millis());
        let pending_end = state.pending_end;
        let damage = pending_end.or(state.damage);
        let mut sent_pending_end = false;
        let outgoing = if runs.is_due(now, state.run.as_ref().map(|run| &run.summary)) {
            let payload = state.run.as_ref().map_or_default(super::OwnRun::encode);
            Some(Message::Run(payload))
        } else if let Some(message) = throttle.due(now, damage) {
            sent_pending_end = pending_end.is_some();
            Some(message)
        } else {
            None
        };
        if let Some(message) = outgoing {
            drop(state);
            if matches!(message, Message::Damage3(_)) {
                sent_damage_v3 = true;
            }
            if !connection.web_socket().send(&message.encode()) {
                break Outcome::Lost;
            }
            if sent_pending_end {
                let mut state = hub.lock();
                if state.pending_end == pending_end {
                    state.pending_end = None;
                }
            }
            continue;
        }
        if pending_end.is_some() && throttle.is_already_sent(damage) {
            state.pending_end = None;
            continue;
        }
        let run = state.run.as_ref().map(|run| &run.summary);
        let pause = throttle.wait_ms(now, damage).min(runs.wait_ms(now, run));
        drop(
            hub.condition
                .wait_timeout(state, Duration::from_millis(pause)),
        );
    };
    (outcome, sent_damage_v3)
}

fn decode_frame(
    hub: &Hub,
    receive_state: &ReceiveState,
    id: u64,
    room: Room,
    message: &[u8],
) -> bool {
    let at = Instant::now();
    match Message::decode(message) {
        Some(Message::Snapshot(entries)) => {
            if message.first() == Some(&SNAPSHOT3) {
                receive_state.saw_snapshot_v3.store(true, Ordering::Release);
            }
            hub.push_snapshot(id, Snapshot { at, room, entries });
            true
        }
        Some(Message::Runs { held, payload }) => {
            hub.push_run(
                id,
                PeerRun {
                    at,
                    room,
                    held,
                    payload,
                },
            );
            true
        }
        Some(Message::Release(tag)) => {
            crate::update::announce(&tag);
            true
        }
        _ => matches!(message.first(), Some(&(RUNS | RELEASE))),
    }
}

fn receive(hub: &Hub, web_socket: &WebSocket, receive_state: &ReceiveState, id: u64, room: Room) {
    let mut buf = vec![0u8; MAX_RECEIVE + 1];
    let mut message: Vec<u8> = Vec::with_capacity(MAX_RECEIVE);
    let mut is_bad = false;
    while let Some((read, kind)) = web_socket.receive(&mut buf) {
        if kind == WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE {
            receive_state
                .peer
                .store(web_socket.close_status(), Ordering::Release);
            break;
        }
        if is_bad {
            continue;
        }
        let is_valid_frame = match kind {
            WINHTTP_WEB_SOCKET_BINARY_FRAGMENT_BUFFER_TYPE
            | WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE => {
                message.extend_from_slice(&buf[..read]);
                message.len() <= MAX_RECEIVE
                    && (kind == WINHTTP_WEB_SOCKET_BINARY_FRAGMENT_BUFFER_TYPE || {
                        let ok = decode_frame(hub, receive_state, id, room, &message);
                        message.clear();
                        ok
                    })
            }
            _ => false,
        };
        if !is_valid_frame {
            is_bad = true;
            message = Vec::new();
            receive_state.code.store(POLICY, Ordering::Relaxed);
            ReceiveState::raise(hub, &receive_state.has_ended);
        }
    }
    ReceiveState::raise(hub, &receive_state.has_ended);
    ReceiveState::raise(hub, &receive_state.is_done);
}
