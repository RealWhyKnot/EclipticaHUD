use super::proto::{MAX_RECV, Msg, RUNS, Room};
use super::{Backoff, Hub, Link, PeerRun, RunThrottle, Snap, Throttle, Url, Want, rand};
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
const CLOSE_TIMEOUT_S: u32 = 1;
pub(crate) const NORMAL: u16 = 1000;
pub(crate) const GOING_AWAY: u16 = 1001;
const POLICY: u16 = 1008;
pub(super) const ROOM_FULL: u16 = 4000;
pub(super) const MEMBER_TAKEN: u16 = 4001;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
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

pub(crate) struct Ws(AtomicPtr<c_void>);

impl Ws {
    fn send(&self, b: &[u8]) -> bool {
        self.send_as(WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE, b)
    }

    pub(crate) fn send_text(&self, text: &str) -> bool {
        self.send_as(WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE, text.as_bytes())
    }

    fn send_as(&self, kind: WINHTTP_WEB_SOCKET_BUFFER_TYPE, b: &[u8]) -> bool {
        let h = self.0.load(Ordering::Acquire);
        !h.is_null()
            // SAFETY: the handle was checked for null, and the pointer and length describe `b`.
            && unsafe {
                WinHttpWebSocketSend(
                    h,
                    kind,
                    b.as_ptr().cast::<c_void>(),
                    crate::num::to_u32(b.len()),
                )
            } == 0
    }

    pub(crate) fn receive(
        &self,
        buf: &mut [u8],
    ) -> Option<(usize, WINHTTP_WEB_SOCKET_BUFFER_TYPE)> {
        let h = self.0.load(Ordering::Acquire);
        if h.is_null() {
            return None;
        }
        let mut read = 0u32;
        let mut kind: WINHTTP_WEB_SOCKET_BUFFER_TYPE = 0;
        // SAFETY: the handle was checked for null, and the pointer and length describe `buf`.
        let err = unsafe {
            WinHttpWebSocketReceive(
                h,
                buf.as_mut_ptr().cast::<c_void>(),
                crate::num::to_u32(buf.len()),
                &raw mut read,
                &raw mut kind,
            )
        };
        (err == 0).then_some((crate::num::to_usize(read), kind))
    }

    pub(crate) fn shutdown(&self, code: u16) {
        let h = self.0.load(Ordering::Acquire);
        if !h.is_null() {
            // SAFETY: the handle was checked for null, and a null reason with length 0 is allowed.
            unsafe { WinHttpWebSocketShutdown(h, code, std::ptr::null(), 0) };
        }
    }

    pub(crate) fn abort(&self, code: u16) {
        let h = self.0.load(Ordering::Acquire);
        if !h.is_null() {
            // SAFETY: the handle was checked for null, and a null reason with length 0 is allowed.
            unsafe { WinHttpWebSocketClose(h, code, std::ptr::null(), 0) };
        }
    }

    fn close_status(&self) -> u16 {
        let h = self.0.load(Ordering::Acquire);
        let mut status = 0u16;
        let mut reason = [0u8; 123];
        let mut len = 0u32;
        let ok = !h.is_null()
            // SAFETY: the handle was checked for null, and the pointer and length describe `reason`.
            && unsafe {
                WinHttpWebSocketQueryCloseStatus(
                    h,
                    &raw mut status,
                    reason.as_mut_ptr().cast::<c_void>(),
                    crate::num::to_u32(reason.len()),
                    &raw mut len,
                )
            } == 0;
        if ok { status } else { 0 }
    }
}

impl Drop for Ws {
    fn drop(&mut self) {
        let h = self.0.swap(std::ptr::null_mut(), Ordering::AcqRel);
        if !h.is_null() {
            // SAFETY: the swap leaves null behind, which means this non-null handle is closed once.
            unsafe { WinHttpCloseHandle(h) };
        }
    }
}

pub(crate) struct Conn {
    ws: Arc<Ws>,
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

fn status(req: &Handle) -> Option<u32> {
    let mut code = 0u32;
    let mut len = 4u32;
    // SAFETY: the request handle is live, and the buffer and its length describe `code`.
    let ok = unsafe {
        WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            (&raw mut code).cast::<c_void>(),
            &raw mut len,
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(code)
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
        let flags = if url.secure { WINHTTP_FLAG_SECURE } else { 0 };
        let req = Handle(WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            path.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            flags,
        ));
        let headers = wide("Content-Type: application/octet-stream\r\n");
        if req.0.is_null()
            || WinHttpSendRequest(
                req.0,
                headers.as_ptr(),
                u32::MAX,
                body.as_ptr().cast::<c_void>(),
                len,
                len,
                0,
            ) == 0
            || WinHttpReceiveResponse(req.0, std::ptr::null_mut()) == 0
        {
            return None;
        }
        status(&req)
    }
}

