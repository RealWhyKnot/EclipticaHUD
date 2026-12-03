use super::proto::{MAX_RECEIVE, Message, RUNS, Room, SNAPSHOT3};
use super::{Backoff, Hub, Link, PeerRun, RunThrottle, Snapshot, Throttle, Url, Want, random};
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU16, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, WINHTTP_OPTION_WEB_SOCKET_CLOSE_TIMEOUT,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WINHTTP_WEB_SOCKET_BINARY_FRAGMENT_BUFFER_TYPE, WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE,
    WINHTTP_WEB_SOCKET_BUFFER_TYPE, WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE,
    WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
    WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WinHttpWebSocketClose, WinHttpWebSocketCompleteUpgrade,
    WinHttpWebSocketQueryCloseStatus, WinHttpWebSocketReceive, WinHttpWebSocketSend,
    WinHttpWebSocketShutdown,
};

const TIMEOUT_MS: i32 = 10_000;
const CLOSE_WAIT: Duration = Duration::from_secs(2);
const CLOSE_TIMEOUT_SECONDS: u32 = 1;
const DOWNGRADE_RETRY: Duration = Duration::from_secs(300);
pub(crate) const NORMAL: u16 = 1000;
pub(crate) const GOING_AWAY: u16 = 1001;
const POLICY: u16 = 1008;
pub(super) const ROOM_FULL: u16 = 4000;
pub(super) const MEMBER_TAKEN: u16 = 4001;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the handle is non-null and owned by this value, which closes it once.
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

pub(crate) struct WebSocket(AtomicPtr<c_void>);

impl WebSocket {
    fn send(&self, bytes: &[u8]) -> bool {
        self.send_as(WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE, bytes)
    }

    pub(crate) fn send_text(&self, text: &str) -> bool {
        self.send_as(WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE, text.as_bytes())
    }

    fn handle(&self) -> Option<*mut c_void> {
        let handle = self.0.load(Ordering::Acquire);
        (!handle.is_null()).then_some(handle)
    }

    fn send_as(&self, kind: WINHTTP_WEB_SOCKET_BUFFER_TYPE, bytes: &[u8]) -> bool {
        // SAFETY: `handle` is non-null, and `bytes` is a valid buffer of `bytes.len()`.
        self.handle().is_some_and(|handle| unsafe {
            WinHttpWebSocketSend(
                handle,
                kind,
                bytes.as_ptr().cast::<c_void>(),
                crate::numeric::to_u32(bytes.len()),
            ) == 0
        })
    }

    pub(crate) fn receive(
        &self,
        buf: &mut [u8],
    ) -> Option<(usize, WINHTTP_WEB_SOCKET_BUFFER_TYPE)> {
        let handle = self.handle()?;
        let (mut read, mut kind): (u32, WINHTTP_WEB_SOCKET_BUFFER_TYPE) = (0, 0);
        // SAFETY: `handle` is non-null, and `buf` is valid for `buf.len()` bytes.
        let err = unsafe {
            WinHttpWebSocketReceive(
                handle,
                buf.as_mut_ptr().cast::<c_void>(),
                crate::numeric::to_u32(buf.len()),
                &raw mut read,
                &raw mut kind,
            )
        };
        (err == 0).then_some((crate::numeric::to_usize(read), kind))
    }

    pub(crate) fn shutdown(&self, code: u16) {
        if let Some(handle) = self.handle() {
            // SAFETY: `handle` is non-null, and a null reason with length 0 is allowed.
            unsafe { WinHttpWebSocketShutdown(handle, code, std::ptr::null(), 0) };
        }
    }

    pub(crate) fn abort(&self, code: u16) {
        if let Some(handle) = self.handle() {
            // SAFETY: `handle` is non-null, and a null reason with length 0 is allowed.
            unsafe { WinHttpWebSocketClose(handle, code, std::ptr::null(), 0) };
        }
    }

    fn close_status(&self) -> u16 {
        let Some(handle) = self.handle() else {
            return 0;
        };
        let (mut status, mut reason, mut len) = (0u16, [0u8; 123], 0u32);
        // SAFETY: `handle` is non-null, and `reason` is valid for `reason.len()` bytes.
        let is_ok = unsafe {
            WinHttpWebSocketQueryCloseStatus(
                handle,
                &raw mut status,
                reason.as_mut_ptr().cast::<c_void>(),
                crate::numeric::to_u32(reason.len()),
                &raw mut len,
            ) == 0
        };
        if is_ok { status } else { 0 }
    }
}

impl Drop for WebSocket {
    fn drop(&mut self) {
        let handle = self.0.swap(std::ptr::null_mut(), Ordering::AcqRel);
        if !handle.is_null() {
            // SAFETY: the swap leaves null behind, which means this non-null handle is closed once.
            unsafe { WinHttpCloseHandle(handle) };
        }
    }
}

