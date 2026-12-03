use super::proto::{MAX_RECEIVE, Message, RUNS, Room};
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

    fn send_as(&self, kind: WINHTTP_WEB_SOCKET_BUFFER_TYPE, bytes: &[u8]) -> bool {
        let handle = self.0.load(Ordering::Acquire);
        !handle.is_null()
            // SAFETY: the handle was checked for null, and the pointer and length describe `b`.
            && unsafe {
                WinHttpWebSocketSend(
                    handle,
                    kind,
                    bytes.as_ptr().cast::<c_void>(),
                    crate::numeric::to_u32(bytes.len()),
                )
            } == 0
    }

    pub(crate) fn receive(
        &self,
        buf: &mut [u8],
    ) -> Option<(usize, WINHTTP_WEB_SOCKET_BUFFER_TYPE)> {
        let handle = self.0.load(Ordering::Acquire);
        if handle.is_null() {
            return None;
        }
        let mut read = 0u32;
        let mut kind: WINHTTP_WEB_SOCKET_BUFFER_TYPE = 0;
        // SAFETY: the handle was checked for null, and the pointer and length describe `buf`.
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
        let handle = self.0.load(Ordering::Acquire);
        if !handle.is_null() {
            // SAFETY: the handle was checked for null, and a null reason with length 0 is allowed.
            unsafe { WinHttpWebSocketShutdown(handle, code, std::ptr::null(), 0) };
        }
    }

    pub(crate) fn abort(&self, code: u16) {
        let handle = self.0.load(Ordering::Acquire);
        if !handle.is_null() {
            // SAFETY: the handle was checked for null, and a null reason with length 0 is allowed.
            unsafe { WinHttpWebSocketClose(handle, code, std::ptr::null(), 0) };
        }
    }

    fn close_status(&self) -> u16 {
        let handle = self.0.load(Ordering::Acquire);
        let mut status = 0u16;
        let mut reason = [0u8; 123];
        let mut len = 0u32;
        let is_ok = !handle.is_null()
            // SAFETY: the handle was checked for null, and the pointer and length describe `reason`.
            && unsafe {
                WinHttpWebSocketQueryCloseStatus(
                    handle,
                    &raw mut status,
                    reason.as_mut_ptr().cast::<c_void>(),
                    crate::numeric::to_u32(reason.len()),
                    &raw mut len,
                )
            } == 0;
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
    // SAFETY: every string passed is a NUL-terminated UTF-16 buffer that outlives its call, and the handle is checked.
    unsafe {
        let mut raw = WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        );
        if raw.is_null() {
            raw = WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                std::ptr::null(),
                std::ptr::null(),
                0,
            );
        }
        let session = Handle(raw);
        if session.0.is_null()
            || WinHttpSetTimeouts(session.0, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS) == 0
        {
            return None;
        }
        Some(session)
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

