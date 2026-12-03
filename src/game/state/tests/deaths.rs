use super::*;

#[test]
#[ignore = "death logging is gone"]
fn death_clusters_count_once() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "08:18:01",
        "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Spellhammer",
    );
    feed_at(
        &mut game_state,
        "08:19:00",
        "ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0",
    );
    for time in ["08:20:42", "08:20:42", "08:20:43", "08:20:44", "08:20:44"] {
        feed_at(
            &mut game_state,
            time,
            "Local controller dead, switching off.",
        );
    }
    let last = feed_at(
        &mut game_state,
        "08:20:45",
        "Local controller dead, switching off.",
    );
    assert_eq!(game_state.runs[0].deaths, 1);
    assert_eq!(game_state.runs[0].fights[0].deaths, 1);
    assert!(game_state.is_dead(last));
    assert!(game_state.is_dead(last + 1));
    assert!(!game_state.is_dead(last + 2));
    feed_at(&mut game_state, "08:25:50", "Dealing 30 STRIKE damage");
    feed_at(
        &mut game_state,
        "08:25:55",
        "Local controller dead, switching off.",
    );
    assert_eq!(game_state.runs[0].deaths, 2);
    assert_eq!(game_state.deaths_log.len(), 2);
    assert!(game_state.deaths_log[0].1 < game_state.deaths_log[1].1);
    assert!(
        game_state.runs[0]
            .fights
            .last()
            .as_ref()
            .is_none_or(|fight| !fight.is_lost)
    );
    feed_at(&mut game_state, "08:25:57", "ECLIPTICA - now in lobby");
    assert_eq!(game_state.runs[0].end, Some(RunEnd::Lost));
    assert_eq!(
        game_state.runs[0]
            .fights
            .last()
            .filter(|fight| fight.is_lost)
            .map(|fight| fight.name.as_str()),
        Some("Yuki")
    );
    assert_eq!(game_state.runs[0].death_log.len(), 2);
    assert!(game_state.deaths_log.is_empty());
}

#[test]
fn wipe_with_kill_triple_marks_run_lost() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "04:12:36", HALL);
    feed_at(
        &mut game_state,
        "05:40:45",
        "ECLIPTICA - now fighting boss: MephielPhase2(Clone) on phase: 0.8",
    );
    for time in [
        "05:46:03", "05:46:04", "05:46:05", "05:46:06", "05:46:07", "05:46:08",
    ] {
        feed_at(&mut game_state, time, DEAD);
    }
    kill_at(&mut game_state, "05:46:08", "MephielPhase2", 5113);
    feed_at(&mut game_state, "05:46:08", LOBBY);
    kill_at(&mut game_state, "05:46:08", "MephielPhase2", 0);
    let run = &game_state.runs[0];
    assert_eq!(run.end, Some(RunEnd::Lost));
    assert_eq!(run.end_timestamp, run.fights[0].end_timestamp);
    assert_eq!(run.fights[0].kill, Some((5113, 0)));
    assert!(run.fights[0].is_lost);
    assert_eq!(
        run.fights
            .last()
            .filter(|fight| fight.is_lost)
            .map(|fight| fight.name.as_str()),
        Some("MephielPhase2")
    );
    assert_eq!(game_state.mode, Mode::Lobby);
    assert_eq!(
        game_state.last_kill.as_ref().map(|kill| kill.strike),
        Some(5113)
    );
    feed_at(&mut game_state, "05:50:00", HALL);
    assert_eq!(game_state.runs.len(), 2);
    assert!(game_state.last_kill.is_none());
}

#[test]
fn lobby_in_the_kill_second_is_a_loss_without_death_lines() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "16:58:12", HALL);
    feed_at(
        &mut game_state,
        "17:02:18",
        "ECLIPTICA - now fighting boss: Pandora(Clone) on phase: 0.9276195",
    );
    kill_at(&mut game_state, "17:06:44", "Pandora", 16582);
    feed_at(&mut game_state, "17:06:44", LOBBY);
    assert_eq!(game_state.runs[0].end, Some(RunEnd::Lost));
    assert!(game_state.runs[0].fights[0].is_lost);
    assert_eq!(game_state.runs[0].fights[0].kill, Some((16582, 0)));
    assert_eq!(game_state.runs[0].group(0).unwrap().result(), "lost");
}

