use super::{DEAD, GameState, HALL, Mode, feed_at};
use crate::game::state::{BossCutscene, IntroLock};

pub(super) const IMMOBILE_TRUE: &str =
    "[VRCVrIkController] [IK Debug Log] Immobile status changed to: True";
pub(super) const IMMOBILE_FALSE: &str =
    "[VRCVrIkController] [IK Debug Log] Immobile status changed to: False";

pub(super) fn start_fight(boss: &str) -> GameState {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:00", HALL);
    feed_at(
        &mut game_state,
        "09:10:10",
        &format!("ECLIPTICA - now fighting boss: {boss}(Clone) on phase: 0.6"),
    );
    game_state
}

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
            lock: IntroLock::Pending,
        }
    );
    assert!(game_state.is_boss_intro_at(spawn));
    assert!(game_state.is_boss_intro_at(spawn + 2));
    assert!(!game_state.is_boss_intro_at(spawn + 3));

    feed_at(&mut game_state, "09:11:04", IMMOBILE_FALSE);
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: spawn,
            lock: IntroLock::Pending,
        }
    );

    feed_at(&mut game_state, "09:11:05", IMMOBILE_TRUE);
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: spawn,
            lock: IntroLock::Confirmed,
        }
    );
    assert!(game_state.is_boss_intro_at(spawn + 260));
    assert!(!game_state.is_boss_intro_at(spawn + 261));

    feed_at(&mut game_state, "09:11:20", IMMOBILE_FALSE);
    assert_eq!(game_state.music_cues.boss_cutscene, BossCutscene::None);

    let phase_fade = feed_at(&mut game_state, "09:12:00", "fading out music 3");
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: phase_fade,
            lock: IntroLock::Pending,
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
    feed_at(&mut phase_state, "09:11:01", IMMOBILE_TRUE);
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
            lock: IntroLock::Confirmed,
        }
    );
    assert!(phase_state.is_boss_intro_at(phase_two_at + 10));
    feed_at(&mut phase_state, "09:11:12", IMMOBILE_FALSE);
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
    feed_at(&mut gilgamesh_state, "09:20:06", IMMOBILE_TRUE);
    let fade_at = feed_at(&mut gilgamesh_state, "09:20:06", "fading out music 7");
    assert_eq!(
        gilgamesh_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: fade_at,
            lock: IntroLock::Confirmed,
        }
    );
    assert!(gilgamesh_state.is_boss_intro_at(fade_at + 10));
    feed_at(&mut gilgamesh_state, "09:20:16", IMMOBILE_FALSE);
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
    feed_at(&mut game_state, "09:10:05", IMMOBILE_TRUE);
    let spawn = feed_at(
        &mut game_state,
        "09:10:06",
        "ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4",
    );
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: spawn,
            lock: IntroLock::Inherited,
        }
    );
    assert!(game_state.is_boss_intro_at(spawn + 20));
}

#[test]
fn boss_death_survives_lingering_damage_covers_grouch_and_wipes() {
    let mut grouch = start_fight("GoldenGrouch");
    let fade_at = feed_at(&mut grouch, "09:11:00", "fading out music 1");
    assert!(grouch.is_boss_death_cutscene_at(fade_at + 54));
    assert!(grouch.is_boss_death_cutscene_at(fade_at + 65));
    assert!(!grouch.is_boss_death_cutscene_at(fade_at + 66));

    feed_at(&mut grouch, "09:11:05", "Dealing 50 STRIKE damage");
    feed_at(
        &mut grouch,
        "09:11:06",
        "damage has been taken: 80, from source: (GoldenGrouch) hit",
    );
    assert!(grouch.is_boss_death_cutscene());
    feed_at(&mut grouch, "09:11:07", IMMOBILE_TRUE);
    feed_at(&mut grouch, "09:11:50", IMMOBILE_FALSE);
    assert!(grouch.is_boss_death_cutscene_at(fade_at + 150));
    assert!(!grouch.is_boss_death_cutscene_at(fade_at + 151));

    let mut wipe = start_fight("Corus");
    let wipe_fade = feed_at(&mut wipe, "09:21:00", "fading out music 6");
    assert_eq!(
        wipe.music_cues.boss_cutscene,
        BossCutscene::Death {
            since: wipe_fade,
            is_locked: false,
        }
    );
    assert!(wipe.is_boss_death_cutscene_at(wipe_fade + 6));
    feed_at(
        &mut wipe,
        "09:21:06",
        "Boss Corus dead, personal damage dealt: ",
    );
    feed_at(&mut wipe, "09:21:06", "ECLIPTICA - now in lobby");
    assert!(!wipe.is_boss_death_cutscene());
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

#[test]
fn phase_one_teleporter_release_bounce_waits_for_real_intro_cutscene() {
    let mut corus = GameState::default();
    feed_at(&mut corus, "09:10:00", HALL);
    feed_at(&mut corus, "09:10:58", "fading out music 6");
    feed_at(&mut corus, "09:10:59", IMMOBILE_TRUE);
    let corus_spawn = feed_at(
        &mut corus,
        "09:11:00",
        "ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4",
    );
    feed_at(&mut corus, "09:11:00", IMMOBILE_FALSE);
    assert_eq!(
        corus.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: corus_spawn,
            lock: IntroLock::Pending,
        }
    );
    feed_at(&mut corus, "09:11:00", IMMOBILE_TRUE);
    assert_eq!(
        corus.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: corus_spawn,
            lock: IntroLock::Confirmed,
        }
    );
    assert!(corus.is_boss_intro_at(corus_spawn + 15));
    feed_at(&mut corus, "09:11:16", IMMOBILE_FALSE);
    assert_eq!(corus.music_cues.boss_cutscene, BossCutscene::None);

    let mut grouch = GameState::default();
    feed_at(&mut grouch, "07:50:00", HALL);
    feed_at(&mut grouch, "07:52:50", "fading out music 6");
    feed_at(&mut grouch, "07:52:51", IMMOBILE_TRUE);
    let grouch_spawn = feed_at(
        &mut grouch,
        "07:52:53",
        "ECLIPTICA - now fighting boss: GoldenGrouch(Clone) on phase: 0.5",
    );
    feed_at(&mut grouch, "07:52:53", IMMOBILE_FALSE);
    assert_eq!(
        grouch.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: grouch_spawn,
            lock: IntroLock::Pending,
        }
    );
    feed_at(&mut grouch, "07:52:54", IMMOBILE_TRUE);
    assert_eq!(
        grouch.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: grouch_spawn,
            lock: IntroLock::Confirmed,
        }
    );
    assert!(grouch.is_boss_intro_at(grouch_spawn + 69));
    assert!(grouch.is_boss_intro_at(grouch_spawn + 70));
    feed_at(&mut grouch, "07:54:03", IMMOBILE_FALSE);
    assert_eq!(grouch.music_cues.boss_cutscene, BossCutscene::None);

    let mut ant_king = GameState::default();
    feed_at(&mut ant_king, "09:20:00", HALL);
    feed_at(&mut ant_king, "09:20:58", "fading out music 6");
    feed_at(&mut ant_king, "09:20:59", IMMOBILE_TRUE);
    let ant_spawn = feed_at(
        &mut ant_king,
        "09:21:00",
        "ECLIPTICA - now fighting boss: AntKing(Clone) on phase: 0.6",
    );
    feed_at(&mut ant_king, "09:21:01", IMMOBILE_FALSE);
    assert_eq!(
        ant_king.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: ant_spawn,
            lock: IntroLock::Pending,
        }
    );
    feed_at(&mut ant_king, "09:21:01", IMMOBILE_TRUE);
    assert_eq!(
        ant_king.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: ant_spawn,
            lock: IntroLock::Confirmed,
        }
    );
    assert!(ant_king.is_boss_intro_at(ant_spawn + 25));
    feed_at(&mut ant_king, "09:21:26", IMMOBILE_FALSE);
    assert_eq!(ant_king.music_cues.boss_cutscene, BossCutscene::None);
}