pub(super) fn post(url: &Url, body: &[u8]) -> Option<u32> {
    let session = open_session()?;
    let len = u32::try_from(body.len()).ok()?;
    // SAFETY: each handle is checked before use and closed by its Handle, and every buffer outlives its call.
    unsafe {
        let host = wide(&url.host);
        let connect = Handle(WinHttpConnect(session.0, host.as_ptr(), url.port, 0));
        if connect.0.is_null() {
            return None;
        }
        let verb = wide("POST");
        let path = wide(&url.path);
        let flags = if url.is_secure {
            WINHTTP_FLAG_SECURE
        } else {
            0
        };
        let request = Handle(WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            path.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            flags,
        ));
        let headers = wide("Content-Type: application/octet-stream\r\n");
        if request.0.is_null()
            || WinHttpSendRequest(
                request.0,
                headers.as_ptr(),
                u32::MAX,
                body.as_ptr().cast::<c_void>(),
                len,
                len,
                0,
            ) == 0
            || WinHttpReceiveResponse(request.0, std::ptr::null_mut()) == 0
        {
            return None;
        }
        status(&request)
    }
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
        let (header_ptr, header_len) = headers
            .as_ref()
            .map_or((std::ptr::null(), 0), |header_text| {
                (header_text.as_ptr(), u32::MAX)
            });
        let session = open_session()?;
        // SAFETY: each handle is checked before use and closed by its Handle, and every buffer outlives its call.
        unsafe {
            let host = wide(&url.host);
            let connect = Handle(WinHttpConnect(session.0, host.as_ptr(), url.port, 0));
            if connect.0.is_null() {
                return None;
            }
            let verb = wide("GET");
            let path = wide(&url.path);
            let flags = if url.is_secure {
                WINHTTP_FLAG_SECURE
            } else {
                0
            };
            let request = Handle(WinHttpOpenRequest(
                connect.0,
                verb.as_ptr(),
                path.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                flags,
            ));
            if request.0.is_null()
                || WinHttpSetOption(
                    request.0,
                    WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET,
                    std::ptr::null(),
                    0,
                ) == 0
                || WinHttpSendRequest(request.0, header_ptr, header_len, std::ptr::null(), 0, 0, 0)
                    == 0
                || WinHttpReceiveResponse(request.0, std::ptr::null_mut()) == 0
            {
                return None;
            }
            if status(&request) != Some(101) {
                return None;
            }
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

struct ReceiveState {
    has_ended: AtomicBool,
    is_done: AtomicBool,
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

enum Outcome {
    Failed,
    Lost,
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

pub(super) fn run(hub: &'static Hub) {
    let mut backoff = Backoff::default();
    let mut refused = None;
    while let Some(want) = current(hub) {
        if refused.as_ref() != Some(&want) {
            hub.set_link(Link::Connecting);
        }
        let started = Instant::now();
        let outcome = match Url::parse(&want.url).and_then(|url| Connection::open(&url)) {
            Some(connection) => session(hub, &connection, &want),
            None => Outcome::Failed,
        };
        refused = None;
        let (delay, link) = match outcome {
            Outcome::Changed => {
                backoff.reset();
                continue;
            }
            Outcome::Refused(link) => {
                refused = Some(want.clone());
                (backoff.max_ms(random()), link)
            }
            Outcome::Lost => {
                backoff.after_session(started.elapsed());
                (backoff.next_ms(random()), Link::Retrying)
            }
            Outcome::Failed => (backoff.next_ms(random()), Link::Retrying),
        };
        hub.set_link(link);
        let deadline = Instant::now() + Duration::from_millis(delay);
        let mut state = hub.lock();
        while state.want.as_ref() == Some(&want) {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            state = hub
                .condition
                .wait_timeout(state, left)
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
        if state.want.as_ref() != Some(&want) {
            backoff.reset();
        }
    }
}

fn session(hub: &'static Hub, connection: &Connection, want: &Want) -> Outcome {
    let room = want.room();
    let join = Message::Join {
        room,
        member: want.member(),
        claim: want.claim(),
    };
    if hub.lock().want.as_ref() != Some(want) {
        return Outcome::Changed;
    }
    if !connection.web_socket.send(&join.encode()) {
        return Outcome::Failed;
    }
    let id = hub.set_link(Link::Connected);
    let receive_state = Arc::new(ReceiveState {
        has_ended: AtomicBool::new(false),
        is_done: AtomicBool::new(false),
        code: AtomicU16::new(NORMAL),
        peer: AtomicU16::new(0),
    });
    let spawned = {
        let (web_socket, receive_state) = (
            std::sync::Arc::clone(&connection.web_socket),
            std::sync::Arc::clone(&receive_state),
        );
        std::thread::Builder::new()
            .name("ehud-relay-rx".into())
            .spawn(move || receive(hub, &web_socket, &receive_state, id, room))
    };
    let Ok(reader) = spawned else {
        return Outcome::Failed;
    };
    let epoch = Instant::now();
    let mut throttle = Throttle::default();
    let mut runs = RunThrottle::default();
    let outcome = loop {
        let state = hub.lock();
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
        let damage = state.damage;
        let run = state.run.as_ref().map(|shared_run| &shared_run.summary);
        if runs.is_due(now, run) {
            let payload = state.run.as_ref().map_or_default(super::OwnRun::encode);
            drop(state);
            if !connection.web_socket.send(&Message::Run(payload).encode()) {
                break Outcome::Lost;
            }
            continue;
        }
        if let Some(message) = throttle.due(now, damage) {
            drop(state);
            if !connection.web_socket.send(&message.encode()) {
                break Outcome::Lost;
            }
            continue;
        }
        let pause = throttle.wait_ms(now, damage).min(runs.wait_ms(now, run));
        drop(
            hub.condition
                .wait_timeout(state, Duration::from_millis(pause)),
        );
    };
    let code = receive_state.code.load(Ordering::Relaxed);
    connection.web_socket.shutdown(code);
    if !wait_done(hub, &receive_state) {
        connection.web_socket.abort(code);
    }
    let _ = reader.join();
    match (outcome, receive_state.peer.load(Ordering::Acquire)) {
        (Outcome::Lost, ROOM_FULL) => Outcome::Refused(Link::Full),
        (Outcome::Lost, MEMBER_TAKEN) => Outcome::Refused(Link::Taken),
        (other, _) => other,
    }
}

fn wait_done(hub: &Hub, receive_state: &ReceiveState) -> bool {
    let deadline = Instant::now() + CLOSE_WAIT;
    let mut state = hub.lock();
    while !receive_state.is_done.load(Ordering::Acquire) {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        state = hub
            .condition
            .wait_timeout(state, left.min(Duration::from_millis(50)))
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0;
    }
    drop(state);
    true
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
                if message.len() > MAX_RECEIVE {
                    false
                } else if kind == WINHTTP_WEB_SOCKET_BINARY_FRAGMENT_BUFFER_TYPE {
                    true
                } else {
                    let is_valid_message = match Message::decode(&message) {
                        Some(Message::Snapshot(entries)) => {
                            hub.push_snapshot(
                                id,
                                Snapshot {
                                    at: Instant::now(),
                                    room,
                                    entries,
                                },
                            );
                            true
                        }
                        Some(Message::Runs { held, payload }) => {
                            hub.push_run(
                                id,
                                PeerRun {
                                    at: Instant::now(),
                                    room,
                                    held,
                                    payload,
                                },
                            );
                            true
                        }
                        _ => message.first() == Some(&RUNS),
                    };
                    message.clear();
                    is_valid_message
                }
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
