use super::*;

#[test]
fn wipe_to_lobby_preserves_end_totals_and_merges_late_peer_lost_snapshot() {
    use crate::relay::proto::FLAG_IS_LOST;

    let (mut app, want) = party_app();
    app.set_history(crate::history::History::in_memory());
    feed(
        &mut app,
        "09:12:50",
        "ECLIPTICA - now in stage: Stage_Forest on phase: 0.7 as class: Spellsword",
    );
    feed(
        &mut app,
        "09:13:00",
        "ECLIPTICA - now fighting boss: Pandora(Clone) on phase: 0.76",
    );
    feed(&mut app, "09:13:05", "Dealing 400 STRIKE damage");
    let start = Instant::now();
    app.party_step(
        start,
        Some(&want),
        Some(poll(
            Link::Connected,
            1,
            vec![party_snapshot(start, &want, &[("usr_a", 900)])],
        )),
    );

    feed(&mut app, "09:13:20", "Dealing 850 STRIKE damage");
    feed(&mut app, "09:13:20", "ECLIPTICA - now in lobby");
    let wipe_at = start + Duration::from_secs(20);
    app.party_step(
        wipe_at,
        Some(&want),
        Some(poll(Link::Connected, 1, Vec::new())),
    );
    let record = app
        .archive
        .database
        .as_ref()
        .unwrap()
        .party_page(0, 0)
        .unwrap();
    assert_eq!(record.outcome, 2);
    let own = record.rows.iter().find(|row| row.is_local_player).unwrap();
    assert_eq!(own.dealt, 1250);
    assert_eq!(own.max_dealt, 850);
    assert_eq!(own.class_id, 4);
    assert_ne!(own.flags & FLAG_IS_LOST, 0);

    let peer_at = wipe_at + Duration::from_millis(500);
    let peer_end = Snapshot {
        at: peer_at,
        room: want.room(),
        entries: vec![(
            member_hash(&want.location, "usr_a"),
            Totals {
                dealt: 1100,
                taken: 200,
                max_dealt: 600,
                flags: FLAG_IS_LOST,
                class_id: 2,
                ..Totals::default()
            },
        )],
    };
    app.party_step(
        peer_at,
        Some(&want),
        Some(poll(Link::Connected, 1, vec![peer_end])),
    );
    let merged = app
        .archive
        .database
        .as_ref()
        .unwrap()
        .party_page(0, 0)
        .unwrap();
    let peer = merged.rows.iter().find(|row| !row.is_local_player).unwrap();
    assert_eq!(peer.dealt, 1100);
    assert_eq!(peer.max_dealt, 600);
    assert_ne!(peer.flags & FLAG_IS_LOST, 0);
}

fn peer_flag_snapshot(at: Instant, want: &Want, dealt: u64, flags: u8) -> Snapshot {
    Snapshot {
        at,
        room: want.room(),
        entries: vec![(
            member_hash(&want.location, "usr_a"),
            Totals {
                dealt,
                flags,
                ..Totals::default()
            },
        )],
    }
}

fn feed_onyx_phase_one(app: &mut App, want: &Want, start: Instant) {
    feed(
        app,
        "09:12:50",
        "ECLIPTICA - now in stage: Stage_Bringer on phase: 0.8 as class: Nekomancer",
    );
    feed(
        app,
        "09:13:00",
        "ECLIPTICA - now fighting boss: OnyxPilot(Clone) on phase: 0.8",
    );
    feed(app, "09:13:05", "Dealing 500 STRIKE damage");
    app.party_step(
        start,
        Some(want),
        Some(poll(
            Link::Connected,
            1,
            vec![party_snapshot(start, want, &[("usr_a", 700)])],
        )),
    );
    feed(
        app,
        "09:13:30",
        "Boss OnyxPilot dead, personal damage dealt: ",
    );
    feed(app, "09:13:30", "STRIKE DMG: 500");
    feed(app, "09:13:30", "NON-STRIKE DMG: 0");
    app.party_step(
        start + Duration::from_secs(30),
        Some(want),
        Some(poll(
            Link::Connected,
            1,
            vec![party_snapshot(
                start + Duration::from_secs(30),
                want,
                &[("usr_a", 700)],
            )],
        )),
    );
}

