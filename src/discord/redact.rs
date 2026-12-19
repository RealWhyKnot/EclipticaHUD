const HIDDEN: &str = "[redacted]";

const LINE_CLIP: usize = 1024;

const SECRET_KEYS: &[&str] = &["secret", "join", "spectate", "match"];

fn is_id(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-'
}

fn is_instance(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"~()_-.%".contains(&byte)
}

fn run(bytes: &[u8], accepts: fn(u8) -> bool) -> usize {
    bytes.iter().take_while(|&&byte| accepts(byte)).count()
}

fn has_prefix_ignoring_case(bytes: &[u8], prefix: &[u8]) -> bool {
    bytes.len() >= prefix.len() && bytes[..prefix.len()].eq_ignore_ascii_case(prefix)
}

fn quoted_value(bytes: &[u8]) -> Option<(usize, usize)> {
    let key = SECRET_KEYS.iter().find(|key_name| {
        let key_name = key_name.as_bytes();
        bytes.len() > key_name.len() + 1
            && &bytes[1..=key_name.len()] == key_name
            && bytes[key_name.len() + 1] == b'"'
    })?;
    let whitespace = |bytes: &[u8]| {
        bytes
            .iter()
            .take_while(|byte| byte.is_ascii_whitespace())
            .count()
    };
    let mut at = key.len() + 2;
    at += whitespace(&bytes[at..]);
    if bytes.get(at) != Some(&b':') {
        return None;
    }
    at += 1;
    at += whitespace(&bytes[at..]);
    if bytes.get(at) != Some(&b'"') {
        return None;
    }
    at += 1;
    let mut end = at;
    while end < bytes.len() && bytes[end] != b'"' {
        end += if bytes[end] == b'\\' { 2 } else { 1 };
    }
    Some((at, end.min(bytes.len())))
}

fn secret_at(bytes: &[u8]) -> Option<(usize, usize)> {
    match bytes[0] {
        b'"' => quoted_value(bytes),
        b'w' | b'W' if has_prefix_ignoring_case(bytes, b"wrld_") => {
            let colon = 5 + run(&bytes[5..], is_id);
            if bytes.get(colon) != Some(&b':') {
                return None;
            }
            let end = colon + 1 + run(&bytes[colon + 1..], is_instance);
            (end > colon + 1).then_some((colon + 1, end))
        }
        b'u' | b'U' if has_prefix_ignoring_case(bytes, b"usr_") => {
            let end = 4 + run(&bytes[4..], is_id);
            (end > 4).then_some((4, end))
        }
        b'i' | b'I' if has_prefix_ignoring_case(bytes, b"instanceid=") => {
            let end = 11 + run(&bytes[11..], is_instance);
            (end > 11).then_some((11, end))
        }
        _ => None,
    }
}

pub(super) fn redact(message: &str) -> String {
    let bytes = message.as_bytes();
    let mut out = String::with_capacity(message.len());
    let (mut at, mut copied) = (0, 0);
    while at < bytes.len() {
        if is_instance(bytes[at]) && (at == 0 || !is_instance(bytes[at - 1])) {
            let length = run(&bytes[at..], is_instance);
            if bytes[at..at + length].contains(&b'~') {
                out.push_str(&message[copied..at]);
                out.push_str(HIDDEN);
                at += length;
                copied = at;
                continue;
            }
        }
        match secret_at(&bytes[at..]) {
            Some((keep, end)) => {
                out.push_str(&message[copied..at + keep]);
                out.push_str(HIDDEN);
                at += end;
                copied = at;
            }
            None => at += 1,
        }
    }
    out.push_str(&message[copied..]);
    out
}

