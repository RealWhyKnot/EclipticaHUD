use super::*;

#[test]
fn boss_gating() {
    let mut game_state = GameState::default();
    game_state.feed(&format!(
        "{LINE_PREFIX}ownership of Neko1 transferred to Alice"
    ));
    assert!(game_state.target.is_none());
    game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.1"
    ));
    game_state.feed(&format!(
        "{LINE_PREFIX}ownership of Neko1 transferred to Alice"
    ));
    assert!(game_state.target.is_none());
    game_state.feed(&format!(
        "{LINE_PREFIX}ownership of Kakarot transferred to Alice"
    ));
    assert_eq!(game_state.target.as_deref(), Some("Alice"));
    assert_eq!(game_state.history.len(), 1);
}

#[test]
fn boss_flap_after_kill_ignored() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "10:55:34",
        "ECLIPTICA - now fighting boss: AntKing(Clone) on phase: 0.9562449",
    );
    feed_at(
        &mut game_state,
        "10:58:36",
        "Boss AntKing dead, personal damage dealt: ",
    );
    feed_at(&mut game_state, "10:58:36", "STRIKE DMG: 23681");
    feed_at(&mut game_state, "10:58:36", "NON-STRIKE DMG: 0");
    feed_at(
        &mut game_state,
        "10:58:36",
        "ECLIPTICA - now fighting boss: AntKingPhase2(Clone) on phase: 0.9562449",
    );
    feed_at(
        &mut game_state,
        "10:58:36",
        "ECLIPTICA - now fighting boss: AntKing(Clone) on phase: 0.9562449",
    );
    feed_at(
        &mut game_state,
        "10:58:36",
        "ECLIPTICA - now fighting boss: AntKingPhase2(Clone) on phase: 0.9562449",
    );
    assert_eq!(game_state.boss.as_deref(), Some("AntKingPhase2"));
    let run = &game_state.runs[0];
    assert_eq!(run.fights.len(), 2);
    assert_eq!(run.fights[0].kill, Some((23681, 0)));
    assert_eq!(run.groups(), vec![0..2]);
}

#[test]
fn stray_phase1_before_kill_triple_ignored() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "05:38:15",
        "ECLIPTICA - now fighting boss: Bravera(Clone) on phase: 0.9",
    );
    feed_at(
        &mut game_state,
        "05:42:52",
        "ECLIPTICA - now fighting boss: BraveraPhase2(Clone) on phase: 0.9",
    );
    feed_at(
        &mut game_state,
        "05:42:53",
        "ECLIPTICA - now fighting boss: Bravera(Clone) on phase: 0.9",
    );
    feed_at(
        &mut game_state,
        "05:42:53",
        "Boss Bravera dead, personal damage dealt: ",
    );
    feed_at(&mut game_state, "05:42:53", "STRIKE DMG: 18620");
    feed_at(&mut game_state, "05:42:53", "NON-STRIKE DMG: 0");
    assert_eq!(game_state.boss.as_deref(), Some("BraveraPhase2"));
    let run = &game_state.runs[0];
    assert_eq!(run.fights.len(), 2);
    assert_eq!(run.fights[0].kill, Some((18620, 0)));
    assert_eq!(run.groups(), vec![0..2]);
}

#[test]
fn boss_flap_after_lobby_ignored() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "10:34:13",
        "ECLIPTICA - now in stage: Stage_Bringer on phase: 1 as class: Spellhammer",
    );
    feed_at(
        &mut game_state,
        "10:56:27",
        "ECLIPTICA - now fighting boss: JimBringerPhase3(Clone) on phase: 1",
    );
    feed_at(
        &mut game_state,
        "11:12:46",
        "Boss JimBringerPhase3 dead, personal damage dealt: ",
    );
    feed_at(&mut game_state, "11:12:46", "STRIKE DMG: 21059");
    feed_at(&mut game_state, "11:12:46", "NON-STRIKE DMG: 0");
    feed_at(&mut game_state, "11:12:46", "ECLIPTICA - now in lobby");
    feed_at(
        &mut game_state,
        "11:12:46",
        "ECLIPTICA - now fighting boss: JimBringerPhase3(Clone) on phase: 0",
    );
    assert_eq!(game_state.runs.len(), 1);
    assert!(game_state.boss.is_none());
    assert_eq!(game_state.mode, Mode::Lobby);
}