impl Conn {
    fn open(url: &Url) -> Option<Conn> {
        Conn::open_with(url, None)
    }

    pub(crate) fn open_protocol(url: &Url, protocol: &str) -> Option<Conn> {
        Conn::open_with(url, Some(protocol))
    }

    pub(crate) fn ws(&self) -> &Arc<Ws> {
        &self.ws
    }

    fn open_with(url: &Url, protocol: Option<&str>) -> Option<Conn> {
        let headers = protocol.map(|p| wide(&format!("Sec-WebSocket-Protocol: {p}\r\n")));
        let (header_ptr, header_len) = headers
            .as_ref()
            .map_or((std::ptr::null(), 0), |h| (h.as_ptr(), u32::MAX));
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
            let flags = if url.secure { WINHTTP_FLAG_SECURE } else { 0 };
            let req = Handle(WinHttpOpenRequest(
                connect.0,
                verb.as_ptr(),
                path.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                flags,
            ));
            if req.0.is_null()
                || WinHttpSetOption(
                    req.0,
                    WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET,
                    std::ptr::null(),
                    0,
                ) == 0
                || WinHttpSendRequest(req.0, header_ptr, header_len, std::ptr::null(), 0, 0, 0) == 0
                || WinHttpReceiveResponse(req.0, std::ptr::null_mut()) == 0
            {
                return None;
            }
            if status(&req) != Some(101) {
                return None;
            }
            let ws = WinHttpWebSocketCompleteUpgrade(req.0, 0);
            drop(req);
            if ws.is_null() {
                return None;
            }
            let close_secs = CLOSE_TIMEOUT_S;
            WinHttpSetOption(
                ws,
                WINHTTP_OPTION_WEB_SOCKET_CLOSE_TIMEOUT,
                (&raw const close_secs).cast::<c_void>(),
                4,
            );
            Some(Conn {
                ws: Arc::new(Ws(AtomicPtr::new(ws))),
                _connect: connect,
                _session: session,
            })
        }
    }
}

struct Rx {
    end: AtomicBool,
    done: AtomicBool,
    code: AtomicU16,
    peer: AtomicU16,
}

impl Rx {
    fn raise(hub: &Hub, flag: &AtomicBool) {
        let _guard = hub.lock();
        flag.store(true, Ordering::Release);
        hub.cv.notify_all();
    }
}

enum Outcome {
    Failed,
    Lost,
    Refused(Link),
    Changed,
}

fn current(hub: &Hub) -> Option<Want> {
    let mut s = hub.lock();
    if s.want.is_none() {
        if s.link == Link::Connected {
            s.end_session();
        }
        s.running = false;
        s.link = Link::Off;
        hub.cv.notify_all();
    }
    s.want.clone()
}

pub(super) fn run(hub: &'static Hub) {
    let mut backoff = Backoff::default();
    let mut refused = None;
    while let Some(want) = current(hub) {
        if refused.as_ref() != Some(&want) {
            hub.set_link(Link::Connecting);
        }
        let started = Instant::now();
        let outcome = match Url::parse(&want.url).and_then(|u| Conn::open(&u)) {
            Some(conn) => session(hub, &conn, &want),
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
                (backoff.max_ms(rand()), link)
            }
            Outcome::Lost => {
                backoff.after_session(started.elapsed());
                (backoff.next_ms(rand()), Link::Retrying)
            }
            Outcome::Failed => (backoff.next_ms(rand()), Link::Retrying),
        };
        hub.set_link(link);
        let deadline = Instant::now() + Duration::from_millis(delay);
        let mut s = hub.lock();
        while s.want.as_ref() == Some(&want) {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            s = hub
                .cv
                .wait_timeout(s, left)
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
        if s.want.as_ref() != Some(&want) {
            backoff.reset();
        }
    }
}

