use super::*;

#[test]
fn a_session_becomes_clean_lines() {
    let mut database = fresh();
    add(&mut database, LOG, SESSION);
    let batch = build(&database, "1.2.3", MAX_TEXT).unwrap();
    let (head, rest) = batch.text.split_once('\n').unwrap();
    let fields: Vec<&str> = head.split('\t').collect();
    assert_eq!(fields.len(), 6);
    assert_eq!(&fields[..2], &["v2", "1.2.3"]);
    assert!(fields[2].len() == 32 && fields[2].bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_eq!(fields[3], "2026-10-23");
    assert_eq!(fields[4], "1792749600");
    assert_eq!(fields[5], utc_offset_at(base()).to_string());
    assert_eq!(masked(rest), WANT);
    for word in ["WhyKnot", "Lena", "usr_", "private", "region"] {
        assert!(!rest.contains(word), "{word}");
    }
    assert_eq!(
        batch.cursors,
        vec![(LOG.to_string(), crate::numeric::to_u64(SESSION.len()))]
    );
}

#[test]
fn other_worlds_only_show_up_as_other() {
    let mut database = fresh();
    let mut messages = vec![
        "User Authenticated: WhyKnot (usr_11111111-2222-3333-4444-555555555555)",
        "[Behaviour] Entering Room: Club Night",
        "[Behaviour] Joining wrld_11111111-5c2a-4c7b-8a0a-0123456789ab:1~public",
        "[Behaviour] OnPlayerJoined WhyKnot (usr_11111111-2222-3333-4444-555555555555)",
        "[Behaviour] OnPlayerJoined Lena (usr_aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee)",
        "damage has been taken: 7, from source: Lena",
        "Tracking boss as defeated in-run.",
        "[Behaviour] OnLeftRoom",
    ];
    messages.extend_from_slice(SESSION);
    messages.extend_from_slice(&[
        "[Behaviour] Entering Room: Home",
        "[Behaviour] Joining wrld_22222222-5c2a-4c7b-8a0a-0123456789ab:2~public",
        "[Behaviour] OnPlayerJoined WhyKnot (usr_11111111-2222-3333-4444-555555555555)",
    ]);
    add(&mut database, LOG, &messages);
    let got = body(&build(&database, "1", MAX_TEXT).unwrap().text);
    let mut want = vec!["log\th\t0".to_string(), "room_enter\tother".to_string()];
    want.extend(tails(WANT).into_iter().skip(1));
    want.push("room_enter\tother".to_string());
    assert_eq!(tails(&got), want);
}

#[test]
fn scrub_drops_names_and_ids() {
    let own_names = ["WhyKnot".to_string()];
    let others = ["Lena".to_string(), "Al".to_string(), "  ".to_string()];
    let mut scrub = Scrub::new(&own_names, &others);
    assert_eq!(scrub.clean("Lena's Fireball"), "P1's Fireball");
    assert_eq!(scrub.clean("WhyKnot hit Lena, Lena!"), "you hit P1, P1!");
    assert_eq!(scrub.clean("Removed player Al"), "Removed player P2");
    assert_eq!(scrub.clean("Al"), "P2");
    assert_eq!(scrub.clean(" Al "), "P2");
    assert_eq!(scrub.clean("Altar"), "Altar");
    assert_eq!(scrub.clean("Lena1 and Malena"), "Lena1 and Malena");
    assert_eq!(scrub.who("Lena"), "P1");
    assert_eq!(scrub.who(" WhyKnot "), "you");
    assert_eq!(scrub.who("Stranger"), "P3");
    assert_eq!(scrub.clean("hit by usr_abc-123 twice"), "hit by usr twice");
    assert_eq!(scrub.clean("a\tb\nc\u{1b}"), "a b c");
    assert_eq!(scrub.clean(&"x".repeat(5000)).len(), MAX_STRING);
    assert_eq!(scrub.clean(&"気".repeat(5000)).chars().count(), MAX_STRING);
}

#[test]
fn names_come_from_the_whole_history() {
    let mut database = fresh();
    add(&mut database, LOG, SESSION);
    database.save_party(&party(
        base(),
        &[
            ("Bea", false, 1, 1),
            ("WhyKnot", true, 1, 1),
            ("Old Me", true, 1, 1),
        ],
    ));
    let (own_names, others) = database.known_names();
    assert_eq!(own_names, vec!["Old Me".to_string(), "WhyKnot".to_string()]);
    assert_eq!(
        others,
        vec!["Al".to_string(), "Bea".to_string(), "Lena".to_string()]
    );
}

#[test]
fn nothing_before_opt_in_is_sent() {
    let mut database = History::in_memory().unwrap();
    add(&mut database, LOG, SESSION);
    database.save_party(&party(base() + 5, &[("Lena", false, 10, 2)]));
    assert!(build(&database, "1.0", MAX_TEXT).is_none());
    database.usage_start();
    assert!(build(&database, "1.0", MAX_TEXT).is_none());
    add(&mut database, LOG, &[ENTER, "Dealing 7 STRIKE damage"]);
    let batch = build(&database, "1.0", MAX_TEXT).unwrap();
    assert_eq!(
        body(&batch.text),
        format!(
            "0\tlog\th\t{}\n0\troom_enter\tEcliptica\n1\tdealt\t7\t1\n",
            SESSION.len()
        )
    );
}

#[test]
fn committed_lines_are_not_sent_again() {
    let mut database = fresh();
    add(&mut database, LOG, SESSION);
    let first = build(&database, "1", MAX_TEXT).unwrap();
    assert!(database.usage_commit(&first.cursors));
    assert!(build(&database, "1", MAX_TEXT).is_none());
    add(
        &mut database,
        LOG,
        &[
            ENTER,
            "Dealing 9 NON-STRIKE damage",
            "damage has been taken: 5, from source: Lena",
        ],
    );
    let next = build(&database, "1", MAX_TEXT).unwrap();
    assert_eq!(
        body(&next.text),
        format!(
            "0\tlog\th\t{}\n0\troom_enter\tEcliptica\n1\tdealt\t9\t0\n1\tdamage_taken\t5\tP1\n",
            SESSION.len()
        )
    );
}

#[test]
fn old_logs_found_later_are_skipped_and_new_ones_sent() {
    let mut database = History::in_memory().unwrap();
    let middle_log = "output_log_2026-10-10_10-00-00.txt";
    add(
        &mut database,
        middle_log,
        &[ENTER, "Dealing 1 STRIKE damage"],
    );
    database.usage_start();
    add(
        &mut database,
        "output_log_2026-10-01_10-00-00.txt",
        &[ENTER, "Dealing 2 STRIKE damage"],
    );
    add(
        &mut database,
        "output_log_2026-10-20_10-00-00.txt",
        &[ENTER, "Dealing 3 STRIKE damage"],
    );
    let batch = build(&database, "1", MAX_TEXT).unwrap();
    assert_eq!(
        body(&batch.text),
        "0\tlog\th\t2\n0\tlog_end\t2\n0\tlog\th\t0\n0\troom_enter\tEcliptica\n1\tdealt\t3\t1\n"
    );
    assert!(database.usage_commit(&batch.cursors));
    assert!(build(&database, "1", MAX_TEXT).is_none());
}

#[test]
fn a_closed_log_ends_its_open_run() {
    let mut database = fresh();
    add(
        &mut database,
        LOG,
        &[
            ENTER,
            "ECLIPTICA - now in stage: Stage_GMBigcity on phase: 0.5 as class: Thaumaturge",
            "ECLIPTICA - now fighting boss: Hakli(Clone) on phase: 0.25",
            "Dealing 40 STRIKE damage",
            "Local controller dead, switching off.",
        ],
    );
    let first = build(&database, "1", MAX_TEXT).unwrap();
    assert!(database.usage_commit(&first.cursors));
    let text = body(&first.text);
    assert!(text.contains("\tboss_fight\tHakli\t0.25\n"), "{text}");
    assert_eq!(text.matches("\tdeath\n").count(), 0);
    assert!(!text.contains("run_end"));
    add(&mut database, LATER, &[ENTER]);
    let next = build(&database, "1", MAX_TEXT).unwrap();
    let text = body(&next.text);
    assert!(text.starts_with("0\tlog\th\t5\n"), "{text}");
    assert!(
        text.contains("\tfight_end\tHakli\t1\tunfinished\t"),
        "{text}"
    );
    assert!(text.contains("\trun_end\tleft\t"), "{text}");
    assert!(text.contains("\tlog_end\t5\n"), "{text}");
    assert!(database.usage_commit(&next.cursors));
    assert!(build(&database, "1", MAX_TEXT).is_none());
}

#[test]
fn players_baseline_is_emitted_once_on_from_gt_zero() {
    let mut database = fresh();
    add(
        &mut database,
        LOG,
        &[
            ENTER,
            "[Behaviour] Joining wrld_4cf01f21-5c2a-4c7b-8a0a-0123456789ab:98765~region(us)",
            "[Behaviour] OnPlayerJoined WhyKnot (usr_11111111-2222-3333-4444-555555555555)",
            "[Behaviour] OnPlayerJoined Lena (usr_aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee)",
            "[Behaviour] OnPlayerJoined Al (usr_ffffffff-bbbb-cccc-dddd-eeeeeeeeeeee)",
        ],
    );
    let first = build(&database, "1", MAX_TEXT).unwrap();
    assert!(database.usage_commit(&first.cursors));
    add(
        &mut database,
        LOG,
        &["Dealing 10 STRIKE damage", "Dealing 20 STRIKE damage"],
    );
    let next = build(&database, "1", MAX_TEXT).unwrap();
    let got = body(&next.text);
    assert_eq!(
        got,
        "0\tlog\th\t5\n0\tdealt\t10\t1\n0\tplayers\t3\n1\tdealt\t20\t1\n"
    );
}

#[test]
fn world_meta_spectator_and_rich_fight_end_pass_v2_limits() {
    let mut database = fresh();
    add(
        &mut database,
        LOG,
        &[
            "User Authenticated: WhyKnot (usr_11111111-2222-3333-4444-555555555555)",
            "ECLIPTICA_META version=54 updated=2026-11-02T22:26:02.207Z label=v0.61",
            ENTER,
            "[Behaviour] Joining wrld_4cf01f21-5c2a-4c7b-8a0a-0123456789ab:98765~region(us)",
            "[Behaviour] OnPlayerJoined WhyKnot (usr_11111111-2222-3333-4444-555555555555)",
            "[Behaviour] OnPlayerJoined Lena (usr_aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee)",
            "ECLIPTICA MASTER Setting SESSION ID to 777",
            "ECLIPTICA successfully loaded SESSION data",
            "ECLIPTICA - now in stage: Stage_GMBigcity on phase: 0.25 as class: Gunmancer",
            "[LocalizationHandler] Key \"e_new_mob\"",
            "[LocalizationHandler] Key \"e_new_mob\"",
            "[LocalizationHandler] Key \"upg_new_card\"",
            "[LocalizationHandler] Key \"upg_new_card\"",
            "ECLIPTICA - now fighting boss: Hakli(Clone) on phase: 0.5",
            "ownership of EnemyController (1) transferred to WhyKnot",
            "Initializing Enemy POOL ID0 as ENEMY ID 1",
            "Initializing Enemy POOL ID1 as ENEMY ID 87",
            "Initializing Enemy POOL ID2 as ENEMY ID 17",
            "[Behaviour] OnPlayerJoined Al (usr_ffffffff-bbbb-cccc-dddd-eeeeeeeeeeee)",
            "specytaty imput",
            "Boss Hakli dead, personal damage dealt: ",
            "STRIKE DMG: 100",
            "NON-STRIKE DMG: 25",
            "ECLIPTICA - now in lobby",
            ENTER,
            "[LocalizationHandler] Key \"e_new_mob\"",
        ],
    );
    let batch = build(&database, "1", MAX_TEXT).unwrap();
    let got = body(&batch.text);
    assert!(
        got.contains("\tworld_meta\t54\t2026-11-02T22:26:02.207Z\tv0.61\n"),
        "{got}"
    );
    assert!(got.contains("\tspectator\n"), "{got}");
    assert_eq!(got.matches("[LocalizationHandler]").count(), 0, "{got}");
    let fight_end = got
        .lines()
        .find(|line| line.contains("\tfight_end\t"))
        .unwrap();
    let fields: Vec<&str> = fight_end.split('\t').collect();
    assert_eq!(fields.len(), 30, "{fight_end}");
    assert_eq!(
        &fields[14..],
        &[
            "0.500000",
            "GMBigcity",
            "1",
            "Gunmancer",
            "2",
            "2",
            "1",
            "1",
            "1",
            "0",
            "54",
            "777",
            "1",
            "5",
            "0",
            "0",
        ]
    );
    for line in batch.text.lines() {
        assert!(
            !line
                .chars()
                .any(|character| character.is_control() && character != '\t'),
            "{line}"
        );
        let line_fields: Vec<&str> = line.split('\t').collect();
        assert!(line_fields.len() <= 32, "{line}");
        for field in line_fields {
            assert!(field.chars().count() <= 4096, "{line}");
        }
    }
    for banned in ["WhyKnot", "Lena", "Al", "usr_"] {
        assert!(!batch.text.contains(banned), "{banned}");
    }
}
