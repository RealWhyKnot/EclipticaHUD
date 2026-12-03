use super::*;
use crate::game::state::{Mark, Summary};

const HALLOW: &str = "ECLIPTICA - now in stage: Stage_Hallow on phase: 0.1 as class: Spellhammer";

fn peer() -> GameState {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:00", HALL);
    feed_at(
        &mut game_state,
        "09:12:00",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0",
    );
    kill_at(&mut game_state, "09:15:00", "Nan", 500);
    feed_at(
        &mut game_state,
        "09:15:10",
        "ECLIPTICA - now in intermission",
    );
    feed_at(&mut game_state, "09:20:00", HALLOW);
    feed_at(
        &mut game_state,
        "09:25:00",
        "ECLIPTICA - now fighting boss: HaKli(Clone) on phase: 0",
    );
    game_state
}

fn late() -> GameState {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "09:25:03",
        "ECLIPTICA - now fighting boss: HaKli(Clone) on phase: 0",
    );
    game_state
}

#[test]
fn late_joiner_gets_the_earlier_stages_and_bosses() {
    let peer = peer();
    let mut game_state = late();
    let own_start = game_state.runs[0].start_timestamp;
    let own_fight = game_state.runs[0].fights[0].start_timestamp;
    let summary = peer.summary().unwrap();
    assert_eq!(game_state.catch_up(&summary), Some(true));
    let run = &game_state.runs[0];
    assert_eq!(run.start_timestamp, peer.runs[0].start_timestamp);
    assert!(run.start_timestamp < own_start);
    let names: Vec<&str> = run.fights.iter().map(|fight| fight.name.as_str()).collect();
    assert_eq!(names, ["Nan", "HaKli"]);
    assert!(run.fights[0].is_missed);
    assert!(run.fights[0].kill.is_some());
    assert_eq!(run.fights[0].damage, 0);
    assert_eq!(run.fights[1].start_timestamp, own_fight);
    assert!(!run.fights[1].is_missed);
    assert!(run.stages.iter().all(|summary| summary.is_missed));
    assert_eq!(run.stages.len(), 2);
    assert_eq!(game_state.stage_number, Some(2));
    assert_eq!(run.stage_number, Some(2));
    assert_eq!(game_state.catch_up(&peer.summary().unwrap()), Some(false));
    assert_eq!(game_state.runs[0].fights.len(), 2);
}

#[test]
fn a_full_log_ignores_peer_history() {
    let mut game_state = peer();
    let summary = game_state.summary().unwrap();
    assert_eq!(game_state.catch_up(&summary), Some(false));
    assert_eq!(game_state.summary().unwrap(), summary);
    assert!(
        game_state.runs[0]
            .fights
            .iter()
            .all(|fight| !fight.is_missed)
    );
}

#[test]
fn unmatched_history_waits() {
    let mut game_state = late();
    let other = Summary {
        start: 1,
        stages: None,
        marks: vec![Mark {
            is_boss: true,
            name: "Nan".into(),
            start: 2,
            end: Some(3),
            is_killed: true,
            is_lost: false,
        }],
    };
    assert_eq!(game_state.catch_up(&other), None);
    assert_eq!(game_state.runs[0].fights.len(), 1);
}

#[test]
fn bad_summaries_change_nothing() {
    let mut game_state = late();
    let before = game_state.summary().unwrap();
    assert_eq!(game_state.catch_up(&Summary::default()), Some(false));
    let mut summary = peer().summary().unwrap();
    summary.marks.reverse();
    assert_eq!(game_state.catch_up(&summary), Some(false));
    assert_eq!(game_state.summary().unwrap(), before);
}

#[test]
fn joining_in_intermission_opens_the_run() {
    let mut peer = peer();
    kill_at(&mut peer, "09:28:00", "HaKli", 900);
    feed_at(&mut peer, "09:28:10", "ECLIPTICA - now in intermission");
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "09:29:00",
        "ECLIPTICA - now in intermission",
    );
    assert!(game_state.live_run().is_none());
    let summary = peer.summary().unwrap();
    assert_eq!(game_state.catch_up(&summary), Some(true));
    let run = game_state.live_run().unwrap();
    assert_eq!(run.start_timestamp, peer.runs[0].start_timestamp);
    assert_eq!(run.fights.len(), 2);
    assert_eq!(run.stages.len(), 2);
    assert_eq!(game_state.stage_number, Some(2));
    feed_at(
        &mut game_state,
        "09:35:00",
        "ECLIPTICA - now in stage: Stage_Hallow on phase: 0.2 as class: Spellhammer",
    );
    assert_eq!(game_state.stage_number, Some(3));
}

#[test]
fn summary_keeps_the_newest_marks() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:00:00", HALL);
    for index in 0..30u32 {
        let time = format!("09:{:02}:{:02}", 1 + index / 30, (index * 2) % 60);
        feed_at(
            &mut game_state,
            &time,
            &format!("ECLIPTICA - now fighting boss: Boss{index}(Clone) on phase: 0"),
        );
        kill_at(&mut game_state, &time, &format!("Boss{index}"), 10);
    }
    let summary = game_state.summary().unwrap();
    assert_eq!(summary.marks.len(), crate::game::state::MAX_MARKS);
    assert_eq!(summary.marks.last().unwrap().name, "Boss29");
    assert!(
        summary
            .marks
            .windows(2)
            .all(|pair| pair[0].start <= pair[1].start)
    );
}