fn session(hub: &'static Hub, conn: &Conn, want: &Want) -> Outcome {
    let room = want.room();
    let join = Msg::Join {
        room,
        member: want.member(),
        claim: want.claim(),
    };
    if hub.lock().want.as_ref() != Some(want) {
        return Outcome::Changed;
    }
    if !conn.ws.send(&join.encode()) {
        return Outcome::Failed;
    }
    let id = hub.set_link(Link::Connected);
    let rx = Arc::new(Rx {
        end: AtomicBool::new(false),
        done: AtomicBool::new(false),
        code: AtomicU16::new(NORMAL),
        peer: AtomicU16::new(0),
    });
    let spawned = {
        let (ws, rx) = (std::sync::Arc::clone(&conn.ws), std::sync::Arc::clone(&rx));
        std::thread::Builder::new()
            .name("ehud-relay-rx".into())
            .spawn(move || receive(hub, &ws, &rx, id, room))
    };
    let Ok(reader) = spawned else {
        return Outcome::Failed;
    };
    let epoch = Instant::now();
    let mut throttle = Throttle::default();
    let mut runs = RunThrottle::default();
    let outcome = loop {
        let s = hub.lock();
        if s.want.as_ref() != Some(want) {
            if s.want.is_none() {
                rx.code.store(GOING_AWAY, Ordering::Relaxed);
            }
            break Outcome::Changed;
        }
        if rx.end.load(Ordering::Acquire) {
            break Outcome::Lost;
        }
        let now = crate::num::to_u64(epoch.elapsed().as_millis());
        let dmg = s.dmg;
        let run = s.run.as_ref().map(|r| &r.summary);
        if runs.due(now, run) {
            let payload = s.run.as_ref().map_or_default(super::OwnRun::encode);
            drop(s);
            if !conn.ws.send(&Msg::Run(payload).encode()) {
                break Outcome::Lost;
            }
            continue;
        }
        if let Some(msg) = throttle.due(now, dmg) {
            drop(s);
            if !conn.ws.send(&msg.encode()) {
                break Outcome::Lost;
            }
            continue;
        }
        let pause = throttle.wait_ms(now, dmg).min(runs.wait_ms(now, run));
        drop(hub.cv.wait_timeout(s, Duration::from_millis(pause)));
    };
    let code = rx.code.load(Ordering::Relaxed);
    conn.ws.shutdown(code);
    if !wait_done(hub, &rx) {
        conn.ws.abort(code);
    }
    let _ = reader.join();
    match (outcome, rx.peer.load(Ordering::Acquire)) {
        (Outcome::Lost, ROOM_FULL) => Outcome::Refused(Link::Full),
        (Outcome::Lost, MEMBER_TAKEN) => Outcome::Refused(Link::Taken),
        (other, _) => other,
    }
}

fn wait_done(hub: &Hub, rx: &Rx) -> bool {
    let deadline = Instant::now() + CLOSE_WAIT;
    let mut s = hub.lock();
    while !rx.done.load(Ordering::Acquire) {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        s = hub
            .cv
            .wait_timeout(s, left.min(Duration::from_millis(50)))
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0;
    }
    drop(s);
    true
}

fn receive(hub: &Hub, ws: &Ws, rx: &Rx, id: u64, room: Room) {
    let mut buf = vec![0u8; MAX_RECV + 1];
    let mut msg: Vec<u8> = Vec::with_capacity(MAX_RECV);
    let mut bad = false;
    while let Some((n, kind)) = ws.receive(&mut buf) {
        if kind == WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE {
            rx.peer.store(ws.close_status(), Ordering::Release);
            break;
        }
        if bad {
            continue;
        }
        let ok = match kind {
            WINHTTP_WEB_SOCKET_BINARY_FRAGMENT_BUFFER_TYPE
            | WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE => {
                msg.extend_from_slice(&buf[..n]);
                if msg.len() > MAX_RECV {
                    false
                } else if kind == WINHTTP_WEB_SOCKET_BINARY_FRAGMENT_BUFFER_TYPE {
                    true
                } else {
                    let ok = match Msg::decode(&msg) {
                        Some(Msg::Snap(entries)) => {
                            hub.push_snap(
                                id,
                                Snap {
                                    at: Instant::now(),
                                    room,
                                    entries,
                                },
                            );
                            true
                        }
                        Some(Msg::Runs { held, payload }) => {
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
                        _ => msg.first() == Some(&RUNS),
                    };
                    msg.clear();
                    ok
                }
            }
            _ => false,
        };
        if !ok {
            bad = true;
            msg = Vec::new();
            rx.code.store(POLICY, Ordering::Relaxed);
            Rx::raise(hub, &rx.end);
        }
    }
    Rx::raise(hub, &rx.end);
    Rx::raise(hub, &rx.done);
}