pub(crate) struct Connection {
    web_socket: Arc<WebSocket>,
    _connect: Handle,
    _session: Handle,
}

fn open_session() -> Option<Handle> {
    let agent = wide(&format!("EclipticaHUD/{}", crate::update::VERSION));
    // SAFETY: `agent` is NUL-terminated UTF-16 and outlives the calls; handles are checked before use.
    unsafe {
        let mut raw = std::ptr::null_mut();
        for access in [
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
        ] {
            raw = WinHttpOpen(
                agent.as_ptr(),
                access,
                std::ptr::null(),
                std::ptr::null(),
                0,
            );
            if !raw.is_null() {
                break;
            }
        }
        let session = Handle(raw);
        (!session.0.is_null()
            && WinHttpSetTimeouts(session.0, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS) != 0)
            .then_some(session)
    }
}

fn status(request: &Handle) -> Option<u32> {
    let mut code = 0u32;
    let mut len = 4u32;
    // SAFETY: the request handle is live, and the buffer and its length describe `code`.
    let is_ok = unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            (&raw mut code).cast::<c_void>(),
            &raw mut len,
            std::ptr::null_mut(),
        )
    } != 0;
    is_ok.then_some(code)
}

fn send_http(
    session: &Handle,
    url: &Url,
    verb: &str,
    headers: Option<&[u16]>,
    body: &[u8],
    upgrade_ws: bool,
) -> Option<(Handle, Handle)> {
    let body_len = u32::try_from(body.len()).ok()?;
    let (header_ptr, header_len) =
        headers.map_or((std::ptr::null(), 0), |text| (text.as_ptr(), u32::MAX));
    let body_ptr = if body.is_empty() {
        std::ptr::null()
    } else {
        body.as_ptr().cast::<c_void>()
    };
    // SAFETY: every string/buffer outlives the call and each handle is checked before use.
    unsafe {
        let connect = Handle(WinHttpConnect(
            session.0,
            wide(&url.host).as_ptr(),
            url.port,
            0,
        ));
        let flags = if url.is_secure {
            WINHTTP_FLAG_SECURE
        } else {
            0
        };
        let request = Handle(WinHttpOpenRequest(
            connect.0,
            wide(verb).as_ptr(),
            wide(&url.path).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            flags,
        ));
        let upgraded = !upgrade_ws
            || WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET,
                std::ptr::null(),
                0,
            ) != 0;
        let ok = !connect.0.is_null()
            && !request.0.is_null()
            && upgraded
            && WinHttpSendRequest(
                request.0, header_ptr, header_len, body_ptr, body_len, body_len, 0,
            ) != 0
            && WinHttpReceiveResponse(request.0, std::ptr::null_mut()) != 0;
        ok.then_some((connect, request))
    }
}

pub(super) fn post(url: &Url, body: &[u8]) -> Option<u32> {
    let session = open_session()?;
    let headers = wide("Content-Type: application/octet-stream\r\n");
    let (_connect, request) = send_http(&session, url, "POST", Some(&headers), body, false)?;
    status(&request)
}

impl Connection {
    fn open(url: &Url) -> Option<Connection> {
        Connection::open_with(url, None)
    }

    pub(crate) fn open_protocol(url: &Url, protocol: &str) -> Option<Connection> {
        Connection::open_with(url, Some(protocol))
    }

    pub(crate) fn web_socket(&self) -> &Arc<WebSocket> {
        &self.web_socket
    }

    fn open_with(url: &Url, protocol: Option<&str>) -> Option<Connection> {
        let headers = protocol
            .map(|protocol_name| wide(&format!("Sec-WebSocket-Protocol: {protocol_name}\r\n")));
        let session = open_session()?;
        let (connect, request) = send_http(&session, url, "GET", headers.as_deref(), &[], true)?;
        if status(&request) != Some(101) {
            return None;
        }
        // SAFETY: `request.0` is an upgraded HTTP handle; `socket_handle` is checked for null.
        unsafe {
            let socket_handle = WinHttpWebSocketCompleteUpgrade(request.0, 0);
            drop(request);
            if socket_handle.is_null() {
                return None;
            }
            let close_secs = CLOSE_TIMEOUT_SECONDS;
            WinHttpSetOption(
                socket_handle,
                WINHTTP_OPTION_WEB_SOCKET_CLOSE_TIMEOUT,
                (&raw const close_secs).cast::<c_void>(),
                4,
            );
            Some(Connection {
                web_socket: Arc::new(WebSocket(AtomicPtr::new(socket_handle))),
                _connect: connect,
                _session: session,
            })
        }
    }
}