#[test]
fn borrowed_history_goes_when_the_run_ends() {
    let mut game_state = late();
    let own_start = game_state.runs[0].start_timestamp;
    assert_eq!(game_state.catch_up(&peer().summary().unwrap()), Some(true));
    feed_at(&mut game_state, "09:27:00", LOBBY);
    let run = &game_state.runs[0];
    assert!(run.end_timestamp.is_some());
    assert_eq!(run.start_timestamp, own_start);
    let names: Vec<&str> = run.fights.iter().map(|fight| fight.name.as_str()).collect();
    assert_eq!(names, ["HaKli"]);
    assert!(run.stages.is_empty());
    assert!(run.borrowed.is_none());
}

#[test]
fn turning_sharing_off_drops_borrowed_history() {
    let mut game_state = late();
    let own = game_state.summary().unwrap();
    let stage_no = game_state.stage_number;
    assert_eq!(game_state.catch_up(&peer().summary().unwrap()), Some(true));
    game_state.drop_borrowed();
    assert_eq!(game_state.summary().unwrap(), own);
    assert_eq!(game_state.stage_number, stage_no);
    assert_eq!(game_state.runs[0].stage_number, stage_no);
    assert!(
        game_state.runs[0]
            .fights
            .iter()
            .all(|fight| !fight.is_missed)
    );
    assert_eq!(game_state.catch_up(&peer().summary().unwrap()), Some(true));
    assert_eq!(game_state.runs[0].fights.len(), 2);
}

#[test]
fn a_borrowed_intermission_run_goes_entirely() {
    let mut peer = peer();
    kill_at(&mut peer, "09:28:00", "HaKli", 900);
    feed_at(&mut peer, "09:28:10", "ECLIPTICA - now in intermission");
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "09:29:00",
        "ECLIPTICA - now in intermission",
    );
    assert_eq!(game_state.catch_up(&peer.summary().unwrap()), Some(true));
    game_state.drop_borrowed();
    assert!(game_state.runs.is_empty());
    assert_eq!(game_state.stage_number, None);
    assert_eq!(game_state.catch_up(&peer.summary().unwrap()), Some(true));
    feed_at(&mut game_state, "09:35:00", HALLOW);
    let started = game_state.stage_stats.start_timestamp;
    feed_at(&mut game_state, "09:40:00", LOBBY);
    assert_eq!(game_state.runs.len(), 1);
    assert_eq!(game_state.runs[0].start_timestamp, started);
    assert_eq!(game_state.runs[0].stages.len(), 1);
    assert!(game_state.runs[0].fights.is_empty());
    assert_eq!(game_state.runs[0].stage_number, None);
}

const BIGCITY: &str =
    "ECLIPTICA - now in stage: Stage_GMBigcity on phase: 0.6166094 as class: Spellhammer";

#[test]
fn a_late_joiner_alone_shows_no_stage_number() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:30:00", BIGCITY);
    assert_eq!(game_state.stage_number, None);
    assert_eq!(game_state.summary().unwrap().stages, None);
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:00:00", HALL);
    assert_eq!(game_state.stage_number, Some(1));
    feed_at(
        &mut game_state,
        "09:05:00",
        "ECLIPTICA - now in intermission",
    );
    feed_at(&mut game_state, "09:06:00", BIGCITY);
    assert_eq!(game_state.stage_number, Some(2));
    assert_eq!(game_state.summary().unwrap().stages, Some(2));
}

#[test]
fn the_stage_count_survives_a_cut_summary() {
    let mut summary = peer().summary().unwrap();
    summary.stages = Some(7);
    let mut game_state = late();
    assert_eq!(game_state.catch_up(&summary), Some(true));
    assert_eq!(game_state.stage_number, Some(7));
    feed_at(
        &mut game_state,
        "09:30:00",
        "ECLIPTICA - now in intermission",
    );
    feed_at(&mut game_state, "09:31:00", BIGCITY);
    assert_eq!(game_state.stage_number, Some(8));
    assert_eq!(game_state.summary().unwrap().stages, Some(8));
}

#[test]
fn a_sharer_who_joined_late_gives_bosses_but_no_stage_number() {
    let mut summary = peer().summary().unwrap();
    summary.stages = None;
    let mut game_state = late();
    assert_eq!(game_state.catch_up(&summary), Some(true));
    assert_eq!(game_state.runs[0].fights.len(), 2);
    assert_eq!(game_state.stage_number, None);
    assert_eq!(game_state.catch_up(&peer().summary().unwrap()), Some(true));
    assert_eq!(game_state.stage_number, Some(2));
    assert_eq!(game_state.runs[0].fights.len(), 2);
    assert_eq!(game_state.catch_up(&peer().summary().unwrap()), Some(false));
}

#[test]
fn caught_up_history_passes_on_to_the_next_joiner() {
    let mut summary = peer().summary().unwrap();
    summary.marks.drain(..1);
    summary.stages = Some(2);
    let mut middle = late();
    assert_eq!(middle.catch_up(&summary), Some(true));
    let mut last = GameState::default();
    feed_at(
        &mut last,
        "09:26:00",
        "ECLIPTICA - now fighting boss: HaKli(Clone) on phase: 0",
    );
    assert_eq!(last.catch_up(&middle.summary().unwrap()), Some(true));
    let names: Vec<&str> = last.runs[0]
        .fights
        .iter()
        .map(|fight| fight.name.as_str())
        .collect();
    assert_eq!(names, ["Nan", "HaKli"]);
    assert_eq!(last.stage_number, Some(2));
    assert_eq!(last.runs[0].stages.len(), 1);
}
