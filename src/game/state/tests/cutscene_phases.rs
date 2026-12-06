use super::cutscene::{IMMOBILE_FALSE, IMMOBILE_TRUE, start_fight};
use super::{GameState, Mode, feed_at};
use crate::game::state::{BossCutscene, IntroLock};

#[test]
fn gilgamesh_phase_three_midfight_fade_zero_sets_phase_transition_and_subphase() {
    let mut game_state = start_fight("GilgameshPhase3");
    assert_eq!(game_state.boss_subphase(), 0);
    feed_at(&mut game_state, "09:18:00", IMMOBILE_TRUE);
    let fade_at = feed_at(&mut game_state, "09:18:00", "fading out music 0");
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::PhaseTransition {
            since: fade_at,
            lock: IntroLock::Confirmed,
        }
    );
    assert_eq!(
        game_state.boss_phase_transition_since_at(fade_at + 18),
        Some(fade_at)
    );
    assert_eq!(game_state.boss_subphase(), 1);
    feed_at(&mut game_state, "09:18:18", IMMOBILE_FALSE);
    assert_eq!(game_state.music_cues.boss_cutscene, BossCutscene::None);
    assert_eq!(
        game_state.boss_phase_transition_since_at(fade_at + 18),
        None
    );
    assert_eq!(game_state.boss_subphase(), 1);
}

#[test]
fn midfight_subphase_detects_oone_and_m41d_but_ignores_grabs_and_death() {
    let cases = [
        ("Oone", "09:11:00", "09:11:24", 1u8),
        ("M41D", "09:11:00", "09:11:06", 1u8),
        ("OnyxPilot", "09:11:00", "09:11:06", 1u8),
        ("ConeHead", "09:11:00", "09:11:04", 0u8),
        ("QueenVolt", "09:11:00", "09:11:03", 0u8),
    ];
    for (boss, start_time, end_time, expected_subphase) in cases {
        let mut game_state = start_fight(boss);
        feed_at(&mut game_state, start_time, IMMOBILE_TRUE);
        feed_at(&mut game_state, end_time, IMMOBILE_FALSE);
        assert_eq!(game_state.boss_subphase(), expected_subphase, "{boss}");
    }

    let mut oone_death = start_fight("Oone");
    feed_at(&mut oone_death, "09:12:00", IMMOBILE_TRUE);
    feed_at(&mut oone_death, "09:12:01", "fading out music 1");
    feed_at(&mut oone_death, "09:12:17", IMMOBILE_FALSE);
    assert!(oone_death.is_boss_death_cutscene());
    assert_eq!(oone_death.boss_subphase(), 0);
}

#[test]
fn ant_king_phase_two_carryover_tick_and_early_phase_fade_keep_intro() {
    let mut game_state = start_fight("AntKing");
    feed_at(
        &mut game_state,
        "09:11:00",
        "Boss AntKing dead, personal damage dealt: ",
    );
    feed_at(&mut game_state, "09:11:00", "fading out music 3");
    let spawn = feed_at(
        &mut game_state,
        "09:11:01",
        "ECLIPTICA - now fighting boss: AntKingPhase2(Clone) on phase: 0.8",
    );
    assert_eq!(game_state.boss_intro_since_at(spawn), Some(spawn));
    feed_at(&mut game_state, "09:11:01", IMMOBILE_TRUE);
    feed_at(&mut game_state, "09:11:01", "Dealing 120 STRIKE damage");
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: spawn,
            lock: IntroLock::Confirmed,
        }
    );
    feed_at(&mut game_state, "09:11:03", "Dealing 120 STRIKE damage");
    assert_eq!(game_state.music_cues.boss_cutscene, BossCutscene::None);
}

