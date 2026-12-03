use super::*;

const KEY: &str = "aa00000000000000000000000000000000000000000000000000000000000001";

fn header() -> Header {
    Header {
        name: "Bear Hands".into(),
        party: 3,
        room: "0123456789abcdef0123456789abcdef".into(),
        should_share_name: true,
    }
}

fn lines(messages: &[&str]) -> Vec<(u64, String)> {
    messages
        .iter()
        .enumerate()
        .map(|(index, message)| {
            (
                1_790_000_000 + crate::numeric::to_u64(index),
                message.to_string(),
            )
        })
        .collect()
}

#[test]
fn streams_only_fight_lines() {
    for message in [
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0.25",
        "Dealing 120 STRIKE damage",
        "damage has been taken: 50, from source: attack_Spit",
        "Boss Nan dead, personal damage dealt: ",
        "STRIKE DMG: 5900",
        "NON-STRIKE DMG: 1180",
        "Initializing Enemy POOL ID0 as ENEMY ID 37",
        "Retiring Enemy POOL ID0",
        "Local controller dead, switching off.",
        "[Behaviour] OnLeftRoom",
        "VRCApplication: HandleApplicationQuit at 12",
    ] {
        assert!(is_streamed(message), "{message}");
    }
    for message in [
        "[Behaviour] OnPlayerJoined Bear Hands (usr_1234)",
        "[Behaviour] Joining wrld_abc:123~private(usr_1)",
        "ownership of Thing transferred to Bear Hands",
        "[Behaviour] No targets to encode on Bear Hands",
        "User Authenticated: Bear Hands (usr_1)",
        "Removed player Bear Hands",
    ] {
        assert!(!is_streamed(message), "{message}");
    }
}

#[test]
fn body_has_header_labels_and_lines() {
    let log_lines = lines(&[
        "ECLIPTICA - now fighting boss: FlyLord(Clone) on phase: 0.25",
        "Dealing 5 STRIKE damage",
        "ECLIPTICA - now fighting boss: FlyLordPhase2(Clone) on phase: 0.25",
    ]);
    let body_text = body(
        KEY,
        "00112233aabbccdd",
        7,
        1_790_000_003_250,
        &header(),
        &log_lines,
    );
    let want = format!(
        "eboard 2\nkey {KEY}\nname Bear Hands\nstream 00112233aabbccdd\nseq 7\nnow 1790000003250\nparty 3\nroom 0123456789abcdef0123456789abcdef\nshare name\nlabel FlyLord\tBeelzebub\n1790000000\tECLIPTICA - now fighting boss: FlyLord(Clone) on phase: 0.25\n1790000001\tDealing 5 STRIKE damage\n1790000002\tECLIPTICA - now fighting boss: FlyLordPhase2(Clone) on phase: 0.25\n"
    );
    assert_eq!(body_text, want);
}

#[test]
fn the_name_is_shared_only_when_asked() {
    let log_lines = lines(&["Dealing 5 STRIKE damage"]);
    let shared = body(KEY, "00112233aabbccdd", 0, 1, &header(), &log_lines);
    assert_eq!(
        shared
            .lines()
            .filter(|log_lines| *log_lines == "share name")
            .count(),
        1
    );
    let quiet = Header {
        should_share_name: false,
        ..header()
    };
    let body_text = body(KEY, "00112233aabbccdd", 0, 1, &quiet, &log_lines);
    assert!(!body_text.contains("share name"), "{body_text}");
    assert_eq!(body_text, shared.replace("share name\n", ""));
}

#[test]
fn unknown_bosses_still_get_a_label() {
    assert_eq!(
        label("ECLIPTICA - now fighting boss: BrandNewThing(Clone) on phase: 1"),
        Some(("BrandNewThing".into(), "Brand New Thing".into()))
    );
    assert_eq!(
        label("ECLIPTICA - now fighting boss: OnyxPilotPhase2(Clone) on phase: 1"),
        Some(("OnyxPilot".into(), "Onyx Pilot".into()))
    );
    let long = "AbCd".repeat(10);
    let (base, shown) = label(&format!(
        "ECLIPTICA - now fighting boss: {long}(Clone) on phase: 1"
    ))
    .unwrap();
    assert_eq!(base, long);
    assert_eq!(shown, "Ab Cd Ab Cd Ab Cd Ab Cd Ab Cd Ab Cd Ab C");
    assert_eq!(label("Dealing 5 STRIKE damage"), None);
}