#[derive(Default)]
struct ReceiveState {
    has_ended: AtomicBool,
    is_done: AtomicBool,
    saw_snap3: AtomicBool,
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
    saw_snap3: bool,
    last_url: String,
}

impl ProtoState {
    fn is_downgraded(&mut self, url: &str) -> bool {
        if url != self.last_url {
            self.last_url = url.to_string();
            self.downgrade_at = None;
            self.saw_snap3 = false;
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

pub(super) fn run(hub: &'static Hub) {
    let mut backoff = Backoff::default();
    let mut refused = None;
    let mut proto = ProtoState::default();
    while let Some(want) = current(hub) {
        let downgrade_dmg2 = proto.is_downgraded(&want.url);
        if refused.as_ref() != Some(&want) {
            hub.set_link(Link::Connecting);
        }
        let started = Instant::now();
        let outcome = match Url::parse(&want.url).and_then(|url| Connection::open(&url)) {
            Some(connection) => session(hub, &connection, &want, downgrade_dmg2, &mut proto),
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
    downgrade_dmg2: bool,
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
    if !connection.web_socket.send(&join) {
        return Outcome::Failed;
    }
    let id = hub.set_link(Link::Connected);
    let receive_state = Arc::new(ReceiveState::default());
    receive_state.code.store(NORMAL, Ordering::Relaxed);
    let (web_socket, rx) = (
        Arc::clone(&connection.web_socket),
        Arc::clone(&receive_state),
    );
    let Ok(reader) = std::thread::Builder::new()
        .name("ehud-relay-rx".into())
        .spawn(move || receive(hub, &web_socket, &rx, id, room))
    else {
        return Outcome::Failed;
    };
    let (outcome, sent_dmg3) = session_loop(hub, connection, want, &receive_state, downgrade_dmg2);
    let code = receive_state.code.load(Ordering::Relaxed);
    connection.web_socket.shutdown(code);
    if !wait_until(
        hub,
        Instant::now() + CLOSE_WAIT,
        Duration::from_millis(50),
        |_| !receive_state.is_done.load(Ordering::Acquire),
    ) {
        connection.web_socket.abort(code);
    }
    let _ = reader.join();
    proto.saw_snap3 |= receive_state.saw_snap3.load(Ordering::Acquire);
    match (outcome, receive_state.peer.load(Ordering::Acquire)) {
        (Outcome::Lost, ROOM_FULL) => Outcome::Refused(Link::Full),
        (Outcome::Lost, MEMBER_TAKEN) => Outcome::Refused(Link::Taken),
        (Outcome::Lost, POLICY) if sent_dmg3 && !downgrade_dmg2 && !proto.saw_snap3 => {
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
    downgrade_dmg2: bool,
) -> (Outcome, bool) {
    let epoch = Instant::now();
    let mut throttle = Throttle::new(downgrade_dmg2);
    let mut sent_dmg3 = false;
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
        let outgoing = if runs.is_due(now, state.run.as_ref().map(|r| &r.summary)) {
            let payload = state.run.as_ref().map_or_default(super::OwnRun::encode);
            Some(Message::Run(payload))
        } else if let Some(message) = throttle.due(now, damage) {
            if pending_end.is_some() {
                state.pending_end = None;
            }
            Some(message)
        } else {
            None
        };
        if let Some(message) = outgoing {
            drop(state);
            if matches!(message, Message::Damage3(_)) {
                sent_dmg3 = true;
            }
            if !connection.web_socket.send(&message.encode()) {
                break Outcome::Lost;
            }
            continue;
        }
        if pending_end.is_some() && throttle.is_already_sent(damage) {
            state.pending_end = None;
            continue;
        }
        let run = state.run.as_ref().map(|r| &r.summary);
        let pause = throttle.wait_ms(now, damage).min(runs.wait_ms(now, run));
        drop(
            hub.condition
                .wait_timeout(state, Duration::from_millis(pause)),
        );
    };
    (outcome, sent_dmg3)
}

fn decode_frame(hub: &Hub, rx: &ReceiveState, id: u64, room: Room, message: &[u8]) -> bool {
    let at = Instant::now();
    match Message::decode(message) {
        Some(Message::Snapshot(entries)) => {
            if message.first() == Some(&SNAPSHOT3) {
                rx.saw_snap3.store(true, Ordering::Release);
            }
            hub.push_snapshot(id, Snapshot { at, room, entries });
            true
        }
        Some(Message::Runs { held, payload }) => {
            let run = PeerRun {
                at,
                room,
                held,
                payload,
            };
            hub.push_run(id, run);
            true
        }
        _ => message.first() == Some(&RUNS),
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