#[test]
fn jim_bringer_phase_one_spawn_fade_four_and_long_intro_stay_in_intro() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "10:00:00",
        "ECLIPTICA - now in stage: Stage_Bringer on phase: 0.9 as class: Spellhammer",
    );
    feed_at(&mut game_state, "10:00:55", IMMOBILE_TRUE);
    let spawn = feed_at(
        &mut game_state,
        "10:01:00",
        "ECLIPTICA - now fighting boss: JimBringer(Clone) on phase: 0.9",
    );
    feed_at(&mut game_state, "10:01:00", "fading out music 7");
    feed_at(&mut game_state, "10:01:00", "fading out music 4");
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: spawn,
            lock: IntroLock::Confirmed,
        }
    );
    assert!(!game_state.is_boss_death_cutscene_at(spawn));
    assert!(game_state.is_boss_intro_at(spawn + 151));
    assert!(game_state.is_boss_intro_at(spawn + 222));
    assert!(game_state.is_boss_intro_at(spawn + 260));
    assert!(!game_state.is_boss_intro_at(spawn + 261));

    feed_at(&mut game_state, "10:04:42", IMMOBILE_FALSE);
    assert_eq!(game_state.music_cues.boss_cutscene, BossCutscene::None);
    feed_at(&mut game_state, "10:04:45", "fading out music 4");
    assert_eq!(game_state.music_cues.boss_cutscene, BossCutscene::None);
}

#[test]
fn jim_bringer_phase_two_to_phase_three_transition_intro_and_death_to_lobby() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "10:10:00",
        "ECLIPTICA - now in stage: Stage_Bringer on phase: 0.9 as class: Spellhammer",
    );
    feed_at(
        &mut game_state,
        "10:10:10",
        "ECLIPTICA - now fighting boss: JimBringer(Clone) on phase: 0.9",
    );
    feed_at(&mut game_state, "10:10:20", "Dealing 5000 STRIKE damage");
    feed_at(
        &mut game_state,
        "10:11:00",
        "Boss JimBringer dead, personal damage dealt: ",
    );
    feed_at(
        &mut game_state,
        "10:11:05",
        "ECLIPTICA - now fighting boss: JimBringerPhase2(Clone) on phase: 0.9",
    );
    feed_at(&mut game_state, "10:12:00", "fading out music 0");
    assert!(matches!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::PhaseTransition { .. }
    ));

    let phase_three_spawn = feed_at(
        &mut game_state,
        "10:12:22",
        "ECLIPTICA - now fighting boss: JimBringerPhase3(Clone) on phase: 0.9",
    );
    feed_at(&mut game_state, "10:12:22", "fading out music 1");
    feed_at(
        &mut game_state,
        "10:12:22",
        "Boss JimBringerPhase2 dead, personal damage dealt: ",
    );
    feed_at(&mut game_state, "10:12:22", "fading out music 2");
    feed_at(&mut game_state, "10:12:23", IMMOBILE_TRUE);
    assert_eq!(
        game_state.music_cues.boss_cutscene,
        BossCutscene::Intro {
            since: phase_three_spawn,
            lock: IntroLock::Confirmed,
        }
    );
    assert!(game_state.is_boss_intro_at(phase_three_spawn + 128));
    assert!(!game_state.is_boss_death_cutscene_at(phase_three_spawn));

    feed_at(&mut game_state, "10:14:30", IMMOBILE_FALSE);
    assert_eq!(game_state.music_cues.boss_cutscene, BossCutscene::None);
    feed_at(&mut game_state, "10:14:31", "Dealing 9000 STRIKE damage");

    let death_start = feed_at(&mut game_state, "10:16:00", "fading out music 1");
    assert!(game_state.is_boss_death_cutscene_at(death_start));
    for step in 1u64..=39 {
        let secs = step * 3;
        let clock = format!("10:{:02}:{:02}", 16 + secs / 60, secs % 60);
        feed_at(&mut game_state, &clock, "fading out music 4");
        assert!(game_state.is_boss_death_cutscene_at(death_start + secs));
    }
    feed_at(&mut game_state, "10:18:00", "fading out music 6");
    assert!(game_state.is_boss_death_cutscene_at(death_start + 123));

    feed_at(
        &mut game_state,
        "10:18:03",
        "Boss JimBringerPhase3 dead, personal damage dealt: ",
    );
    assert!(game_state.boss.is_none());
    assert!(!game_state.is_boss_death_cutscene_at(death_start + 123));

    let ending_fade = feed_at(&mut game_state, "10:18:10", "fading out music 5");
    assert!(game_state.is_ending_fading_out_at(ending_fade));

    feed_at(&mut game_state, "10:18:15", "ECLIPTICA - now in lobby");
    assert_eq!(game_state.mode, Mode::Lobby);
    assert!(!game_state.is_ending_fading_out_at(ending_fade + 5));
}

