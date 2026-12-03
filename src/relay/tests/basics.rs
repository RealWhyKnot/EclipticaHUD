use super::*;

#[test]
fn backoff_doubles_to_sixty_with_bounded_jitter() {
    let mut backoff = Backoff::default();
    let bases: Vec<u64> = (0..8).map(|_| backoff.next_ms(0) / 1000).collect();
    assert_eq!(bases, [2, 4, 8, 16, 32, 60, 60, 60]);
    let mut backoff = Backoff::default();
    for want in [2000u64, 4000, 8000, 16000, 32000, 60000, 60000] {
        let got = backoff.next_ms(u64::MAX);
        assert!(got >= want && got <= want + want / 4, "{got} {want}");
    }
    let mut spread = std::collections::HashSet::new();
    for _ in 0..50 {
        let mut backoff = Backoff::default();
        let delay = backoff.next_ms(random());
        assert!((2000..=2500).contains(&delay));
        spread.insert(delay);
    }
    assert!(spread.len() > 1);
    let mut backoff = Backoff { fails: u32::MAX };
    assert_eq!(backoff.next_ms(0), 60_000);
    backoff.reset();
    assert_eq!(backoff.next_ms(0), 2000);
    backoff.after_session(Duration::from_secs(5));
    assert_eq!(backoff.next_ms(0), 4000);
    backoff.after_session(Duration::from_secs(STABLE_SECS));
    assert_eq!(backoff.next_ms(0), 2000);
}

#[test]
fn throttle_sends_a_change_in_taken_alone() {
    let mut throttle = Throttle::default();
    let first = Totals::from((50, 4));
    let second = Totals::from((50, 9));
    assert_eq!(throttle.due(0, Some(first)), Some(Message::Damage3(first)));
    assert_eq!(throttle.wait_ms(500, Some(second)), 500);
    assert_eq!(
        throttle.due(1000, Some(second)),
        Some(Message::Damage3(second))
    );
    let big = Totals::from((1, u64::MAX));
    assert_eq!(
        throttle.due(2000, Some(big)),
        Some(Message::Damage3(Totals::from((1, MAX_DAMAGE))))
    );
}

#[test]
fn throttle_sends_changes_at_most_once_a_second() {
    let mut throttle = Throttle::default();
    assert_eq!(throttle.due(0, None), None);
    assert_eq!(throttle.wait_ms(0, None), 1000);
    assert_eq!(throttle.wait_ms(0, Some(dealt(5))), 1);
    assert_eq!(
        throttle.due(0, Some(dealt(5))),
        Some(Message::Damage3(dealt(5)))
    );
    assert_eq!(throttle.due(10, Some(dealt(5))), None);
    assert_eq!(throttle.wait_ms(10, Some(dealt(5))), 1000);
    assert_eq!(throttle.due(300, Some(dealt(9))), None);
    assert_eq!(throttle.wait_ms(300, Some(dealt(9))), 700);
    assert_eq!(throttle.due(999, Some(dealt(12))), None);
    assert_eq!(
        throttle.due(1000, Some(dealt(12))),
        Some(Message::Damage3(dealt(12)))
    );
    assert_eq!(throttle.due(5000, Some(dealt(12))), None);
    assert_eq!(throttle.wait_ms(5000, None), 1);
    assert_eq!(throttle.due(5000, None), Some(Message::End));
    assert_eq!(throttle.due(7000, None), None);
    assert_eq!(throttle.wait_ms(7000, None), 1000);
    assert_eq!(
        throttle.due(7000, Some(dealt(0))),
        Some(Message::Damage3(dealt(0)))
    );
    assert_eq!(throttle.due(7500, None), None);
    assert_eq!(throttle.wait_ms(7500, None), 500);
    assert_eq!(throttle.due(8000, None), Some(Message::End));
    assert_eq!(
        throttle.due(9000, Some(dealt(u64::MAX))),
        Some(Message::Damage3(dealt(MAX_DAMAGE)))
    );
    assert_eq!(throttle.due(20000, Some(dealt(MAX_DAMAGE + 7))), None);
    let mut sent = 0;
    for milliseconds in (0..10_000).step_by(16) {
        if throttle
            .due(30_000 + milliseconds, Some(dealt(milliseconds)))
            .is_some()
        {
            sent += 1;
        }
    }
    assert_eq!(sent, 10);
}

