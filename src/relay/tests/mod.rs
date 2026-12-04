use super::proto::tests::{LOCATION, USER_ID};
use super::proto::{
    MAX_DAMAGE, Message, RUN, RUNS, Totals, claim_hash, decode_run, member_hash, room_hash,
};

fn dealt(amount: u64) -> Totals {
    Totals::from((amount, 0))
}
use super::*;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

mod basics;
mod links;
mod live;

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut digest: [u32; 5] = [
        0x6745_2301,
        0xEFCD_AB89,
        0x98BA_DCFE,
        0x1032_5476,
        0xC3D2_E1F0,
    ];
    let mut padded = data.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&(crate::numeric::to_u64(data.len()) * 8).to_be_bytes());
    for block in padded.as_chunks::<64>().0 {
        let mut words = [0u32; 80];
        for (word, chunk) in words.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_be_bytes(*chunk);
        }
        for at in 16..80 {
            words[at] =
                (words[at - 3] ^ words[at - 8] ^ words[at - 14] ^ words[at - 16]).rotate_left(1);
        }
        let mut state = digest;
        for (round, word) in words.iter().enumerate() {
            let (mixed, constant) = match round {
                0..=19 => ((state[1] & state[2]) | (!state[1] & state[3]), 0x5A82_7999),
                20..=39 => (state[1] ^ state[2] ^ state[3], 0x6ED9_EBA1),
                40..=59 => (
                    (state[1] & state[2]) | (state[1] & state[3]) | (state[2] & state[3]),
                    0x8F1B_BCDC,
                ),
                _ => (state[1] ^ state[2] ^ state[3], 0xCA62_C1D6),
            };
            let next = state[0]
                .rotate_left(5)
                .wrapping_add(mixed)
                .wrapping_add(state[4])
                .wrapping_add(constant)
                .wrapping_add(*word);
            state.rotate_right(1);
            state[2] = state[2].rotate_left(30);
            state[0] = next;
        }
        for (sum, value) in digest.iter_mut().zip(state) {
            *sum = sum.wrapping_add(value);
        }
    }
    let mut out = [0u8; 20];
    for (bytes, value) in out.as_chunks_mut::<4>().0.iter_mut().zip(digest) {
        *bytes = value.to_be_bytes();
    }
    out
}

fn base64(data: &[u8]) -> String {
    const BASE64_ALPHABET: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let packed = u32::from(chunk[0]) << 16
            | u32::from(*chunk.get(1).unwrap_or(&0)) << 8
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for index in 0..4 {
            if index <= chunk.len() {
                out.push(char::from(
                    BASE64_ALPHABET[crate::numeric::to_usize(packed >> (18 - 6 * index) & 63)],
                ));
            } else {
                out.push('=');
            }
        }
    }
    out
}

struct Peer {
    stream: TcpStream,
    path: String,
    runs: std::collections::VecDeque<Vec<u8>>,
}

impl Peer {
    fn accept(listener: &TcpListener) -> Peer {
        Peer::accept_then(listener, || ())
    }