#[test]
fn unlocked_phase_transition_spans_twenty_two_seconds_and_trailing_fades_ignore_zero_damage() {
    let mut game_state = start_fight("JimBringerPhase2");
    let fade_zero = feed_at(&mut game_state, "09:11:00", "fading out music 0");
    assert_eq!(
        game_state.boss_phase_transition_since_at(fade_zero + 22),
        Some(fade_zero)
    );
    assert_eq!(
        game_state.boss_phase_transition_since_at(fade_zero + 30),
        Some(fade_zero)
    );
    assert_eq!(
        game_state.boss_phase_transition_since_at(fade_zero + 31),
        None
    );

    feed_at(&mut game_state, "09:11:21", "Dealing 50 STRIKE damage");
    assert_eq!(game_state.music_cues.boss_cutscene, BossCutscene::None);

    let spawn = feed_at(
        &mut game_state,
        "09:11:22",
        "ECLIPTICA - now fighting boss: JimBringerPhase3(Clone) on phase: 0.9",
    );
    assert_eq!(game_state.music_cues.boss_cutscene, BossCutscene::None);
    feed_at(&mut game_state, "09:11:22", "fading out music 1");
    feed_at(&mut game_state, "09:11:22", "fading out music 2");
    assert!(!game_state.is_boss_death_cutscene_at(spawn));
    assert_eq!(game_state.music_cues.boss_cutscene, BossCutscene::None);
}

#[test]
fn late_pre_boss_fade_six_after_spawn_with_zero_damage_keeps_intro() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "10:00:00",
        "ECLIPTICA - now in stage: Stage_Hallow on phase: 0.5 as class: Spellhammer",
    );
    feed_at(&mut game_state, "10:00:58", IMMOBILE_TRUE);
    let spawn = feed_at(
        &mut game_state,
        "10:01:00",
        "ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.5",
    );
    assert!(game_state.is_boss_intro_at(spawn));
    feed_at(&mut game_state, "10:01:02", "fading out music 6");
    assert!(game_state.is_boss_intro_at(spawn + 2));
    assert!(!game_state.is_boss_death_cutscene_at(spawn + 2));

    let wipe_at = feed_at(&mut game_state, "10:01:16", "fading out music 6");
    assert!(!game_state.is_boss_intro_at(wipe_at));
    assert!(game_state.is_boss_death_cutscene_at(wipe_at));
}

#[test]
fn zero_damage_spectator_still_enters_death_on_fade_one_during_locked_intro() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "10:00:00",
        "ECLIPTICA - now in stage: Stage_Hallow on phase: 0.5 as class: Spellhammer",
    );
    feed_at(&mut game_state, "10:00:58", IMMOBILE_TRUE);
    let spawn = feed_at(
        &mut game_state,
        "10:01:00",
        "ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.5",
    );
    assert!(game_state.is_boss_intro_at(spawn + 10));
    let death_at = feed_at(&mut game_state, "10:02:00", "fading out music 1");
    assert!(!game_state.is_boss_intro_at(death_at));
    assert!(game_state.is_boss_death_cutscene_at(death_at));
}