pub(super) fn log_line(message: &str) -> String {
    redact(message)
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .take(LINE_CLIP)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::log::take_logged;
    use super::super::*;
    use super::*;

    const UID: &str = "4e64b21b-fbd0-4c12-8b55-c8c500b517b1";
    const LOCATION: &str = "wrld_0fb88df3-2057-4c2f-8e06-e948864378fd:87887~hidden(usr_4e64b21b-fbd0-4c12-8b55-c8c500b517b1)~region(use)";
    const WORLD: &str = "wrld_0fb88df3-2057-4c2f-8e06-e948864378fd";

    fn leaks(text: &str) -> Option<String> {
        let lower = text.to_ascii_lowercase();
        let bytes = lower.as_bytes();
        for (index, _) in lower.match_indices("usr_") {
            if bytes.get(index + 4).is_some_and(u8::is_ascii_alphanumeric) {
                return Some(format!("user id at {index}"));
            }
        }
        for (index, _) in lower.match_indices("instanceid=") {
            if bytes.get(index + 11).is_some_and(u8::is_ascii_alphanumeric) {
                return Some(format!("instance id at {index}"));
            }
        }
        for needle in [
            "4e64b21b",
            "c8c500b517b1",
            "87887",
            "hidden(",
            "8jov9xedpo",
            "nonce(",
        ] {
            if lower.contains(needle) {
                return Some(format!("{needle:?} found"));
            }
        }
        for (index, _) in lower.match_indices("wrld_") {
            let id = run(&bytes[index + 5..], is_id);
            if bytes.get(index + 5 + id) == Some(&b':')
                && bytes.get(index + 6 + id).is_some_and(|&next| next != b'[')
            {
                return Some(format!("location at {index}"));
            }
        }
        None
    }

    fn assert_clean(text: &str) {
        if let Some(why) = leaks(text) {
            panic!("{why}: {text}");
        }
    }

    fn reply_for(location: &str) -> String {
        let mut game_state = GameState::default();
        let mut feed = |time: &str, message: &str| {
            game_state
                .feed(&format!("2026.09.14 {time} Debug      -  {message}"))
                .unwrap()
        };
        feed("03:59:35", &format!("[Behaviour] Joining {location}"));
        let now = feed(
            "04:02:02",
            "ECLIPTICA - now in stage: Stage_BalboaRuins on phase: 0.19 as class: Nekomancer",
        );
        let payload = activity(&game_state, now, 1_800_000_000)
            .unwrap()
            .to_default_json();
        assert!(
            payload.contains(location) || payload.contains("instanceId="),
            "{payload}"
        );
        format!("{{\"cmd\":\"SET_ACTIVITY\",\"data\":{payload},\"evt\":null,\"nonce\":\"3\"}}")
    }

    #[test]
    fn redacts_locations_users_and_join_urls() {
        let reply = reply_for(LOCATION);
        assert!(reply.contains(LOCATION) && reply.contains("\"join\":"));
        let line = log_line(&format!("reply {reply}"));
        assert_clean(&line);
        assert!(line.contains("\"join\":\"[redacted]\""), "{line}");
        assert!(
            line.contains(&format!("worldId={WORLD}&instanceId=[redacted]")),
            "{line}"
        );
        assert!(line.contains("\"cmd\":\"SET_ACTIVITY\"") && line.contains("\"nonce\":\"3\""));
        assert!(line.contains("Balboa"), "{line}");

        let long = format!("{LOCATION}~nonce({UID}{UID}{UID})");
        let reply = reply_for(&long);
        assert!(reply.contains("Join in VRChat") && !reply.contains("\"join\":"));
        assert_clean(&log_line(&reply));

        for message in [
            format!("joining {LOCATION}"),
            format!("vrchat://launch?ref=vrchat.com&id={LOCATION}"),
            format!("{WORLD}:12345~hidden(8JoV9XEdpo)~region(eu)"),
            format!("USR_{UID} and Usr_{UID} and InstanceID=87887~region(us)"),
            format!("{{\"secret\" : \"{LOCATION}\"}}"),
            format!("{{\"secret\":\"weird \\\"quoted\\\" 8JoV9XEdpo {UID}\"}}"),
            format!("{{\"spectate\":\"{UID}\",\"match\":\"87887\"}}"),
            format!(
                "https://vrchat.com/home/launch?worldId={WORLD}&instanceId=87887~hidden(usr_{UID})"
            ),
        ] {
            assert_clean(&log_line(&message));
        }
        assert_eq!(
            log_line(&format!("joining {WORLD}")),
            format!("joining {WORLD}")
        );
        assert_eq!(redact(&redact(&reply)), redact(&reply));
    }

    #[test]
    fn every_cut_of_a_reply_stays_clean() {
        let reply = reply_for(LOCATION);
        let join = format!(
            "{{\"cmd\":\"DISPATCH\",\"data\":{{\"secret\":\"{LOCATION}\"}},\"evt\":\"ACTIVITY_JOIN\"}}"
        );
        for text in [reply, join] {
            for (index, _) in text.char_indices() {
                assert_clean(&log_line(&text[..index]));
                assert_clean(&log_line(&text[index..]));
                assert_clean(
                    &redact(&text[..index])
                        .chars()
                        .take(DIAGNOSTIC_CLIP)
                        .collect::<String>(),
                );
            }
        }
    }

    #[test]
    fn oversized_and_malformed_payloads_stay_clean() {
        let reply = reply_for(LOCATION);
        let huge = format!("{}{reply}", "x".repeat(70_000));
        let line = log_line(&format!("connection lost: {huge}"));
        assert!(line.chars().count() <= LINE_CLIP);
        assert_clean(&line);
        let many = reply.repeat(200);
        assert_clean(&redact(&many));
        assert_clean(&log_line(&many));

        let bytes: Vec<u8> = reply
            .bytes()
            .enumerate()
            .map(|(index, byte)| if index % 17 == 0 { 0xff } else { byte })
            .collect();
        let line = log_line(&String::from_utf8_lossy(&bytes));
        assert!(!line.contains("4e64b21b-fbd0"));
        assert!(!line.contains("87887~hidden"));

        for message in [
            format!("{{\"join\":\"{LOCATION}"),
            format!("{{\"join\":\"{LOCATION}\\"),
            format!("{{\"join\": \t\"\\\"{LOCATION}"),
            format!("{{\"secret\":\n\"{LOCATION}\"}}"),
            format!("\u{e9}usr_{UID}\u{e9}{LOCATION}\u{1F600}"),
            format!("discord error: {{\"message\":\"Invalid secret {LOCATION}\"\r\n}}"),
            format!(
                "{{\"data\":{{\"code\":4000,\"message\":\"bad\"}},\"secrets\":{{\"join\":\"{LOCATION}\"}}"
            ),
            format!("\"join\"\"join\":\"{LOCATION}\""),
            format!("wrld_:{LOCATION}"),
            format!("{WORLD}{WORLD}:{UID}"),
        ] {
            let line = log_line(&message);
            assert_clean(&line);
            assert!(!line.contains('\n') && !line.contains('\r'));
        }
        for message in [
            "",
            "\"",
            "\"join",
            "\"join\"",
            "\"join\":",
            "wrld_",
            "usr_",
            "instanceId=",
        ] {
            assert_eq!(log_line(message), message);
        }
    }

    #[test]
    fn diag_never_writes_a_location() {
        take_logged();
        let reply = reply_for(LOCATION);
        info!("reply {reply}");
        info!("connection lost: {LOCATION}");
        info!("handshake on discord-ipc-0 failed: {{\"secret\":\"{LOCATION}\"}}");
        launch_vrchat(LOCATION);
        let logged = take_logged();
        assert_eq!(logged.len(), 4);
        assert_eq!(logged[3], format!("joining {WORLD}"));
        for line in &logged {
            assert_clean(line);
        }
    }
}