#[test]
fn boss_without_stage_still_records() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "09:00:00",
        "ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0",
    );
    assert_eq!(game_state.runs.len(), 1);
    assert_eq!(game_state.runs[0].fights[0].name, "Yuki");
}

#[test]
fn boss_fight_resets() {
    let mut game_state = GameState::default();
    game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0.6"
    ));
    game_state.feed(&format!("{LINE_PREFIX}Dealing 100 STRIKE damage"));
    game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.6"
    ));
    assert_eq!(game_state.fight_damage, 0);
    assert_eq!(game_state.boss.as_deref(), Some("Kakarot"));
}

#[test]
fn phase_transition_keeps_live_stats() {
    let mut game_state = GameState::default();
    let start = feed_at(
        &mut game_state,
        "12:21:33",
        "ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0.6",
    );
    feed_at(&mut game_state, "12:21:40", "Dealing 100 STRIKE damage");
    feed_at(
        &mut game_state,
        "12:22:45",
        "ECLIPTICA - now fighting boss: YukiPhase2(Clone) on phase: 0.6",
    );
    feed_at(&mut game_state, "12:22:50", "Dealing 50 STRIKE damage");
    assert_eq!(game_state.fight_damage, 150);
    assert_eq!(game_state.fight_start, start);
    assert_eq!(game_state.boss.as_deref(), Some("YukiPhase2"));
    let run = &game_state.runs[0];
    assert_eq!(run.fights.len(), 2);
    assert_eq!(run.groups(), vec![0..2]);
    assert_eq!(run.fights[0].damage, 100);
    assert_eq!(run.fights[1].damage, 50);
}

#[test]
fn jimbringer_three_phase_ordering() {
    let mut game_state = GameState::default();
    let start = feed_at(
        &mut game_state,
        "10:34:45",
        "ECLIPTICA - now fighting boss: JimBringer(Clone) on phase: 1",
    );
    feed_at(&mut game_state, "10:40:00", "Dealing 500 STRIKE damage");
    feed_at(
        &mut game_state,
        "10:46:56",
        "Boss JimBringer dead, personal damage dealt: ",
    );
    feed_at(&mut game_state, "10:46:56", "STRIKE DMG: 1000");
    feed_at(&mut game_state, "10:46:56", "NON-STRIKE DMG: 0");
    feed_at(
        &mut game_state,
        "10:46:57",
        "ECLIPTICA - now fighting boss: JimBringerPhase2(Clone) on phase: 1",
    );
    feed_at(
        &mut game_state,
        "10:46:57",
        "ECLIPTICA - now fighting boss: JimBringerPhase2(Clone) on phase: 1",
    );
    feed_at(&mut game_state, "10:50:00", "Dealing 700 STRIKE damage");
    feed_at(
        &mut game_state,
        "10:56:27",
        "ECLIPTICA - now fighting boss: JimBringerPhase3(Clone) on phase: 1",
    );
    feed_at(
        &mut game_state,
        "10:56:27",
        "Boss JimBringerPhase2 dead, personal damage dealt: ",
    );
    feed_at(&mut game_state, "10:56:27", "STRIKE DMG: 2000");
    feed_at(&mut game_state, "10:56:27", "NON-STRIKE DMG: 0");
    feed_at(&mut game_state, "10:57:00", "Dealing 300 STRIKE damage");
    assert_eq!(game_state.boss.as_deref(), Some("JimBringerPhase3"));
    assert_eq!(game_state.fight_damage, 1500);
    assert_eq!(game_state.fight_start, start);
    let run = &game_state.runs[0];
    assert_eq!(run.fights.len(), 3);
    assert_eq!(run.groups(), vec![0..3]);
    assert_eq!(run.fights[0].kill, Some((1000, 0)));
    assert_eq!(run.fights[1].kill, Some((2000, 0)));
    assert_eq!(run.fights[2].kill, None);
    assert_eq!(run.fights[1].damage, 700);
    assert_eq!(run.fights[2].damage, 300);
}

