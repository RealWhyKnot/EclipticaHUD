use super::*;

#[test]
fn run_lifecycle() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "08:18:01",
        "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Spellhammer",
    );
    assert_eq!(game_state.runs.len(), 1);
    assert!(game_state.runs[0].end_timestamp.is_none());
    feed_at(
        &mut game_state,
        "08:19:54",
        "ECLIPTICA - now fighting boss: DarkMouth(Clone) on phase: 0",
    );
    feed_at(&mut game_state, "08:19:55", "Dealing 100 STRIKE damage");
    feed_at(
        &mut game_state,
        "08:20:10",
        "Boss DarkMouth dead, personal damage dealt: ",
    );
    feed_at(&mut game_state, "08:20:10", "STRIKE DMG: 4100");
    feed_at(&mut game_state, "08:20:10", "NON-STRIKE DMG: 55");
    feed_at(&mut game_state, "08:20:49", "ECLIPTICA - now in lobby");
    let run = &game_state.runs[0];
    assert_eq!(run.end, Some(RunEnd::Lobby));
    assert!(
        run.fights
            .last()
            .as_ref()
            .is_none_or(|fight| !fight.is_lost)
    );
    assert_eq!(run.stage, "Hall of Beginnings");
    assert_eq!(run.class, "Spellhammer");
    assert_eq!(run.fights.len(), 1);
    let fight = &run.fights[0];
    assert_eq!(fight.damage, 100);
    assert_eq!(fight.kill, Some((4100, 55)));
    assert!(fight.end_timestamp.is_some());
    feed_at(
        &mut game_state,
        "08:21:25",
        "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Nekomancer",
    );
    assert_eq!(game_state.runs.len(), 2);
    assert_eq!(game_state.runs[1].class, "Nekomancer");
}

#[test]
fn room_left_ends_run() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "08:29:14",
        "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Twinmage",
    );
    feed_at(
        &mut game_state,
        "08:30:00",
        "ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0",
    );
    feed_at(&mut game_state, "08:30:52", "[Behaviour] OnLeftRoom");
    assert_eq!(game_state.mode, Mode::Idle);
    assert!(game_state.boss.is_none());
    let run = &game_state.runs[0];
    assert!(run.end_timestamp.is_some());
    assert!(run.fights[0].end_timestamp.is_some());
    assert_eq!(run.fights[0].kill, None);
}

#[test]
fn rotation_ends_run() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "08:29:14",
        "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Twinmage",
    );
    feed_at(
        &mut game_state,
        "08:29:20",
        "damage has been taken: 5, from source: x",
    );
    let last = game_state.feed(
        "2026.09.08 08:30:00 Debug      -  ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0",
    ).unwrap();
    game_state.log_rotated();
    assert_eq!(game_state.mode, Mode::Idle);
    assert!(game_state.boss.is_none());
    assert!(game_state.taken.is_empty());
    let run = &game_state.runs[0];
    assert_eq!(run.end_timestamp, Some(last));
    assert_eq!(run.fights[0].end_timestamp, Some(last));
}

#[test]
fn location_follows_room_lines() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "03:59:35",
        "[Behaviour] Joining wrld_0fb88df3-2057-4c2f-8e06-e948864378fd:87887~hidden(usr_4e64b21b-fbd0-4c12-8b55-c8c500b517b1)~region(use)",
    );
    assert!(
        game_state
            .location
            .as_deref()
            .is_some_and(|location| location.ends_with("~region(use)"))
    );
    feed_at(&mut game_state, "04:40:00", "[Behaviour] OnLeftRoom");
    assert_eq!(game_state.location, None);
}

#[test]
fn end_run_clears_live_state() {
    let mut game_state = GameState::default();
    spawn_level(&mut game_state, "04:00:01", HALL);
    feed_at(&mut game_state, "04:00:20", SAVE);
    feed_at(
        &mut game_state,
        "04:05:00",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0",
    );
    feed_at(
        &mut game_state,
        "04:05:01",
        "ownership of Nan transferred to Alice",
    );
    feed_at(&mut game_state, "04:05:02", "Dealing 100 STRIKE damage");
    feed_at(
        &mut game_state,
        "04:05:03",
        "damage has been taken: 40, from source: (Nan) slam",
    );
    feed_at(&mut game_state, "04:05:04", DEAD);
    kill_at(&mut game_state, "04:08:00", "Nan", 1000);
    assert!(game_state.last_kill.is_some());
    feed_at(&mut game_state, "04:08:30", LOBBY);
    assert_eq!(game_state.mode, Mode::Lobby);
    assert!(game_state.boss.is_none() && game_state.target.is_none());
    assert_eq!(game_state.fight_damage, 0);
    assert_eq!(game_state.fight_taken, 0);
    assert_eq!(game_state.fight_hits, 0);
    assert_eq!(game_state.fight_max_hit, 0);
    assert_eq!(game_state.fight_max_dealt, 0);
    assert_eq!(game_state.fight_attacks.len(), 0);
    assert!(
        game_state.taken.is_empty()
            && game_state.history.is_empty()
            && game_state.deaths_log.is_empty()
    );
    assert!(game_state.stage.is_empty() && game_state.class.is_empty());
    assert_eq!(game_state.progress, 0.0);
    assert!(game_state.stage_number.is_none());
    assert_eq!(game_state.level_tokens.len(), 0);
    assert_eq!(game_state.tokens_got, 0);
    assert!(!game_state.is_dead(game_state.last_timestamp));
    assert_eq!(game_state.rolling_dps(game_state.last_timestamp), 0);
    let run = &game_state.runs[0];
    assert_eq!(run.hits.len(), 1);
    assert_eq!(run.targets.len(), 1);
    assert_eq!(run.death_log.len(), 0);
    assert_eq!(run.stage_number, Some(1));
    feed_at(
        &mut game_state,
        "04:09:00",
        "ownership of Nan transferred to Bob",
    );
    assert!(game_state.target.is_none());
    assert!(game_state.history.is_empty());
}

