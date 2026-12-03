use super::pipe::Pipe;
use super::tracks::VideoId;
use crate::relay::client::{Connection, GOING_AWAY, NORMAL, WebSocket};
use crate::relay::{Url, random};
use crate::update::json_str;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};
use windows_sys::Win32::Networking::WinHttp::{
    WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE, WINHTTP_WEB_SOCKET_UTF8_FRAGMENT_BUFFER_TYPE,
    WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE,
};

const MESH_URL: &str = "wss://vrcresolver.com/mesh";
const PROTOCOL: &str = "vrcresolver-v3";
const PIPE: &str = r"\\.\pipe\vrcresolver.resolve";
const FORMAT: &str = "bestaudio[ext=m4a][protocol^=http]";
const REQUEST_ID: &str = "ehud1";
const MAX_MESSAGE: usize = 256 * 1024;
const PIPE_TIMEOUT: Duration = Duration::from_secs(20);
const MESH_TIMEOUT: Duration = Duration::from_secs(45);
const MAX_FRAMES: usize = 400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ResolveError {
    Offline,
    Refused(String),
    RateLimited,
    Protocol,
    TimedOut,
}

impl std::fmt::Display for ResolveError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResolveError::Offline => write!(formatter, "vrcresolver couldn't be reached"),
            ResolveError::Refused(reason) => {
                write!(formatter, "vrcresolver couldn't resolve it ({reason})")
            }
            ResolveError::RateLimited => write!(formatter, "vrcresolver asked us to slow down"),
            ResolveError::Protocol => write!(formatter, "vrcresolver sent something unexpected"),
            ResolveError::TimedOut => write!(formatter, "vrcresolver took too long"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Via {
    Pipe,
    Mesh,
}

pub(crate) struct Resolved {
    pub url: String,
    pub via: Via,
}

pub(crate) fn request(video: VideoId) -> String {
    format!(
        "{{\"action\":\"resolve\",\"id\":\"{REQUEST_ID}\",\"url\":\"https://www.youtube.com/watch?v={video}\",\"player\":\"avpro\",\"accept_protocols\":[\"http\"],\"vrchat_format_arg\":\"{FORMAT}\"}}"
    )
}

pub(crate) fn answer(body: &str) -> Option<Result<String, ResolveError>> {
    match json_str(body, "action")?.as_str() {
        "resolved" if json_str(body, "id").as_deref() == Some(REQUEST_ID) => {
            let url = json_str(body, "url").ok_or(ResolveError::Protocol);
            Some(url.and_then(|candidate| {
                let is_web = candidate.starts_with("https://") || candidate.starts_with("http://");
                if is_web
                    && !candidate
                        .chars()
                        .any(|character| character.is_control() || character.is_whitespace())
                {
                    Ok(candidate)
                } else {
                    Err(ResolveError::Protocol)
                }
            }))
        }
        "fallback_native" => Some(Err(ResolveError::Refused(
            json_str(body, "reason").unwrap_or_else(|| "no reason".into()),
        ))),
        "rate_limited" => Some(Err(ResolveError::RateLimited)),
        "protocol_error" => Some(Err(ResolveError::Protocol)),
        _ => None,
    }
}

pub(crate) fn host(url: &str) -> &str {
    let rest = url
        .split_once("://")
        .map_or(url, |(_, after_scheme)| after_scheme);
    rest.split(['/', '?', '#']).next().unwrap_or_default()
}

pub(crate) fn resolve(video: VideoId) -> Result<Resolved, ResolveError> {
    if let Some(Ok(url)) = pipe(PIPE, PIPE_TIMEOUT, video) {
        return Ok(Resolved {
            url,
            via: Via::Pipe,
        });
    }
    let url = mesh(video, Instant::now() + MESH_TIMEOUT)?;
    Ok(Resolved {
        url,
        via: Via::Mesh,
    })
}

fn pipe(path: &str, limit: Duration, video: VideoId) -> Option<Result<String, ResolveError>> {
    let mut pipe = Pipe::open(path, limit).ok()?;
    let line = format!("{}\n", request(video));
    pipe.write_all(line.as_bytes()).ok()?;
    let mut reader = BufReader::new(pipe.take(crate::numeric::to_u64(MAX_MESSAGE)));
    let mut body = String::new();
    loop {
        body.clear();
        if reader.read_line(&mut body).ok()? == 0 {
            return None;
        }
        if let Some(answer) = answer(&body) {
            return Some(answer);
        }
    }
}

fn read_text(web_socket: &WebSocket, buf: &mut [u8]) -> Result<String, ResolveError> {
    let mut message = Vec::new();
    loop {
        let (read, kind) = web_socket.receive(buf).ok_or(ResolveError::Offline)?;
        if kind == WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE {
            return Err(ResolveError::Offline);
        }
        message.extend_from_slice(&buf[..read]);
        if message.len() > MAX_MESSAGE {
            return Err(ResolveError::Protocol);
        }
        if kind == WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE {
            return String::from_utf8(message).map_err(|error| {
                tracing::debug!("resolver sent invalid text: {error}");
                ResolveError::Protocol
            });
        }
        if kind != WINHTTP_WEB_SOCKET_UTF8_FRAGMENT_BUFFER_TYPE {
            message.clear();
        }
    }
}

fn mesh(video: VideoId, deadline: Instant) -> Result<String, ResolveError> {
    let url = Url::parse(MESH_URL).ok_or(ResolveError::Protocol)?;
    let connection = Connection::open_protocol(&url, PROTOCOL).ok_or(ResolveError::Offline)?;
    let (done, finished) = mpsc::channel::<()>();
    let watched = Arc::clone(connection.web_socket());
    let watchdog = std::thread::Builder::new()
        .name("ehud-music-resolve".into())
        .spawn(move || {
            let left = deadline.saturating_duration_since(Instant::now());
            let is_late = finished.recv_timeout(left) == Err(RecvTimeoutError::Timeout);
            if is_late {
                watched.abort(GOING_AWAY);
            }
            is_late
        })
        .map_err(|error| {
            tracing::debug!("resolver watchdog didn't start: {error}");
            ResolveError::Offline
        })?;
    let answer = exchange(connection.web_socket(), video);
    drop(done);
    let is_late = watchdog.join().unwrap_or(true);
    match answer {
        Err(_) if is_late => Err(ResolveError::TimedOut),
        answer => answer,
    }
}

fn exchange(web_socket: &WebSocket, video: VideoId) -> Result<String, ResolveError> {
    let hello = format!(
        "{{\"action\":\"client_hello\",\"client_id\":\"{:016x}{:016x}\",\"accept_formats\":[\"json\"]}}",
        random(),
        random()
    );
    if !web_socket.send_text(&hello) {
        return Err(ResolveError::Offline);
    }
    let mut buf = vec![0u8; 16 * 1024];
    let mut has_sent = false;
    for _ in 0..MAX_FRAMES {
        let body = read_text(web_socket, &mut buf)?;
        match json_str(&body, "action").as_deref() {
            Some("welcome") if !has_sent => {
                has_sent = true;
                if !web_socket.send_text(&request(video)) {
                    return Err(ResolveError::Offline);
                }
            }
            Some("ping") => {
                web_socket.send_text("{\"action\":\"pong\"}");
            }
            _ => {
                if let Some(answer) = answer(&body) {
                    web_socket.shutdown(NORMAL);
                    return answer;
                }
            }
        }
    }
    Err(ResolveError::Protocol)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_asks_for_audio_only_without_hls() {
        let body = request("lhuJa0xypYc");
        assert_eq!(json_str(&body, "action").as_deref(), Some("resolve"));
        assert_eq!(
            json_str(&body, "url").as_deref(),
            Some("https://www.youtube.com/watch?v=lhuJa0xypYc")
        );
        assert_eq!(json_str(&body, "player").as_deref(), Some("avpro"));
        assert_eq!(
            json_str(&body, "vrchat_format_arg").as_deref(),
            Some("bestaudio[ext=m4a][protocol^=http]")
        );
        assert!(body.contains("\"accept_protocols\":[\"http\"]"));
        assert!(!body.contains("dash"));
        assert!(!body.contains("hls"));
    }

    #[test]
    fn answers_are_read_from_resolver_frames() {
        assert_eq!(
            answer(
                r#"{"action":"resolved","id":"ehud1","url":"https://proxy.example/m.mp4?a=1\u0026b=2"}"#
            ),
            Some(Ok("https://proxy.example/m.mp4?a=1&b=2".to_string()))
        );
        assert_eq!(
            answer(r#"{"action":"fallback_native","id":"ehud1","reason":"unavailable"}"#),
            Some(Err(ResolveError::Refused("unavailable".into())))
        );
        assert_eq!(
            answer(r#"{"action":"rate_limited"}"#),
            Some(Err(ResolveError::RateLimited))
        );
        assert_eq!(
            answer(r#"{"action":"resolved","id":"ehud1","url":"file:///c:/x"}"#),
            Some(Err(ResolveError::Protocol))
        );
        assert_eq!(
            answer(
                r#"{"action":"resolved","id":"ehud1","url":"https://a/b\noutput = \"C:\\x.bat\""}"#
            ),
            Some(Err(ResolveError::Protocol))
        );
        assert_eq!(
            answer(r#"{"action":"resolved","id":"ehud1","url":"https://a/b c"}"#),
            Some(Err(ResolveError::Protocol))
        );
        assert_eq!(answer(r#"{"action":"resolve_log","id":"ehud1"}"#), None);
        assert_eq!(
            answer(r#"{"action":"resolved","id":"other","url":"https://a/b"}"#),
            None
        );
    }

    #[test]
    fn only_the_host_of_a_url_is_kept_for_logs() {
        assert_eq!(
            host("https://proxy.example/api/x.mp4?sig=secret"),
            "proxy.example"
        );
        assert_eq!(
            host("http://localhost.youtube.com:8080/v?x"),
            "localhost.youtube.com:8080"
        );
        assert_eq!(host("nonsense"), "nonsense");
    }

    #[test]
    fn a_silent_resolver_pipe_is_given_up_at_its_deadline() {
        let (name, _server) = super::super::pipe::test_server();
        assert_eq!(pipe(&name, Duration::from_millis(50), "lhuJa0xypYc"), None);
    }

    #[test]
    fn the_resolver_pipe_answer_is_read_after_the_request() {
        let (name, server) = super::super::pipe::test_server();
        let answering = std::thread::spawn(move || {
            super::super::pipe::accept(&server);
            let mut asked = String::new();
            let mut lines = BufReader::new(&server);
            lines.read_line(&mut asked).expect("the request arrives");
            let mut out = lines.into_inner();
            out.write_all(b"{\"action\":\"resolve_log\",\"id\":\"ehud1\"}\n")
                .expect("the log line is sent");
            out.write_all(b"{\"action\":\"resolved\",\"id\":\"ehud1\",\"url\":\"https://a/b\"}\n")
                .expect("the answer is sent");
            asked
        });
        assert_eq!(
            pipe(&name, Duration::from_mins(1), "lhuJa0xypYc"),
            Some(Ok("https://a/b".to_string()))
        );
        let asked = answering.join().expect("the server thread doesn't panic");
        assert_eq!(asked, format!("{}\n", request("lhuJa0xypYc")));
    }
}