#[test]
fn boss_line_in_intermission_is_ignored() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:01", HALL);
    feed_at(
        &mut game_state,
        "09:12:00",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0",
    );
    kill_at(&mut game_state, "09:15:00", "Nan", 500);
    feed_at(
        &mut game_state,
        "09:15:30",
        "ECLIPTICA - now in intermission",
    );
    feed_at(
        &mut game_state,
        "09:15:33",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0",
    );
    assert!(game_state.boss.is_none());
    assert_eq!(game_state.runs[0].fights.len(), 1);
}

#[test]
fn intermission_closes_the_fight() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:01", HALL);
    feed_at(
        &mut game_state,
        "09:12:00",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0",
    );
    let timestamp = feed_at(
        &mut game_state,
        "09:12:30",
        "ECLIPTICA - now in intermission",
    );
    assert_eq!(game_state.runs[0].fights[0].end_timestamp, Some(timestamp));
}

#[test]
fn rich_boss_context_spectator_and_rejoin_signals() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "09:09:50",
        "[Behaviour] Entering Room: Ecliptica - Demo Playtest",
    );
    feed_at(
        &mut game_state,
        "09:09:51",
        "[Behaviour] Joining wrld_0fb88df3-2057-4c2f-8e06-e948864378fd:12345~region(us)",
    );
    feed_at(
        &mut game_state,
        "09:09:52",
        "[Behaviour] OnPlayerJoined Alice (usr_a)",
    );
    feed_at(
        &mut game_state,
        "09:09:53",
        "[Behaviour] OnPlayerJoined Bob (usr_b)",
    );
    feed_at(
        &mut game_state,
        "09:09:54",
        "ECLIPTICA MASTER Setting SESSION ID to 888",
    );
    feed_at(
        &mut game_state,
        "09:09:55",
        "ECLIPTICA successfully loaded SESSION data",
    );
    feed_at(&mut game_state, "09:10:00", HALL);
    feed_at(
        &mut game_state,
        "09:10:05",
        "[Behaviour] OnPlayerJoined Cara (usr_c)",
    );
    feed_at(
        &mut game_state,
        "09:10:10",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0.45",
    );
    assert!((game_state.progress - 0.45).abs() < 1e-6);
    feed_at(&mut game_state, "09:10:11", "specytaty imput");
    assert!(game_state.is_spectating);
    feed_at(
        &mut game_state,
        "09:10:12",
        "ownership of EnemyController_01 transferred to Alice",
    );
    feed_at(
        &mut game_state,
        "09:10:13",
        "ownership of Nan transferred to Bob",
    );
    feed_at(
        &mut game_state,
        "09:10:14",
        "Initializing Enemy POOL ID0 as ENEMY ID 12",
    );
    feed_at(
        &mut game_state,
        "09:10:15",
        "Initializing Enemy POOL ID1 as ENEMY ID 87",
    );
    feed_at(
        &mut game_state,
        "09:10:16",
        "Initializing Enemy POOL ID2 as ENEMY ID 90",
    );
    feed_at(
        &mut game_state,
        "09:10:17",
        "Initializing Enemy POOL ID3 as ENEMY ID 42",
    );
    feed_at(
        &mut game_state,
        "09:10:18",
        "[Behaviour] OnPlayerJoined Dave (usr_d)",
    );
    feed_at(
        &mut game_state,
        "09:10:19",
        "[Behaviour] OnPlayerLeft Bob (usr_b)",
    );

    let fight = &game_state.runs[0].fights[0];
    assert_eq!(fight.progress, Some(0.45));
    assert_eq!(fight.stage_name, "Hall of Beginnings");
    assert_eq!(fight.stage_index, 1);
    assert_eq!(fight.class, "Spellhammer");
    assert_eq!(fight.stage_roster, 2);
    assert_eq!(fight.fight_roster, 3);
    assert_eq!(fight.active_owners, 2);
    assert_eq!(fight.adds_spawned, 1);
    assert_eq!(fight.joins_during, 1);
    assert_eq!(fight.leaves_during, 1);
    assert_eq!(fight.session_id, Some(888));
    assert!(fight.join.was_rejoin);
}