#[test]
fn other_world_and_quit_end_the_run() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "13:24:21",
        "[Behaviour] Entering Room: Ecliptica - Demo Playtest",
    );
    assert!(game_state.is_in_ecliptica());
    feed_at(&mut game_state, "13:25:04", HALL);
    feed_at(&mut game_state, "13:26:04", "[Behaviour] OnLeftRoom");
    assert!(!game_state.is_in_ecliptica());
    assert!(game_state.runs[0].end_timestamp.is_some());
    assert_eq!(game_state.runs[0].end, Some(RunEnd::Left));
    feed_at(
        &mut game_state,
        "13:26:05",
        "[Behaviour] Entering Room: Sky Dream",
    );
    assert!(!game_state.is_in_ecliptica());
    assert_eq!(game_state.mode, Mode::Idle);
    feed_at(
        &mut game_state,
        "13:30:00",
        "[Behaviour] Entering Room: Ecliptica - Demo Playtest",
    );
    feed_at(&mut game_state, "13:31:00", HALL);
    feed_at(
        &mut game_state,
        "13:31:10",
        "[Behaviour] Entering Room: Sky Dream",
    );
    assert_eq!(game_state.runs.len(), 2);
    assert!(game_state.runs[1].end_timestamp.is_some());
    assert_eq!(game_state.mode, Mode::Idle);
    feed_at(
        &mut game_state,
        "13:40:00",
        "[Behaviour] Entering Room: Ecliptica - Demo Playtest",
    );
    feed_at(&mut game_state, "13:41:00", HALL);
    feed_at(
        &mut game_state,
        "13:42:00",
        "VRCApplication: HandleApplicationQuit at 6480.239",
    );
    assert_eq!(game_state.runs.len(), 3);
    assert!(game_state.runs[2].end_timestamp.is_some());
    assert!(game_state.world.is_none());
    assert_eq!(game_state.mode, Mode::Idle);
}

#[test]
fn world_meta_before_left_room_survives_entering_ecliptica() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "13:00:00",
        "[Behaviour] Entering Room: VRChat Home",
    );
    feed_at(
        &mut game_state,
        "13:01:00",
        "ECLIPTICA_META version=54 updated=2026-11-02T22:26:02.207Z label=v0.61",
    );
    feed_at(&mut game_state, "13:01:05", "[Behaviour] OnLeftRoom");
    feed_at(
        &mut game_state,
        "13:01:06",
        "[Behaviour] Entering Room: Ecliptica - Demo Playtest",
    );
    feed_at(&mut game_state, "13:01:20", HALL);
    feed_at(
        &mut game_state,
        "13:02:00",
        "ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.1",
    );
    assert_eq!(game_state.world_version, 54);
    assert_eq!(game_state.world_label, "v0.61");
    assert_eq!(game_state.runs[0].world_version, 54);
    assert_eq!(game_state.runs[0].fights[0].world_version, 54);

    feed_at(&mut game_state, "13:05:00", "[Behaviour] OnLeftRoom");
    assert_eq!(game_state.world_version, 0);
    assert_eq!(game_state.world_label, "");

    feed_at(
        &mut game_state,
        "13:06:00",
        "ECLIPTICA_META version=55 updated=2026-11-03T00:00:00Z label=v0.62",
    );
    feed_at(&mut game_state, "13:06:05", "[Behaviour] OnLeftRoom");
    feed_at(
        &mut game_state,
        "13:06:06",
        "[Behaviour] Entering Room: Sky Dream",
    );
    assert_eq!(game_state.world_version, 0);
}

#[test]
fn fresh_stage_entry_clears_stale_fight_start_while_intermission_keeps_it() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "13:10:00", HALL);
    let fight_start = feed_at(
        &mut game_state,
        "13:11:00",
        "ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.1",
    );
    feed_at(&mut game_state, "13:11:05", "Dealing 500 STRIKE damage");
    feed_at(
        &mut game_state,
        "13:11:20",
        "Boss Kakarot dead, personal damage dealt: ",
    );
    feed_at(&mut game_state, "13:11:20", "STRIKE DMG: 500");
    feed_at(&mut game_state, "13:11:20", "NON-STRIKE DMG: 0");
    feed_at(
        &mut game_state,
        "13:11:30",
        "ECLIPTICA - now in intermission",
    );
    assert_eq!(game_state.fight_start, fight_start);

    feed_at(
        &mut game_state,
        "13:12:00",
        "ECLIPTICA - now in stage: Stage_Hallow on phase: 0.2 as class: Spellhammer",
    );
    assert_eq!(game_state.fight_start, 0);
    assert!(game_state.relay_damage().is_none());

    feed_at(&mut game_state, "13:12:30", "ECLIPTICA - now in lobby");
    assert!(game_state.take_pending_end_totals().is_none());
}
