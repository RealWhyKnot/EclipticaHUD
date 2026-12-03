use super::{
    APP_ID, Duration, File, Instant, Link, Read, Write, clip, escape_json, io, json_str, link,
    redact, set_link,
};
use tracing::info;

const REPLY_WAIT: Duration = Duration::from_secs(5);

pub(super) const DIAGNOSTIC_CLIP: usize = 600;

fn frame(opcode: u32, body: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(&opcode.to_le_bytes());
    out.extend_from_slice(&crate::numeric::to_u32(body.len()).to_le_bytes());
    out.extend_from_slice(body.as_bytes());
    out
}

pub(super) fn set_activity_command(process_id: u32, nonce: u64, activity: Option<&str>) -> String {
    match activity {
        Some(payload) => format!(
            "{{\"cmd\":\"SET_ACTIVITY\",\"args\":{{\"pid\":{process_id},\"activity\":{payload}}},\"nonce\":\"{nonce}\"}}"
        ),
        None => {
            format!(
                "{{\"cmd\":\"SET_ACTIVITY\",\"args\":{{\"pid\":{process_id}}},\"nonce\":\"{nonce}\"}}"
            )
        }
    }
}

fn join_secret(body: &str) -> Option<String> {
    if json_str(body, "evt").as_deref() != Some("ACTIVITY_JOIN") {
        return None;
    }
    json_str(body, "secret")
}

pub(super) struct Connection {
    pipe: File,
    nonce: u64,
    last_reply: String,
}

impl Connection {
    pub(super) fn open() -> Option<Connection> {
        for index in 0..10 {
            let Ok(pipe) = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(format!(r"\\?\pipe\discord-ipc-{index}"))
            else {
                continue;
            };
            let mut connection = Connection {
                pipe,
                nonce: 0,
                last_reply: String::new(),
            };
            match connection.handshake() {
                Ok(()) => {
                    info!("connected on discord-ipc-{index}");
                    return Some(connection);
                }
                Err(error) => info!("handshake on discord-ipc-{index} failed: {error}"),
            }
        }
        None
    }

    fn send(&mut self, opcode: u32, body: &str) -> io::Result<()> {
        self.pipe.write_all(&frame(opcode, body))
    }

    pub(super) fn command(&mut self, body: impl FnOnce(u64) -> String) -> io::Result<()> {
        self.nonce += 1;
        let text = body(self.nonce);
        self.send(1, &text)
    }

    fn available(&self) -> io::Result<u32> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Pipes::PeekNamedPipe;
        let mut available = 0u32;
        // SAFETY: the pipe handle is open for as long as `self`, and `available` is a live u32.
        let did_peek = unsafe {
            PeekNamedPipe(
                self.pipe.as_raw_handle().cast(),
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                &raw mut available,
                std::ptr::null_mut(),
            )
        } != 0;
        if did_peek {
            Ok(available)
        } else {
            Err(io::Error::last_os_error())
        }
    }

    fn next_frame(&mut self) -> io::Result<Option<(u32, String)>> {
        if self.available()? < 8 {
            return Ok(None);
        }
        let mut opcode = [0u8; 4];
        let mut len = [0u8; 4];
        self.pipe.read_exact(&mut opcode)?;
        self.pipe.read_exact(&mut len)?;
        let opcode = u32::from_le_bytes(opcode);
        let len = crate::numeric::to_usize(u32::from_le_bytes(len));
        if len > 64 * 1024 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "frame too large",
            ));
        }
        let mut body = vec![0u8; len];
        self.pipe.read_exact(&mut body)?;
        Ok(Some((opcode, String::from_utf8_lossy(&body).into_owned())))
    }

    fn handshake(&mut self) -> io::Result<()> {
        self.send(
            0,
            &format!("{{\"v\":1,\"client_id\":{}}}", escape_json(APP_ID)),
        )?;
        let deadline = Instant::now() + REPLY_WAIT;
        while Instant::now() < deadline {
            match self.next_frame()? {
                Some((1, body)) if json_str(&body, "evt").as_deref() == Some("READY") => {
                    return self.command(|nonce| {
                        format!(
                            "{{\"cmd\":\"SUBSCRIBE\",\"evt\":\"ACTIVITY_JOIN\",\"nonce\":\"{nonce}\"}}"
                        )
                    });
                }
                Some((2, body)) => {
                    return Err(io::Error::new(io::ErrorKind::ConnectionRefused, body));
                }
                Some(_) => {}
                None => std::thread::sleep(Duration::from_millis(50)),
            }
        }
        Err(io::Error::new(io::ErrorKind::TimedOut, "no READY"))
    }

    pub(super) fn pump(&mut self) -> io::Result<Vec<String>> {
        let mut joins = Vec::new();
        while let Some((opcode, body)) = self.next_frame()? {
            match opcode {
                3 => self.send(4, &body)?,
                2 => return Err(io::Error::new(io::ErrorKind::ConnectionAborted, body)),
                _ => {
                    let event = json_str(&body, "evt");
                    if let Some(secret) = join_secret(&body) {
                        joins.push(secret);
                    } else if event.as_deref() == Some("ERROR") {
                        if link() != Link::Rejected {
                            info!("discord error: {}", clip(&redact(&body)));
                        }
                        set_link(Link::Rejected);
                    } else if json_str(&body, "cmd").as_deref() == Some("SET_ACTIVITY") {
                        let shown: String = redact(&body).chars().take(DIAGNOSTIC_CLIP).collect();
                        if shown != self.last_reply {
                            info!("reply {shown}");
                            self.last_reply = shown;
                        }
                        set_link(Link::Connected);
                    }
                }
            }
        }
        Ok(joins)
    }
}