#[test]
fn spectator_clears_on_stage_intermission_lobby_and_room_change() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:11:00", "specytaty imput");
    assert!(game_state.is_spectating);
    feed_at(&mut game_state, "09:11:01", HALL);
    assert!(!game_state.is_spectating);
    feed_at(&mut game_state, "09:11:02", "new specatator");
    assert!(game_state.is_spectating);
    feed_at(
        &mut game_state,
        "09:11:03",
        "ECLIPTICA - now in intermission",
    );
    assert!(!game_state.is_spectating);
    feed_at(&mut game_state, "09:11:04", "new specatator");
    assert!(game_state.is_spectating);
    feed_at(&mut game_state, "09:11:05", LOBBY);
    assert!(!game_state.is_spectating);
    feed_at(&mut game_state, "09:11:06", "specytaty imput");
    assert!(game_state.is_spectating);
    feed_at(&mut game_state, "09:11:07", "[Behaviour] OnLeftRoom");
    assert!(!game_state.is_spectating);
}

#[test]
fn mid_run_boss_without_stage_updates_progress_and_marks_late_join() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "09:12:00",
        "ECLIPTICA - now fighting boss: ObisidusPhase2(Clone) on phase: 0.72",
    );
    assert!((game_state.progress - 0.72).abs() < 1e-6);
    assert!(!game_state.runs[0].was_rejoin);
    assert!(!game_state.runs[0].fights[0].join.was_rejoin);
    assert!(game_state.runs[0].fights[0].join.late_join);
    assert_eq!(game_state.runs[0].fights[0].stage_index, 0);
}

#[test]
fn max_dealt_tracks_biggest_hit_dealt_across_phases_and_freezes_roster() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "09:10:00",
        "[Behaviour] OnPlayerJoined Alice (usr_a)",
    );
    feed_at(
        &mut game_state,
        "09:10:01",
        "[Behaviour] OnPlayerJoined Bob (usr_b)",
    );
    feed_at(&mut game_state, "09:10:02", HALL);
    feed_at(
        &mut game_state,
        "09:11:00",
        "ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0.5",
    );
    feed_at(&mut game_state, "09:11:01", "Dealing 450 STRIKE damage");
    feed_at(
        &mut game_state,
        "09:11:02",
        "damage has been taken: 900, from source: (Yuki) slam",
    );
    feed_at(
        &mut game_state,
        "09:11:03",
        "[Behaviour] OnPlayerJoined Cara (usr_c)",
    );
    feed_at(
        &mut game_state,
        "09:11:04",
        "ECLIPTICA - now fighting boss: YukiPhase2(Clone) on phase: 0.5",
    );
    feed_at(&mut game_state, "09:11:05", "Dealing 300 NON-STRIKE damage");
    assert_eq!(game_state.fight_max_dealt, 450);
    assert_eq!(game_state.fight_max_hit, 900);
    assert_eq!(game_state.runs[0].fights[0].max_dealt, 450);
    assert_eq!(game_state.runs[0].fights[1].max_dealt, 300);
    assert_eq!(game_state.runs[0].fights[0].fight_roster, 2);
    assert_eq!(game_state.runs[0].fights[1].fight_roster, 2);
    assert_eq!(game_state.runs[0].last_group_max_dealt(), 450);
    assert!(!game_state.runs[0].fights[0].join.late_join);
    assert!(!game_state.runs[0].fights[1].join.late_join);
    let big = u64::from(u32::MAX) + 500;
    feed_at(
        &mut game_state,
        "09:11:06",
        &format!("Dealing {big} STRIKE damage"),
    );
    assert_eq!(game_state.fight_max_dealt, u32::MAX);
    feed_at(
        &mut game_state,
        "09:12:00",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0.5",
    );
    assert_eq!(game_state.fight_max_dealt, 0);
}