#[test]
fn lobby_from_intermission_is_not_a_loss() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "04:00:00", HALL);
    feed_at(
        &mut game_state,
        "04:05:00",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0",
    );
    kill_at(&mut game_state, "04:08:00", "Nan", 1000);
    feed_at(
        &mut game_state,
        "04:08:05",
        "ECLIPTICA - now in intermission",
    );
    feed_at(&mut game_state, "04:12:00", DEAD);
    feed_at(&mut game_state, "04:12:01", LOBBY);
    assert_eq!(game_state.runs[0].end, Some(RunEnd::Lobby));
    assert!(!game_state.runs[0].fights[0].is_lost);
}

#[test]
#[ignore = "death logging is gone"]
fn death_gap_needs_other_log_lines() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "05:40:00", HALL);
    for time in ["05:46:03", "05:46:03", "05:46:04"] {
        feed_at(&mut game_state, time, DEAD);
    }
    for time in ["05:46:09", "05:46:09", "05:46:10"] {
        feed_at(&mut game_state, time, DEAD);
    }
    assert_eq!(game_state.runs[0].deaths, 1);
    feed_at(&mut game_state, "05:46:10", "Dealing 30 STRIKE damage");
    feed_at(&mut game_state, "05:46:11", DEAD);
    assert_eq!(game_state.runs[0].deaths, 1);
    feed_at(&mut game_state, "05:46:12", "Dealing 30 STRIKE damage");
    feed_at(&mut game_state, "05:46:15", DEAD);
    assert_eq!(game_state.runs[0].deaths, 2);
}

#[test]
#[ignore = "death logging is gone"]
fn a_revive_leaves_one_life_until_the_next_boss() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "05:40:00", HALL);
    assert_eq!(game_state.life(game_state.last_timestamp), Life::Alive);
    let timestamp = feed_at(&mut game_state, "05:41:00", DEAD);
    assert_eq!(game_state.life(timestamp), Life::Down);
    let timestamp = feed_at(&mut game_state, "05:41:10", "Dealing 30 STRIKE damage");
    assert_eq!(game_state.life(timestamp), Life::OneLeft);
    feed_at(
        &mut game_state,
        "05:45:00",
        "ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0",
    );
    assert_eq!(game_state.life(game_state.last_timestamp), Life::Alive);
    let timestamp = feed_at(&mut game_state, "05:46:00", DEAD);
    assert_eq!(game_state.life(timestamp), Life::Down);
    feed_at(&mut game_state, "05:46:20", "Dealing 30 STRIKE damage");
    let timestamp = feed_at(&mut game_state, "05:47:00", DEAD);
    assert_eq!(game_state.life(timestamp), Life::Out);
    assert_eq!(game_state.life(timestamp + 2), Life::OneLeft);
    let timestamp = feed_at(&mut game_state, "05:48:00", LOBBY);
    assert_eq!(game_state.life(timestamp), Life::Alive);
}

#[test]
#[ignore = "death logging is gone"]
fn two_stage_deaths_start_the_boss_on_one_life() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "05:40:00", HALL);
    feed_at(&mut game_state, "05:41:00", DEAD);
    feed_at(&mut game_state, "05:41:10", "Dealing 30 STRIKE damage");
    let timestamp = feed_at(&mut game_state, "05:42:00", DEAD);
    assert_eq!(game_state.life(timestamp), Life::Out);
    feed_at(&mut game_state, "05:42:30", "Dealing 30 STRIKE damage");
    feed_at(
        &mut game_state,
        "05:45:00",
        "ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0",
    );
    assert_eq!(game_state.life(game_state.last_timestamp), Life::OneLeft);
    feed_at(
        &mut game_state,
        "05:45:30",
        "ECLIPTICA - now fighting boss: YukiPhase2(Clone) on phase: 0",
    );
    assert_eq!(game_state.life(game_state.last_timestamp), Life::OneLeft);
    let timestamp = feed_at(&mut game_state, "05:46:00", DEAD);
    assert_eq!(game_state.life(timestamp), Life::Out);
}