#[test]
fn gilgamesh_long_intro_stays_locked_until_cutscene_ends() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "17:45:00",
        "ECLIPTICA - now in stage: Stage_Gilgamesh on phase: 1.0 as class: Spellhammer",
    );
    feed_at(&mut game_state, "17:45:52", "fading out music 6");
    feed_at(&mut game_state, "17:45:53", IMMOBILE_TRUE);
    let spawn = feed_at(
        &mut game_state,
        "17:45:55",
        "ECLIPTICA - now fighting boss: Gilgamesh(Clone) on phase: 1.0",
    );
    feed_at(&mut game_state, "17:45:55", IMMOBILE_FALSE);
    feed_at(&mut game_state, "17:45:56", IMMOBILE_TRUE);
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: spawn,
            lock: IntroLock::Confirmed,
        }
    );
    assert!(game_state.is_boss_intro_at(spawn + 113));
    assert!(game_state.is_boss_intro_at(spawn + 114));
    feed_at(&mut game_state, "17:47:49", IMMOBILE_FALSE);
    assert_eq!(game_state.music_cues.boss_cutscene, BossCutscene::None);
}

#[test]
fn continuous_pre_spawn_lock_without_bounce_stays_in_intro_until_unlock() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:00", HALL);
    feed_at(&mut game_state, "09:10:58", "fading out music 6");
    feed_at(&mut game_state, "09:10:59", IMMOBILE_TRUE);
    let spawn = feed_at(
        &mut game_state,
        "09:11:00",
        "ECLIPTICA - now fighting boss: Gravetender(Clone) on phase: 0.4",
    );
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: spawn,
            lock: IntroLock::Inherited,
        }
    );
    assert!(game_state.is_boss_intro_at(spawn + 15));
    feed_at(&mut game_state, "09:11:16", IMMOBILE_FALSE);
    assert_eq!(game_state.music_cues.boss_cutscene, BossCutscene::None);
}

#[test]
fn bounce_without_cutscene_expires_and_late_immobile_clears_stale_intro() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:00", HALL);
    feed_at(&mut game_state, "09:10:58", "fading out music 6");
    feed_at(&mut game_state, "09:10:59", IMMOBILE_TRUE);
    let spawn = feed_at(
        &mut game_state,
        "09:11:00",
        "ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4",
    );
    feed_at(&mut game_state, "09:11:00", IMMOBILE_FALSE);
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: spawn,
            lock: IntroLock::Pending,
        }
    );
    assert!(game_state.is_boss_intro_at(spawn + 2));
    assert!(!game_state.is_boss_intro_at(spawn + 3));

    feed_at(&mut game_state, "09:11:10", IMMOBILE_TRUE);
    assert_eq!(game_state.music_cues.boss_cutscene, BossCutscene::None);
    assert!(!game_state.is_boss_intro_at(spawn + 10));
}

#[test]
fn expired_unlocked_intro_allows_fresh_phase_fade_intro() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:00", HALL);
    feed_at(&mut game_state, "09:10:58", "fading out music 6");
    let spawn = feed_at(
        &mut game_state,
        "09:11:00",
        "ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4",
    );
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: spawn,
            lock: IntroLock::Pending,
        }
    );
    assert!(!game_state.is_boss_intro_at(spawn + 3));

    let fade_at = feed_at(&mut game_state, "09:11:20", "fading out music 3");
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: fade_at,
            lock: IntroLock::Pending,
        }
    );
    assert!(game_state.is_boss_intro_at(fade_at));
}