#[test]
fn throttle_flushes_boss_end_immediately_and_supports_dmg2_downgrade() {
    let mut throttle = Throttle::default();
    let live = Totals {
        dealt: 100,
        taken: 10,
        ..Totals::default()
    };
    assert_eq!(throttle.due(1000, Some(live)), Some(Message::Damage3(live)));
    let spectating = Totals {
        flags: proto::FLAG_SPECTATING,
        ..live
    };
    assert_eq!(throttle.due(1100, Some(spectating)), None);
    let bare_dead = Totals {
        flags: proto::FLAG_IS_KILL,
        ..live
    };
    assert_eq!(throttle.wait_ms(1150, Some(bare_dead)), 850);
    assert_eq!(throttle.due(1150, Some(bare_dead)), None);
    let kill = Totals {
        boss_strike: 80,
        boss_non_strike: 20,
        flags: proto::FLAG_HAS_BOSS_TOTALS | proto::FLAG_IS_KILL,
        ..live
    };
    assert_eq!(throttle.wait_ms(1200, Some(kill)), 1);
    assert_eq!(throttle.due(1200, Some(kill)), Some(Message::Damage3(kill)));
    let kill_again = Totals { dealt: 105, ..kill };
    assert_eq!(throttle.wait_ms(1250, Some(kill_again)), 950);
    assert_eq!(throttle.due(1250, Some(kill_again)), None);

    let mut downgraded = Throttle {
        downgrade_dmg2: true,
        ..Throttle::default()
    };
    assert_eq!(downgraded.due(0, Some(live)), Some(Message::Damage(live)));
    let v3_only = Totals {
        max_dealt: 55,
        boss_strike: 80,
        flags: proto::FLAG_HAS_BOSS_TOTALS | proto::FLAG_SPECTATING,
        class_id: 2,
        ..live
    };
    assert_eq!(downgraded.wait_ms(2000, Some(v3_only)), 1000);
    assert_eq!(downgraded.due(2000, Some(v3_only)), None);
    let changed_life = Totals { life: 2, ..v3_only };
    assert_eq!(
        downgraded.due(2000, Some(changed_life)),
        Some(Message::Damage(changed_life))
    );
}

#[test]
fn key_file_is_made_once_and_read_back() {
    let directory = std::env::temp_dir().join(format!("ehud-key-{}", random()));
    let path = directory.join("EclipticaHUD").join("relay.key");
    let made = load_or_make_key(Some(&path), || [7; 32]);
    assert_eq!(made, [7; 32]);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "07".repeat(32));
    let again = load_or_make_key(Some(&path), || panic!("key was regenerated"));
    assert_eq!(again, [7; 32]);
    std::fs::write(&path, "not a key").unwrap();
    assert_eq!(load_or_make_key(Some(&path), || [9; 32]), [9; 32]);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "09".repeat(32));
    assert_eq!(load_or_make_key(None, || [3; 32]), [3; 32]);
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(directory.join("EclipticaHUD")).unwrap();
    std::fs::remove_dir(&directory).unwrap();
}

#[test]
fn key_hex_must_be_exactly_sixty_four_hex_digits() {
    let key: [u8; 32] = std::array::from_fn(|index| crate::numeric::to_u8(index) * 7);
    let hex_text = crate::relay::sha256::hex(&key);
    assert_eq!(key_from_hex(&hex_text), Some(key));
    assert_eq!(
        key_from_hex(&format!("  {}\r\n", hex_text.to_uppercase())),
        Some(key)
    );
    assert_eq!(key_from_hex(&hex_text[..62]), None);
    assert_eq!(key_from_hex(&format!("{hex_text}00")), None);
    assert_eq!(key_from_hex(&format!("+f{}", &hex_text[2..])), None);
    assert_eq!(key_from_hex(&format!("zz{}", &hex_text[2..])), None);
    assert_eq!(key_from_hex(&format!("\u{e9}{}", &hex_text[2..])), None);
    assert_eq!(key_from_hex(""), None);
}

