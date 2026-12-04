use super::{DEAD, GameState, HALL, Mode, feed_at};
use crate::game::state::BossCutscene;

#[test]
fn immobile_lines_are_never_kept_even_after_death() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:00", HALL);
    feed_at(&mut game_state, "09:10:05", DEAD);
    let immobile_true = "[VRCVrIkController] [IK Debug Log] Immobile status changed to: True";
    let immobile_line = format!("2026.09.08 09:10:06 Debug      -  {immobile_true}");
    let (_, kept) = game_state
        .feed_kept(&immobile_line)
        .expect("immobile line parses");
    assert!(!kept.is_any());
    assert!(game_state.music_cues.is_immobile);
    let (fade_timestamp, fade_kept) = game_state
        .feed_kept("2026.09.08 09:10:07 Debug      -  fading out music 6")
        .expect("fade line parses");
    assert!(fade_kept.is_any());
    assert_eq!(game_state.music_cues.fading_out_since, Some(fade_timestamp));
}

#[test]
fn mid_run_boss_join_keeps_idle_mode_and_fresh_stage_closes_stale_boss() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "09:12:00",
        "ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4",
    );
    assert_eq!(game_state.mode, Mode::Idle);
    assert_eq!(game_state.boss.as_deref(), Some("Corus"));
    let stage_timestamp = feed_at(
        &mut game_state,
        "09:15:00",
        "ECLIPTICA - now in stage: Stage_Hallow on phase: 0.5 as class: Spellhammer",
    );
    assert!(game_state.boss.is_none());
    assert!(game_state.target.is_none());
    assert!(game_state.is_pre_boss());
    assert_eq!(
        game_state.runs[0].fights[0].end_timestamp,
        Some(stage_timestamp)
    );
}

#[test]
fn boss_cutscene_intro_and_death_transitions() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:00", HALL);
    let fade_at = feed_at(&mut game_state, "09:11:00", "fading out music 6");
    assert_eq!(game_state.music_cues.fading_out_since, Some(fade_at));
    assert!(game_state.is_fading_out_at(fade_at));

    let spawn = feed_at(
        &mut game_state,
        "09:11:04",
        "ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4",
    );
    assert_eq!(game_state.music_cues.fading_out_since, None);
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: spawn,
            has_locked: false,
        }
    );
    assert!(game_state.is_boss_intro_at(spawn));
    assert!(game_state.is_boss_intro_at(spawn + 2));
    assert!(!game_state.is_boss_intro_at(spawn + 3));

    feed_at(
        &mut game_state,
        "09:11:04",
        "[VRCVrIkController] [IK Debug Log] Immobile status changed to: False",
    );
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: spawn,
            has_locked: false,
        }
    );

    feed_at(
        &mut game_state,
        "09:11:05",
        "[VRCVrIkController] [IK Debug Log] Immobile status changed to: True",
    );
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: spawn,
            has_locked: true,
        }
    );
    assert!(game_state.is_boss_intro_at(spawn + 45));
    assert!(!game_state.is_boss_intro_at(spawn + 46));

    feed_at(
        &mut game_state,
        "09:11:20",
        "[VRCVrIkController] [IK Debug Log] Immobile status changed to: False",
    );
    assert_eq!(game_state.music_cues.boss_cutscene, BossCutscene::None);

    let phase_fade = feed_at(&mut game_state, "09:12:00", "fading out music 3");
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: phase_fade,
            has_locked: false,
        }
    );
    feed_at(&mut game_state, "09:12:01", "Dealing 100 STRIKE damage");
    assert_eq!(game_state.music_cues.boss_cutscene, BossCutscene::None);

    feed_at(&mut game_state, "09:12:30", "fading out music 1");
    assert!(game_state.is_boss_death_cutscene());
    feed_at(
        &mut game_state,
        "09:12:45",
        "Boss Corus dead, personal damage dealt: ",
    );
    assert!(!game_state.is_boss_death_cutscene());
}

