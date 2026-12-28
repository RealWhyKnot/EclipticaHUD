use super::Url;
use super::proto::MAX_TAG_LEN;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicPtr, Ordering};
use windows_sys::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, WINHTTP_OPTION_WEB_SOCKET_CLOSE_TIMEOUT,
    WINHTTP_QUERY_CUSTOM, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE, WINHTTP_WEB_SOCKET_BUFFER_TYPE,
    WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
    WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WinHttpWebSocketClose, WinHttpWebSocketCompleteUpgrade,
    WinHttpWebSocketQueryCloseStatus, WinHttpWebSocketReceive, WinHttpWebSocketSend,
    WinHttpWebSocketShutdown,
};

const TIMEOUT_MS: i32 = 10_000;
const CLOSE_TIMEOUT_SECONDS: u32 = 1;
pub(crate) const NORMAL: u16 = 1000;
pub(crate) const GOING_AWAY: u16 = 1001;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub(crate) struct Handle(pub(crate) *mut c_void);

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
    pub(super) fn send(&self, bytes: &[u8]) -> bool {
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
            unsafe { WinHttpWebSocketShutdown(handle, code, null(), 0) };
        }
    }

    pub(crate) fn abort(&self, code: u16) {
        if let Some(handle) = self.handle() {
            // SAFETY: `handle` is non-null, and a null reason with length 0 is allowed.
            unsafe { WinHttpWebSocketClose(handle, code, null(), 0) };
        }
    }

    pub(super) fn close_status(&self) -> u16 {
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
        let handle = self.0.swap(null_mut(), Ordering::AcqRel);
        if !handle.is_null() {
            // SAFETY: the swap leaves null behind, which means this non-null handle is closed once.
            unsafe { WinHttpCloseHandle(handle) };
        }
    }
}

pub(crate) struct Connection {
    web_socket: Arc<WebSocket>,
    pub(super) release: Option<String>,
    _connect: Handle,
    _session: Handle,
}

pub(crate) fn open_session() -> Option<Handle> {
    let agent = wide(&format!("EclipticaHUD/{}", crate::update::VERSION));
    // SAFETY: `agent` is NUL-terminated UTF-16 and outlives the calls; handles are checked before use.
    unsafe {
        let raw = [
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
        ]
        .into_iter()
        .find_map(|access| {
            let handle = WinHttpOpen(agent.as_ptr(), access, null(), null(), 0);
            (!handle.is_null()).then_some(handle)
        })
        .unwrap_or(null_mut());
        let session = Handle(raw);
        (!session.0.is_null()
            && WinHttpSetTimeouts(session.0, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS) != 0)
            .then_some(session)
    }
}

pub(crate) fn status(request: &Handle) -> Option<u32> {
    let mut code = 0u32;
    let mut len = 4u32;
    // SAFETY: the request handle is live, and the buffer and its length describe `code`.
    let is_ok = unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut code).cast::<c_void>(),
            &raw mut len,
            null_mut(),
        )
    } != 0;
    is_ok.then_some(code)
}

const MAX_HEADER_LEN: usize = 256;

pub(crate) fn header(request: &Handle, header_name: &str) -> Option<String> {
    let name = wide(header_name);
    let mut text = [0u16; MAX_HEADER_LEN + 1];
    let mut len = crate::numeric::to_u32(std::mem::size_of_val(&text));
    // SAFETY: the request handle is live, `name` is NUL-terminated, and `len` is the size of `text` in bytes.
    let is_ok = unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_CUSTOM,
            name.as_ptr(),
            text.as_mut_ptr().cast::<c_void>(),
            &raw mut len,
            null_mut(),
        )
    } != 0;
    let count = crate::numeric::to_usize(len) / 2;
    is_ok
        .then(|| String::from_utf16(text.get(..count)?).ok())
        .flatten()
}

fn latest_release(request: &Handle) -> Option<String> {
    header(request, "x-latest-release").filter(|value| value.len() <= MAX_TAG_LEN)
}

pub(crate) fn send_http(
    session: &Handle,
    url: &Url,
    verb: &str,
    headers: Option<&[u16]>,
    body: &[u8],
    upgrade_ws: bool,
) -> Option<(Handle, Handle)> {
    let body_len = u32::try_from(body.len()).ok()?;
    let (header_ptr, header_len) = headers.map_or((null(), 0), |text| (text.as_ptr(), u32::MAX));
    let body_ptr = if body.is_empty() {
        null()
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
            null(),
            null(),
            null(),
            flags,
        ));
        let upgraded = !upgrade_ws
            || WinHttpSetOption(request.0, WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, null(), 0) != 0;
        let ok = !connect.0.is_null()
            && !request.0.is_null()
            && upgraded
            && WinHttpSendRequest(
                request.0, header_ptr, header_len, body_ptr, body_len, body_len, 0,
            ) != 0
            && WinHttpReceiveResponse(request.0, null_mut()) != 0;
        ok.then_some((connect, request))
    }
}

pub(super) struct Posted {
    pub status: Option<u32>,
    pub release: Option<String>,
}

pub(super) fn post(url: &Url, body: &[u8]) -> Option<Posted> {
    let session = open_session()?;
    let headers = wide("Content-Type: application/octet-stream\r\n");
    let (_connect, request) = send_http(&session, url, "POST", Some(&headers), body, false)?;
    Some(Posted {
        status: status(&request),
        release: latest_release(&request),
    })
}

impl Connection {
    pub(crate) fn open_protocol(url: &Url, protocol: &str) -> Option<Connection> {
        Connection::open_with(url, Some(protocol))
    }

    pub(crate) fn web_socket(&self) -> &Arc<WebSocket> {
        &self.web_socket
    }

    pub(super) fn open_with(url: &Url, protocol: Option<&str>) -> Option<Connection> {
        let headers = protocol
            .map(|protocol_name| wide(&format!("Sec-WebSocket-Protocol: {protocol_name}\r\n")));
        let session = open_session()?;
        let (connect, request) = send_http(&session, url, "GET", headers.as_deref(), &[], true)?;
        if status(&request) != Some(101) {
            return None;
        }
        let release = latest_release(&request);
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
                release,
                _connect: connect,
                _session: session,
            })
        }
    }
}