#[test]
fn oversized_text_is_trimmed() {
    let custom_header = Header {
        name: "x".repeat(500),
        ..header()
    };
    let long = format!("Dealing {} STRIKE damage", "9".repeat(5000));
    let body_text = body(
        KEY,
        "00112233aabbccdd",
        0,
        1,
        &custom_header,
        &[(1, clean(&long))],
    );
    let name = body_text.lines().nth(2).unwrap();
    assert_eq!(name.chars().count(), "name ".len() + MAX_TEXT);
    assert!(
        body_text
            .lines()
            .all(|line| line.chars().count() <= MAX_MESSAGE + 12)
    );
    assert_eq!(
        clean("Dealing 5\u{7} STRIKE damage \r"),
        "Dealing 5  STRIKE damage"
    );
}

#[test]
fn old_lines_are_not_sent() {
    assert!(is_fresh(1000, 1060));
    assert!(!is_fresh(1000, 1061));
}

#[test]
fn chunks_once_a_second_with_rising_sequence() {
    let mut outbox = Outbox::default();
    let start = Instant::now();
    outbox.push(lines(&["Dealing 1 STRIKE damage"]));
    outbox.flush(KEY, header, 1, start);
    outbox.push(lines(&["Dealing 2 STRIKE damage"]));
    outbox.flush(KEY, header, 2, start + Duration::from_millis(400));
    assert_eq!(outbox.queue.len(), 1);
    outbox.flush(KEY, header, 3, start + Duration::from_millis(1000));
    assert_eq!(outbox.queue.len(), 2);
    assert!(outbox.queue[0].contains("\nseq 0\n"));
    assert!(outbox.queue[1].contains("\nseq 1\n"));
    assert!(outbox.queue[1].contains("Dealing 2"));
    outbox.flush(KEY, header, 4, start + Duration::from_secs(5));
    assert_eq!(outbox.queue.len(), 2);
}

#[test]
fn big_bursts_split_into_several_chunks() {
    let mut outbox = Outbox::default();
    outbox.push(
        (0..crate::numeric::to_u64(MAX_LINES) + 5)
            .map(|index| (index, "Dealing 1 STRIKE damage".to_string())),
    );
    outbox.flush(KEY, header, 1, Instant::now());
    assert_eq!(outbox.queue.len(), 2);
    assert_eq!(
        outbox.queue[1]
            .lines()
            .filter(|line| line.contains("Dealing"))
            .count(),
        5
    );
}

#[test]
fn wide_lines_split_by_size() {
    let mut outbox = Outbox::default();
    let wide = clean(&"Ω".repeat(MAX_MESSAGE + 50));
    outbox.push((0..1000).map(|index| (index, wide.clone())));
    outbox.flush(KEY, header, 1, Instant::now());
    assert!(outbox.queue.len() >= 10);
    assert!(outbox.queue.iter().all(|batch| batch.len() <= 256 * 1024));
    assert_eq!(
        outbox
            .queue
            .iter()
            .map(|batch| batch.lines().filter(|line| line.contains('Ω')).count())
            .sum::<usize>(),
        1000
    );
}

#[test]
fn header_is_built_only_when_a_chunk_is_due() {
    let mut outbox = Outbox::default();
    let start = Instant::now();
    let mut built = 0;
    outbox.flush(
        KEY,
        || {
            built += 1;
            header()
        },
        1,
        start,
    );
    outbox.push(lines(&["Dealing 1 STRIKE damage"]));
    outbox.flush(
        KEY,
        || {
            built += 1;
            header()
        },
        1,
        start,
    );
    outbox.push(lines(&["Dealing 2 STRIKE damage"]));
    outbox.flush(
        KEY,
        || {
            built += 1;
            header()
        },
        2,
        start + Duration::from_millis(300),
    );
    assert_eq!(built, 1);
}