#[test]
fn url_parsing_and_environment_override() {
    let url = Url::parse(DEFAULT_URL).unwrap();
    assert_eq!(
        url,
        Url {
            is_secure: true,
            host: "ecliptica.whyknot.dev".into(),
            port: 443,
            path: "/ws".into()
        }
    );
    let loopback = Url::parse("ws://127.0.0.1:9001/ws").unwrap();
    assert_eq!(
        (loopback.is_secure, loopback.host.as_str(), loopback.port),
        (false, "127.0.0.1", 9001)
    );
    assert_eq!(Url::parse("ws://localhost").unwrap().path, "/");
    assert_eq!(Url::parse("ws://localhost").unwrap().port, 80);
    assert_eq!(Url::parse("ws://[::1]:8080/ws").unwrap().host, "::1");
    assert_eq!(Url::parse("wss://[::1]/ws").unwrap().port, 443);
    for bad in [
        "",
        "http://x/ws",
        "https://ecliptica.whyknot.dev/ws",
        "ws://",
        "ws:///ws",
        "wss://host:0/ws",
        "wss://host:99999/ws",
        "wss://host:abc/ws",
        "wss://ho st/ws",
        "wss://host/w s",
        "ws://[::1/ws",
        "ws://[::1]x/ws",
        "wss://user@host/ws",
        "ws://evil.example/ws",
        "ws://10.0.0.1:9001/ws",
        "ws://localhost.evil.example/ws",
        "ws://[::2]/ws",
    ] {
        assert_eq!(Url::parse(bad), None, "{bad}");
    }
    for local in [
        "ws://localhost:9001/ws",
        "ws://LocalHost/ws",
        "ws://127.0.0.1/ws",
        "ws://127.8.0.1/ws",
        "ws://[::1]:9001/ws",
    ] {
        assert!(!Url::parse(local).unwrap().is_secure, "{local}");
    }
    assert!(Url::parse("wss://evil.example/ws").unwrap().is_secure);
    assert!(Url::parse("wss://10.0.0.1:9001/ws").unwrap().is_secure);
    assert_eq!(url_from(Some("ws://evil.example/ws")), DEFAULT_URL);
    assert_eq!(
        url_from(Some("wss://other.example/ws")),
        "wss://other.example/ws"
    );
    assert_eq!(url_from(None), DEFAULT_URL);
    assert_eq!(url_from(Some("ws://127.0.0.1:1/ws")), "ws://127.0.0.1:1/ws");
    assert_eq!(
        url_from(Some(" ws://127.0.0.1:1/ws\n")),
        "ws://127.0.0.1:1/ws"
    );
    assert_eq!(url_from(Some("http://evil/ws")), DEFAULT_URL);
}

#[test]
fn want_needs_toggle_world_location_and_user_id() {
    let wanted = want(true, Some(LOCATION), Some(USER_ID)).unwrap();
    assert_eq!(
        (wanted.location.as_str(), wanted.user_id.as_str()),
        (LOCATION, USER_ID)
    );
    assert_eq!(wanted.room(), room_hash(LOCATION));
    assert_eq!(wanted.member(), member_hash(LOCATION, USER_ID));
    assert_eq!(want(false, Some(LOCATION), Some(USER_ID)), None);
    assert_eq!(want(true, None, Some(USER_ID)), None);
    assert_eq!(want(true, Some(LOCATION), None), None);
    assert_eq!(want(true, Some("garbage"), Some(USER_ID)), None);
    assert_eq!(want(true, Some(LOCATION), Some("WhyKnot")), None);
}

#[test]
fn hub_queue_is_bounded_and_session_scoped() {
    let hub: &'static Hub = Box::leak(Box::new(Hub::new()));
    let id = hub.set_link(Link::Connected);
    for index in 0..100u64 {
        hub.push_snapshot(
            id,
            Snapshot {
                at: Instant::now(),
                room: [0; 16],
                entries: vec![([1; 8], dealt(index))],
            },
        );
    }
    let polled = hub.poll();
    assert_eq!(polled.link, Link::Connected);
    assert_eq!(polled.snapshots.len(), SNAPSHOT_QUEUE);
    assert_eq!(polled.snapshots.last().unwrap().entries[0].1, dealt(99));
    assert!(hub.poll().snapshots.is_empty());
    hub.push_snapshot(
        id,
        Snapshot {
            at: Instant::now(),
            room: [0; 16],
            entries: vec![([1; 8], dealt(7))],
        },
    );
    let next = hub.set_link(Link::Retrying);
    assert_ne!(next, id);
    let polled = hub.poll();
    assert_eq!((polled.link, polled.session), (Link::Retrying, next));
    assert!(polled.snapshots.is_empty());
    hub.push_snapshot(
        id,
        Snapshot {
            at: Instant::now(),
            room: [0; 16],
            entries: Vec::new(),
        },
    );
    assert!(hub.poll().snapshots.is_empty());
    assert!(hub.shutdown(Duration::from_millis(10)));
}

#[test]
fn fake_server_helpers() {
    assert_eq!(
        crate::relay::sha256::hex(&sha1(b"abc")),
        "a9993e364706816aba3e25717850c26c9cd0d89d"
    );
    let nonce = "dGhlIHNhbXBsZSBub25jZQ==";
    let accept_key = sha1(format!("{nonce}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes());
    assert_eq!(base64(&accept_key), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
}