#[test]
fn boss_intro_locks_across_phase_two_and_gilgamesh_cue_orderings() {
    let mut phase_state = GameState::default();
    feed_at(&mut phase_state, "09:10:00", HALL);
    feed_at(
        &mut phase_state,
        "09:10:10",
        "ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4",
    );
    feed_at(
        &mut phase_state,
        "09:11:00",
        "Boss Corus dead, personal damage dealt: ",
    );
    feed_at(
        &mut phase_state,
        "09:11:01",
        "[VRCVrIkController] [IK Debug Log] Immobile status changed to: True",
    );
    let phase_two_at = feed_at(
        &mut phase_state,
        "09:11:02",
        "ECLIPTICA - now fighting boss: CorusPhase2(Clone) on phase: 0.4",
    );
    feed_at(&mut phase_state, "09:11:02", "fading out music 3");
    assert_eq!(
        phase_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: phase_two_at,
            has_locked: true,
        }
    );
    assert!(phase_state.is_boss_intro_at(phase_two_at + 10));
    feed_at(
        &mut phase_state,
        "09:11:12",
        "[VRCVrIkController] [IK Debug Log] Immobile status changed to: False",
    );
    assert_eq!(phase_state.music_cues.boss_cutscene, BossCutscene::None);

    let mut gilgamesh_state = GameState::default();
    feed_at(
        &mut gilgamesh_state,
        "09:20:00",
        "ECLIPTICA - now in stage: Stage_Gilgamesh on phase: 1.0 as class: Spellhammer",
    );
    feed_at(
        &mut gilgamesh_state,
        "09:20:05",
        "ECLIPTICA - now fighting boss: Gilgamesh(Clone) on phase: 1.0",
    );
    feed_at(
        &mut gilgamesh_state,
        "09:20:06",
        "[VRCVrIkController] [IK Debug Log] Immobile status changed to: True",
    );
    let fade_at = feed_at(&mut gilgamesh_state, "09:20:06", "fading out music 7");
    assert_eq!(
        gilgamesh_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: fade_at,
            has_locked: true,
        }
    );
    assert!(gilgamesh_state.is_boss_intro_at(fade_at + 10));
    feed_at(
        &mut gilgamesh_state,
        "09:20:16",
        "[VRCVrIkController] [IK Debug Log] Immobile status changed to: False",
    );
    assert_eq!(gilgamesh_state.music_cues.boss_cutscene, BossCutscene::None);
}

#[test]
fn stray_fading_out_music_six_expires_after_fifteen_seconds_or_damage() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:00", HALL);
    let fade_at = feed_at(&mut game_state, "09:10:05", "fading out music 6");
    assert!(game_state.is_fading_out_at(fade_at));
    assert!(game_state.is_fading_out_at(fade_at + 15));
    assert!(!game_state.is_fading_out_at(fade_at + 16));

    feed_at(&mut game_state, "09:10:06", "Dealing 50 STRIKE damage");
    assert_eq!(game_state.music_cues.fading_out_since, None);
    assert!(!game_state.is_fading_out_at(fade_at + 1));

    let second_fade = feed_at(&mut game_state, "09:10:10", "fading out music 6");
    assert!(game_state.is_fading_out_at(second_fade));
    feed_at(
        &mut game_state,
        "09:10:11",
        "damage has been taken: 100, from source: (Mob) hit",
    );
    assert_eq!(game_state.music_cues.fading_out_since, None);
}

#[test]
fn start_boss_cutscene_locks_when_already_immobile() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:00", HALL);
    feed_at(
        &mut game_state,
        "09:10:05",
        "[VRCVrIkController] [IK Debug Log] Immobile status changed to: True",
    );
    let spawn = feed_at(
        &mut game_state,
        "09:10:06",
        "ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4",
    );
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: spawn,
            has_locked: true,
        }
    );
    assert!(game_state.is_boss_intro_at(spawn + 20));
}

#[test]
fn boss_death_cutscene_times_out_and_clears_on_damage() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:00", HALL);
    feed_at(
        &mut game_state,
        "09:10:10",
        "ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4",
    );
    let fade_at = feed_at(&mut game_state, "09:11:00", "fading out music 1");
    assert!(game_state.is_boss_death_cutscene());
    assert!(game_state.is_boss_death_cutscene_at(fade_at + 30));
    assert!(!game_state.is_boss_death_cutscene_at(fade_at + 31));

    feed_at(&mut game_state, "09:11:05", "Dealing 50 STRIKE damage");
    assert!(!game_state.is_boss_death_cutscene());
    assert_eq!(game_state.music_cues.boss_cutscene, BossCutscene::None);

    feed_at(&mut game_state, "09:11:10", "fading out music 1");
    assert!(game_state.is_boss_death_cutscene());
    feed_at(
        &mut game_state,
        "09:11:12",
        "damage has been taken: 80, from source: (Corus) hit",
    );
    assert!(!game_state.is_boss_death_cutscene());
}

#[test]
fn channel_six_fade_is_scoped_to_pre_boss_stage() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:00", "fading out music 6");
    assert_eq!(game_state.music_cues.fading_out_since, None);

    feed_at(&mut game_state, "09:10:05", "ECLIPTICA - now in lobby");
    feed_at(&mut game_state, "09:10:06", "fading out music 6");
    assert_eq!(game_state.music_cues.fading_out_since, None);

    feed_at(&mut game_state, "09:10:10", HALL);
    feed_at(
        &mut game_state,
        "09:10:20",
        "ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.1",
    );
    feed_at(&mut game_state, "09:10:25", "fading out music 6");
    assert_eq!(game_state.music_cues.fading_out_since, None);

    feed_at(
        &mut game_state,
        "09:10:40",
        "Boss Kakarot dead, personal damage dealt: ",
    );
    feed_at(&mut game_state, "09:10:45", "fading out music 6");
    assert_eq!(game_state.music_cues.fading_out_since, None);

    feed_at(
        &mut game_state,
        "09:11:00",
        "ECLIPTICA - now in intermission",
    );
    feed_at(&mut game_state, "09:11:05", "fading out music 6");
    assert_eq!(game_state.music_cues.fading_out_since, None);
}