#[cfg(test)]
mod tests {
    use super::super::activity;
    use super::super::log::take_logged;
    use super::*;
    use crate::game::state::GameState;

    const LOCATION: &str = "wrld_0fb88df3-2057-4c2f-8e06-e948864378fd:87887~hidden(usr_4e64b21b-fbd0-4c12-8b55-c8c500b517b1)~region(use)";

    fn feed(game_state: &mut GameState, time: &str, message: &str) -> u64 {
        game_state
            .feed(&format!("2026.09.14 {time} Debug      -  {message}"))
            .unwrap()
    }

    #[test]
    fn frames_are_little_endian() {
        let framed = frame(1, "{}");
        assert_eq!(&framed[..8], &[1, 0, 0, 0, 2, 0, 0, 0]);
        assert_eq!(&framed[8..], b"{}");
    }

    #[test]
    fn join_secret_only_from_join_dispatch() {
        let body = format!(
            "{{\"cmd\":\"DISPATCH\",\"data\":{{\"secret\":\"{LOCATION}\"}},\"evt\":\"ACTIVITY_JOIN\"}}"
        );
        assert_eq!(join_secret(&body).as_deref(), Some(LOCATION));
        assert_eq!(
            join_secret(
                "{\"cmd\":\"DISPATCH\",\"data\":{\"secret\":\"x\"},\"evt\":\"ACTIVITY_SPECTATE\"}"
            ),
            None
        );
    }

    #[test]
    fn set_activity_command_shape() {
        assert_eq!(
            set_activity_command(42, 7, Some("{\"details\":\"x\"}")),
            "{\"cmd\":\"SET_ACTIVITY\",\"args\":{\"pid\":42,\"activity\":{\"details\":\"x\"}},\"nonce\":\"7\"}"
        );
        assert_eq!(
            set_activity_command(42, 8, None),
            "{\"cmd\":\"SET_ACTIVITY\",\"args\":{\"pid\":42},\"nonce\":\"8\"}"
        );
    }

