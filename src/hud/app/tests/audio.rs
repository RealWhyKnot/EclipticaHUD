use super::*;

#[test]
fn boss_music_follows_the_fight_and_respects_the_switch() {
    let mut app = headless();
    app.watch.path = Some(std::path::PathBuf::from("output_log.txt"));
    assert!(!app.flags.has(Flag::Music));
    assert_eq!(app.music_volume, crate::music::DEFAULT_VOLUME);
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade"
    ));
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4"
    ));
    app.drive_music();
    assert_eq!(app.music_track(), None);
    app.set_music(true);
    assert!(app.flags.has(Flag::Music));
    assert_eq!(app.music_track(), Some("_ysPpT7-f4o"));
    app.game_state.feed(&format!(
        "{LINE_PREFIX}Local controller dead, switching off."
    ));
    app.drive_music();
    assert_eq!(app.music_track(), Some("_ysPpT7-f4o"));
    app.game_state.feed(&format!(
        "{LINE_PREFIX}Boss Corus dead, personal damage dealt: "
    ));
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: CorusPhase2(Clone) on phase: 0.4"
    ));
    app.drive_music();
    assert_eq!(app.music_track(), Some("_ysPpT7-f4o"));
    app.set_music(false);
    assert_eq!(app.music_track(), None);
    app.set_music(true);
    assert_eq!(app.music_track(), Some("_ysPpT7-f4o"));
    assert!(app.set_music_volume(140));
    assert_eq!(app.music_volume, 100);
    assert!(!app.music_volume_wheel(WHEEL_DELTA));
    assert!(app.music_volume_wheel(-WHEEL_DELTA));
    assert_eq!(app.music_volume, 95);
    app.flags.set(Flag::VrcRunning, false);
    app.drive_music();
    assert_eq!(app.music_track(), None);
    assert!(!app.flags.has(Flag::MusicFailing));
}

#[test]
fn sound_volume_clamps_steps_and_tracks_slider() {
    let mut app = headless();
    assert_eq!(app.sound_volume, crate::hud::app::DEFAULT_SOUND_VOLUME);
    assert_eq!(app.sound_volume, 100);
    assert!(!app.is_hit_enabled(Hit::SoundVolume));
    app.activate(Hit::Settings);
    assert!(app.is_hit_enabled(Hit::SoundVolume));
    app.render();
    let (track_left, track_width) = app.renderer.sound_slider();
    let (volume_x, volume_y) = app
        .renderer
        .hit_center_px(Hit::SoundVolume.attr_name())
        .expect("sound volume");
    assert_eq!(app.enabled_hit(volume_x, volume_y), Some(Hit::SoundVolume));
    assert!(!app.activate(Hit::SoundVolume));
    assert!(app.sound_volume_at(track_left + track_width / 2));
    assert_eq!(app.sound_volume, 50);
    assert!(app.sound_volume_wheel(WHEEL_DELTA));
    assert_eq!(app.sound_volume, 55);
    assert!(app.sound_volume_wheel(-WHEEL_DELTA));
    assert_eq!(app.sound_volume, 50);
    assert!(app.set_sound_volume(140));
    assert_eq!(app.sound_volume, 100);
    assert!(!app.sound_volume_wheel(WHEEL_DELTA));
    assert!(app.set_sound_volume(0));
    assert!(!app.sound_volume_wheel(-WHEEL_DELTA));
}

#[test]
fn music_strip_resizes_window_and_rerolls_on_skip_click() {
    let mut app = headless();
    app.watch.path = Some(std::path::PathBuf::from("output_log.txt"));
    assert!(!app.flags.has(Flag::Music));
    assert_eq!(app.logical_height(), LOGICAL_HEIGHT);
    assert_eq!(app.renderer.height, LOGICAL_HEIGHT);
    assert!(!app.is_hit_enabled(Hit::MusicSkip));
    assert!(!app.is_hit_enabled(Hit::Info(Info::MusicTrack)));

    app.set_music(true);
    assert_eq!(app.logical_height(), main_logical_height(true));
    assert_eq!(app.renderer.height, main_logical_height(true));

    app.set_music(false);
    assert_eq!(app.logical_height(), LOGICAL_HEIGHT);
    assert_eq!(app.renderer.height, LOGICAL_HEIGHT);
    assert!(!app.is_hit_enabled(Hit::MusicSkip));
    assert!(!app.is_hit_enabled(Hit::Info(Info::MusicTrack)));

    app.set_music(true);
    assert_eq!(app.logical_height(), main_logical_height(true));
    assert_eq!(app.renderer.height, main_logical_height(true));
    assert!(!app.drive_music());
    assert!(!app.can_reroll_music());
    assert!(!app.is_hit_enabled(Hit::MusicSkip));
    app.render();
    let (skip_x, skip_y) = app
        .renderer
        .hit_center_px(Hit::MusicSkip.attr_name())
        .expect("music skip");
    assert_eq!(app.hover_hit(skip_x, skip_y), Some(Hit::MusicSkip));
    assert!(!app.activate(Hit::MusicSkip));

    app.game_state
        .feed(&format!("{LINE_PREFIX}ECLIPTICA - now in intermission"));
    assert!(app.drive_music());
    assert!(app.can_reroll_music());
    assert!(app.is_hit_enabled(Hit::MusicSkip));
    app.flags.set(Flag::SettingsOpen, true);
    assert!(app.is_hit_enabled(Hit::MusicSkip));
    assert!(app.is_hit_enabled(Hit::Info(Info::MusicTrack)));

    let before = app.music_track().expect("intermission track");
    assert!(app.activate(Hit::MusicSkip));
    let after = app.music_track().expect("rerolled track");
    assert_ne!(before, after);
    assert!(!app.drive_music());
}