#[test]
fn onyx_pilot_phase_transition_does_not_save_prematurely_and_dedups_flag_flicker() {
    use crate::relay::proto::{FLAG_IS_KILL, FLAG_SPECTATING};

    let (mut app, want) = party_app();
    app.set_history(crate::history::History::in_memory());
    let start = Instant::now();
    feed_onyx_phase_one(&mut app, &want, start);
    assert_eq!(app.archive.database.as_ref().unwrap().party_count(0), 0);

    feed(
        &mut app,
        "09:13:35",
        "ECLIPTICA - now fighting boss: OnyxPilotPhase2(Clone) on phase: 0.8",
    );
    feed(&mut app, "09:13:40", "Dealing 600 STRIKE damage");
    feed(
        &mut app,
        "09:14:00",
        "Boss OnyxPilotPhase2 dead, personal damage dealt: ",
    );
    feed(&mut app, "09:14:00", "STRIKE DMG: 600");
    feed(&mut app, "09:14:00", "NON-STRIKE DMG: 0");
    let kill_at = start + Duration::from_secs(60);
    app.party_step(
        kill_at,
        Some(&want),
        Some(poll(
            Link::Connected,
            1,
            vec![peer_flag_snapshot(kill_at, &want, 1500, FLAG_IS_KILL)],
        )),
    );
    let first_seq = app
        .archive
        .database
        .as_ref()
        .unwrap()
        .party_saved_after(0, 10);
    assert_eq!(first_seq.len(), 1);
    assert_eq!(first_seq[0].1.outcome, 1);

    let flicker_at = kill_at + Duration::from_secs(1);
    app.party_step(
        flicker_at,
        Some(&want),
        Some(poll(
            Link::Connected,
            1,
            vec![peer_flag_snapshot(flicker_at, &want, 1500, FLAG_SPECTATING)],
        )),
    );
    let after_flicker = app
        .archive
        .database
        .as_ref()
        .unwrap()
        .party_saved_after(first_seq[0].0, 10);
    assert_eq!(after_flicker.len(), 0);
}

#[test]
fn multi_phase_boss_wipe_keeps_live_strike_breakdown() {
    let (mut app, _want) = party_app();
    feed(
        &mut app,
        "09:12:50",
        "ECLIPTICA - now in stage: Stage_Bringer on phase: 0.8 as class: Nekomancer",
    );
    feed(
        &mut app,
        "09:13:00",
        "ECLIPTICA - now fighting boss: OnyxPilot(Clone) on phase: 0.8",
    );
    feed(&mut app, "09:13:05", "Dealing 500 STRIKE damage");
    feed(&mut app, "09:13:06", "Dealing 200 NON-STRIKE damage");
    feed(
        &mut app,
        "09:13:30",
        "Boss OnyxPilot dead, personal damage dealt: ",
    );
    feed(&mut app, "09:13:30", "STRIKE DMG: 500");
    feed(&mut app, "09:13:30", "NON-STRIKE DMG: 200");
    feed(
        &mut app,
        "09:13:35",
        "ECLIPTICA - now fighting boss: OnyxPilotPhase2(Clone) on phase: 0.8",
    );
    feed(&mut app, "09:13:40", "Dealing 600 STRIKE damage");
    feed(&mut app, "09:13:42", "Dealing 300 NON-STRIKE damage");
    app.tick();
    assert_eq!(app.frame_fight_strike(None, None), (1100, 500));

    feed(&mut app, "09:13:50", "ECLIPTICA - now in lobby");
    assert_eq!(app.frame_fight_strike(None, None), (1100, 500));
}