    #[test]
    fn pumped_replies_are_logged_without_the_secret() {
        let (reader, mut writer) = std::io::pipe().unwrap();
        let mut connection = Connection {
            pipe: File::from(std::os::windows::io::OwnedHandle::from(reader)),
            nonce: 0,
            last_reply: String::new(),
        };
        let mut game_state = GameState::default();
        feed(
            &mut game_state,
            "03:59:35",
            &format!("[Behaviour] Joining {LOCATION}"),
        );
        let now = feed(
            &mut game_state,
            "04:02:02",
            "ECLIPTICA - now in stage: Stage_BalboaRuins on phase: 0.19 as class: Nekomancer",
        );
        let payload = activity(&game_state, now, 1_800_000_000).unwrap();
        let reply = format!("{{\"cmd\":\"SET_ACTIVITY\",\"data\":{payload},\"nonce\":\"1\"}}");
        let big = format!(
            "{{\"cmd\":\"SET_ACTIVITY\",\"data\":{payload},\"pad\":\"{}\"}}",
            "x".repeat(60_000)
        );
        let join = format!(
            "{{\"cmd\":\"DISPATCH\",\"data\":{{\"secret\":\"{LOCATION}\"}},\"evt\":\"ACTIVITY_JOIN\"}}"
        );
        let error = format!(
            "{{\"cmd\":\"SET_ACTIVITY\",\"evt\":\"ERROR\",\"data\":{{\"message\":\"bad {LOCATION}\"}}}}"
        );
        take_logged();
        set_link(Link::Off);
        let sender = std::thread::spawn(move || {
            for body in [&reply, &big, &join, &error] {
                writer.write_all(&frame(1, body)).unwrap();
            }
            writer
        });
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut joins = Vec::new();
        while !sender.is_finished() || connection.available().unwrap() > 0 {
            assert!(Instant::now() < deadline, "frames never arrived");
            joins.extend(connection.pump().unwrap());
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut writer = sender.join().unwrap();
        assert_eq!(joins, [LOCATION]);
        writer
            .write_all(&frame(2, &format!("{{\"secret\":\"{LOCATION}\"}}")))
            .unwrap();
        let err = connection.pump().unwrap_err();
        info!("connection lost: {err}");
        set_link(Link::Off);
        let logged = take_logged();
        assert!(
            logged.iter().any(|entry| entry.starts_with("reply ")),
            "{logged:?}"
        );
        assert!(
            logged
                .iter()
                .any(|entry| entry.starts_with("discord error: ")),
            "{logged:?}"
        );
        assert!(
            logged
                .iter()
                .any(|entry| entry.starts_with("connection lost: ")),
            "{logged:?}"
        );
        for line in &logged {
            assert!(line.len() <= 1024 * 4, "{}", line.len());
            for leak in ["usr_4e", "4e64b21b", "87887", "hidden("] {
                assert!(!line.contains(leak), "{leak} in {line}");
            }
        }
    }

    #[test]
    #[ignore = "needs a running Discord client"]
    fn live_handshake() {
        let mut connection = Connection::open().expect("Discord running with IPC");
        std::thread::sleep(Duration::from_millis(500));
        let (opcode, body) = connection.next_frame().unwrap().expect("subscribe reply");
        crate::console::say(format_args!("{opcode} {body}"));
        assert_eq!(opcode, 1);
        assert_eq!(json_str(&body, "cmd").as_deref(), Some("SUBSCRIBE"));
        assert_ne!(json_str(&body, "evt").as_deref(), Some("ERROR"));
    }

    fn live_reply(connection: &mut Connection) -> String {
        let deadline = Instant::now() + REPLY_WAIT;
        while Instant::now() < deadline {
            match connection.next_frame().unwrap() {
                Some((1, body)) if json_str(&body, "cmd").as_deref() == Some("SET_ACTIVITY") => {
                    return body;
                }
                Some(_) => {}
                None => std::thread::sleep(Duration::from_millis(50)),
            }
        }
        panic!("no SET_ACTIVITY reply");
    }

    #[test]
    #[ignore = "needs a running Discord client"]
    fn live_set_activity() {
        let mut game_state = GameState::default();
        feed(
            &mut game_state,
            "03:59:35",
            &format!("[Behaviour] Joining {LOCATION}"),
        );
        for _ in 0..3 {
            feed(&mut game_state, "04:02:02", "spawn token, False, 0");
        }
        let now = feed(
            &mut game_state,
            "04:02:02",
            "ECLIPTICA - now in stage: Stage_BalboaRuins on phase: 0.19 as class: Nekomancer",
        );
        let unix_now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let payload = activity(&game_state, now, unix_now).unwrap();
        let mut connection = Connection::open().expect("Discord running with IPC");
        let process_id = std::process::id();
        connection
            .command(|nonce| set_activity_command(process_id, nonce, Some(&payload)))
            .unwrap();
        let reply = live_reply(&mut connection);
        crate::console::say(format_args!("{reply}"));
        std::thread::sleep(Duration::from_secs(3));
        connection
            .command(|nonce| set_activity_command(process_id, nonce, None))
            .unwrap();
        crate::console::say(format_args!("{}", live_reply(&mut connection)));
        assert_ne!(json_str(&reply, "evt").as_deref(), Some("ERROR"), "{reply}");
    }
}