#[test]
fn no_name_means_nothing_is_sent() {
    let mut outbox = Outbox::default();
    outbox.push(lines(&["Dealing 1 STRIKE damage"]));
    let custom_header = Header {
        name: String::new(),
        ..header()
    };
    outbox.flush(KEY, || custom_header, 1, Instant::now());
    assert!(outbox.queue.is_empty());
    assert_eq!(outbox.lines.len(), 0);
}

#[test]
fn failed_sends_retry_the_same_chunk_with_backoff() {
    let mut outbox = Outbox::default();
    outbox.push(lines(&["Dealing 1 STRIKE damage"]));
    outbox.flush(KEY, header, 1, Instant::now());
    let Some(Job::Send(first)) = outbox.job(true) else {
        panic!("no job")
    };
    let waits: Vec<_> = (0..5)
        .map(|_| outbox.done(&Job::Send(first.clone()), Reply::Retry))
        .collect();
    assert_eq!(
        waits
            .iter()
            .map(|wait| wait.1.unwrap().as_secs())
            .collect::<Vec<_>>(),
        vec![1, 2, 4, 8, 8]
    );
    assert!(waits.iter().all(|wait| wait.0 == FAILING));
    let Some(Job::Send(again)) = outbox.job(true) else {
        panic!("no job")
    };
    assert_eq!(again, first);
    assert_eq!(outbox.done(&Job::Send(again), Reply::Done), (OK, None));
    assert!(outbox.job(true).is_none());
}

#[test]
fn taken_name_is_reported() {
    let mut outbox = Outbox::default();
    outbox.push(lines(&["Dealing 1 STRIKE damage"]));
    outbox.flush(KEY, header, 1, Instant::now());
    let job = outbox.job(true).unwrap();
    assert_eq!(outbox.done(&job, reply(Some(409))), (TAKEN, None));
    assert!(outbox.job(true).is_none());
}

#[test]
fn long_outage_starts_a_new_stream() {
    let mut outbox = Outbox::default();
    let first = outbox.stream.clone();
    let start = Instant::now();
    for index in 0..=crate::numeric::to_u64(MAX_QUEUE) {
        outbox.push(lines(&["Dealing 1 STRIKE damage"]));
        outbox.flush(KEY, header, index, start + Duration::from_secs(index));
    }
    assert!(outbox.queue.is_empty());
    assert_ne!(outbox.stream, first);
    assert_eq!(outbox.sequence, 0);
}

#[test]
fn forget_wins_and_clears_the_queue() {
    let mut outbox = Outbox::default();
    outbox.push(lines(&["Dealing 1 STRIKE damage"]));
    outbox.flush(KEY, header, 1, Instant::now());
    outbox.forget();
    assert!(matches!(outbox.job(false), Some(Job::Forget)));
    assert!(outbox.queue.is_empty());
    outbox.done(&Job::Forget, Reply::Done);
    assert!(outbox.job(false).is_none());
    assert_eq!(forget_body(KEY), format!("eboard 2\nkey {KEY}\nforget\n"));
}

#[test]
fn replies_map_to_outcomes() {
    assert_eq!(reply(Some(204)), Reply::Done);
    assert_eq!(reply(Some(409)), Reply::Taken);
    assert_eq!(reply(Some(400)), Reply::Refused);
    assert_eq!(reply(Some(413)), Reply::Refused);
    assert_eq!(reply(Some(503)), Reply::Retry);
    assert_eq!(reply(None), Reply::Retry);
}

#[test]
fn keys_and_stream_ids_are_random_hex() {
    let key = new_key();
    assert!(is_valid_key(&key));
    assert_ne!(key, new_key());
    let hex = random_hex(8);
    assert_eq!(hex.len(), 16);
    assert!(hex.bytes().all(|byte| byte.is_ascii_hexdigit()));
}