    fn accept_then(listener: &TcpListener, before: impl FnOnce()) -> Peer {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        let mut request = Vec::new();
        let mut byte = [0u8; 1];
        while !request.ends_with(b"\r\n\r\n") {
            stream.read_exact(&mut byte).unwrap();
            request.push(byte[0]);
        }
        let request = String::from_utf8(request).unwrap();
        let path = request.split(' ').nth(1).unwrap().to_string();
        let key = request
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("sec-websocket-key")
                    .then(|| value.trim())
            })
            .unwrap();
        before();
        let accept_key = base64(&sha1(
            format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes(),
        ));
        write!(
            stream,
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept_key}\r\n\r\n"
        )
        .unwrap();
        Peer {
            stream,
            path,
            runs: VecDeque::default(),
        }
    }

    fn frame(&mut self) -> Option<(u8, Vec<u8>)> {
        let mut header = [0u8; 2];
        self.stream.read_exact(&mut header).ok()?;
        let opcode = header[0] & 0x0f;
        let mut len = crate::numeric::to_usize(header[1] & 0x7f);
        if len == 126 {
            let mut extended = [0u8; 2];
            self.stream.read_exact(&mut extended).ok()?;
            len = crate::numeric::to_usize(u16::from_be_bytes(extended));
        } else if len == 127 {
            let mut extended = [0u8; 8];
            self.stream.read_exact(&mut extended).ok()?;
            len = crate::numeric::to_usize(u64::from_be_bytes(extended));
        }
        let mut mask = [0u8; 4];
        if header[1] & 0x80 != 0 {
            self.stream.read_exact(&mut mask).ok()?;
        }
        let mut payload = vec![0u8; len];
        self.stream.read_exact(&mut payload).ok()?;
        for (index, byte) in payload.iter_mut().enumerate() {
            *byte ^= mask[index % 4];
        }
        Some((opcode, payload))
    }

    fn raw(&mut self) -> Option<(u8, Vec<u8>)> {
        loop {
            let (opcode, payload) = self.frame()?;
            if opcode == 0x9 {
                self.send(0xA, &payload);
                continue;
            }
            if opcode == 0xA {
                continue;
            }
            return Some((opcode, payload));
        }
    }

    fn data(&mut self) -> Option<(u8, Vec<u8>)> {
        loop {
            let (opcode, payload) = self.raw()?;
            if opcode == 0x2 && payload.first() == Some(&RUN) {
                self.runs.push_back(payload);
                continue;
            }
            return Some((opcode, payload));
        }
    }

    fn run(&mut self) -> Vec<u8> {
        if let Some(payload) = self.runs.pop_front() {
            return payload;
        }
        let (opcode, payload) = self.raw().unwrap();
        assert_eq!((opcode, payload.first()), (0x2, Some(&RUN)));
        payload
    }

    fn send(&mut self, opcode: u8, payload: &[u8]) {
        let mut frame = vec![0x80 | opcode];
        if payload.len() < 126 {
            frame.push(crate::numeric::to_u8(payload.len()));
        } else {
            frame.push(126);
            frame.extend_from_slice(&crate::numeric::to_u16(payload.len()).to_be_bytes());
        }
        frame.extend_from_slice(payload);
        let _ = self.stream.write_all(&frame);
    }

    fn close_later(mut self) -> std::thread::JoinHandle<u16> {
        std::thread::spawn(move || self.expect_close())
    }

    fn expect_close(&mut self) -> u16 {
        let (opcode, payload) = self.data().unwrap();
        assert_eq!(opcode, 0x8);
        self.send(0x8, &payload[..2.min(payload.len())]);
        u16::from_be_bytes([payload[0], payload[1]])
    }
}

fn test_want(port: u16, location: &str) -> Want {
    Want {
        url: format!("ws://127.0.0.1:{port}/ws"),
        location: location.to_string(),
        user_id: USER_ID.to_string(),
    }
}

fn wait_for<Out>(mut poll: impl FnMut() -> Option<Out>) -> Out {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(value) = poll() {
            return value;
        }
        assert!(Instant::now() < end, "timed out");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn refused_by_server(code: u16, link: Link) {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    hub.sync(Some(test_want(port, LOCATION)), None);
    let mut peer = Peer::accept(&listener);
    peer.data().unwrap();
    wait_for(|| (hub.poll().link == Link::Connected).then_some(()));
    peer.send(0x8, &code.to_be_bytes());
    let (opcode, payload) = peer.data().unwrap();
    assert_eq!(opcode, 0x8);
    assert_eq!(u16::from_be_bytes([payload[0], payload[1]]), 1000);
    assert!(peer.data().is_none());
    wait_for(|| (hub.poll().link == link).then_some(()));
    listener.set_nonblocking(true).unwrap();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(4) {
        match listener.accept() {
            Err(error) => assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock),
            Ok(_) => panic!("reconnected after {code} in {:?}", start.elapsed()),
        }
        assert_eq!(hub.poll().link, link);
        std::thread::sleep(Duration::from_millis(100));
    }
    let start = Instant::now();
    assert!(hub.shutdown(Duration::from_secs(5)));
    assert!(start.elapsed() < Duration::from_secs(1));
    assert_eq!(hub.poll().link, Link::Off);
}

fn live_want(url: &str, location: &str, user_id: &str) -> Want {
    Want {
        url: url.to_string(),
        location: location.to_string(),
        user_id: user_id.to_string(),
    }
}

fn is_live_seen(hub: &Hub, member: proto::Member, damage: u64) -> bool {
    hub.poll().snapshots.iter().any(|snapshot| {
        snapshot
            .entries
            .iter()
            .any(|(entry_member, totals)| *entry_member == member && totals.dealt == damage)
    })
}

pub(crate) fn hub() -> &'static Hub {
    Box::leak(Box::new(Hub::new()))
}

pub(crate) fn connect(hub: &Hub) -> u64 {
    hub.set_link(Link::Connected)
}

pub(crate) fn push(hub: &Hub, id: u64, snapshot: Snapshot) {
    hub.push_snapshot(id, snapshot);
}

pub(crate) fn drop_link(hub: &Hub) {
    hub.set_link(Link::Retrying);
}