#[test]
fn live_fight_strike_and_non_strike_damage_track_across_phases_and_reset() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:00", HALL);
    feed_at(
        &mut game_state,
        "09:11:00",
        "ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4",
    );
    feed_at(&mut game_state, "09:11:01", "Dealing 400 STRIKE damage");
    feed_at(&mut game_state, "09:11:02", "Dealing 150 NON-STRIKE damage");
    assert_eq!(game_state.fight_strike, 400);
    assert_eq!(game_state.fight_non_strike, 150);
    assert_eq!(
        game_state.fight_strike + game_state.fight_non_strike,
        game_state.fight_damage
    );

    feed_at(
        &mut game_state,
        "09:11:10",
        "ECLIPTICA - now fighting boss: CorusPhase2(Clone) on phase: 0.4",
    );
    feed_at(&mut game_state, "09:11:11", "Dealing 250 STRIKE damage");
    feed_at(&mut game_state, "09:11:12", "Dealing 50 NON-STRIKE damage");
    assert_eq!(game_state.fight_strike, 650);
    assert_eq!(game_state.fight_non_strike, 200);
    assert_eq!(game_state.fight_damage, 850);

    feed_at(
        &mut game_state,
        "09:11:30",
        "Boss CorusPhase2 dead, personal damage dealt: ",
    );
    feed_at(&mut game_state, "09:11:30", "STRIKE DMG: 600");
    feed_at(&mut game_state, "09:11:30", "NON-STRIKE DMG: 180");
    assert_eq!(game_state.fight_strike, 650);
    assert_eq!(game_state.fight_non_strike, 200);

    feed_at(
        &mut game_state,
        "09:12:00",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0.5",
    );
    assert_eq!(game_state.fight_strike, 0);
    assert_eq!(game_state.fight_non_strike, 0);
}

#[test]
fn gilgamesh_phase_three_death_heartbeats_duplicate_invalid_and_ending_fade() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "18:00:00",
        "ECLIPTICA - now in stage: Stage_Gilgamesh on phase: 1.0 as class: Spellhammer",
    );
    feed_at(
        &mut game_state,
        "18:01:00",
        "ECLIPTICA - now fighting boss: GilgameshPhase3(Clone) on phase: 1.0",
    );
    let death_start = feed_at(&mut game_state, "18:10:00", "fading out music 1");
    feed_at(
        &mut game_state,
        "18:10:00",
        "[VRCVrIkController] [IK Debug Log] Immobile status changed to: True",
    );
    for step in 1u64..=21 {
        let secs = step * 3;
        let clock = format!("18:{:02}:{:02}", 10 + secs / 60, secs % 60);
        feed_at(&mut game_state, &clock, "fading out music 4");
        assert!(game_state.is_boss_death_cutscene());
    }
    feed_at(&mut game_state, "18:11:10", "fading out music 6");
    assert!(game_state.is_boss_death_cutscene_at(death_start + 76));

    feed_at(
        &mut game_state,
        "18:11:16",
        "Boss GilgameshPhase3(Clone) dead, personal damage dealt: ",
    );
    feed_at(&mut game_state, "18:11:16", "STRIKE DMG: 42000");
    feed_at(&mut game_state, "18:11:16", "NON-STRIKE DMG: 500");
    assert!(!game_state.is_boss_death_cutscene());
    assert!(game_state.boss.is_none());

    feed_at(
        &mut game_state,
        "18:11:17",
        "Boss GilgameshPhase3 INVALID! REINITIALIZING!! dead, personal damage dealt: ",
    );
    feed_at(&mut game_state, "18:11:17", "STRIKE DMG: 0");
    feed_at(&mut game_state, "18:11:17", "NON-STRIKE DMG: 0");
    assert_eq!(
        game_state.last_kill.as_ref().map(|kill| (
            kill.boss.as_str(),
            kill.strike,
            kill.non_strike
        )),
        Some(("GilgameshPhase3", 42000, 500))
    );

    let ending_fade = feed_at(&mut game_state, "18:11:20", "fading out music 5");
    assert!(game_state.is_ending_fading_out_at(ending_fade));
    assert!(game_state.is_ending_fading_out_at(ending_fade + 15));
    assert!(!game_state.is_ending_fading_out_at(ending_fade + 16));

    feed_at(&mut game_state, "18:11:27", LOBBY);
    assert!(!game_state.is_ending_fading_out_at(ending_fade + 7));
}
