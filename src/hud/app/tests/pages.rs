use super::*;

#[test]
fn stage_table_toggles_follows_the_page_and_scrolls() {
    let mut app = headless();
    let stage = |index: u64| BossFight {
        name: "Stage_OuterHeven".into(),
        start_timestamp: 100 + index * 100,
        end_timestamp: Some(150 + index * 100),
        damage: 10 + index,
        ..Default::default()
    };
    app.game_state.runs.push(Run {
        start_timestamp: 100,
        end_timestamp: Some(5000),
        end: Some(RunEnd::Lost),
        stages: (0..20).map(stage).collect(),
        ..Default::default()
    });
    assert!(!app.is_hit_enabled(Hit::Stages));
    assert!(app.run_previous());
    assert!(app.is_hit_enabled(Hit::Stages));
    assert!(!app.is_hit_enabled(Hit::Splits));
    assert!(app.is_hit_enabled(Hit::Info(Info::Dealt(0))));
    assert!(app.activate(Hit::Stages));
    assert!(app.should_show_stages());
    assert!(app.is_hit_enabled(Hit::Splits));
    for info in [
        Info::Dealt(0),
        Info::LastKill,
        Info::Taken(1),
        Info::TopAttacks,
    ] {
        assert!(!app.is_hit_enabled(Hit::Info(info)), "{info:?}");
    }
    assert!(app.is_hit_enabled(Hit::Info(Info::Pages)));
    assert_eq!(app.split_top, 20 - SPLIT_ROWS);
    assert!(app.split_wheel(120));
    assert_eq!(app.split_top, 3);
    assert!(!app.split_wheel(60));
    assert!(app.split_wheel(60));
    assert_eq!(app.split_top, 0);
    assert!(!app.split_wheel(120));
    assert!(app.split_wheel(-1200));
    assert_eq!(app.split_top, 20 - SPLIT_ROWS);
    while app.group_previous() {}
    assert_eq!(app.split_top, 0);
    app.flags.set(Flag::SettingsOpen, true);
    assert!(!app.is_hit_enabled(Hit::Stages) && !app.is_hit_enabled(Hit::Splits));
    app.flags.set(Flag::SettingsOpen, false);
    assert!(app.run_next());
    assert!(!app.should_show_stages() && !app.is_hit_enabled(Hit::Splits));
    assert!(app.is_hit_enabled(Hit::Info(Info::Dealt(0))));
    assert!(app.run_previous());
    assert!(app.should_show_stages());
    assert_eq!(app.split_top, 20 - SPLIT_ROWS);
    assert!(app.activate(Hit::Stages));
    assert!(!app.should_show_stages());
    assert!(app.run_next());
    app.game_state.feed(&format!("{LINE_PREFIX}{FIRST_STAGE}"));
    assert!(app.is_live() && app.is_hit_enabled(Hit::Stages));
    assert!(app.activate(Hit::Stages));
    assert!(app.should_show_stages() && app.is_hit_enabled(Hit::Splits));
    assert!(!app.is_hit_enabled(Hit::Info(Info::LastHit)));
    app.split_track();
    assert_eq!((app.splits().len(), app.split_top), (1, 0));
}

#[test]
fn killed_boss_moves_to_previous_page() {
    let mut app = headless();
    app.game_state.feed(&format!("{LINE_PREFIX}{FIRST_STAGE}"));
    assert_eq!(app.group_pages(), 1);
    assert!(app.viewed_group().is_none());
    assert!(!app.is_hit_enabled(Hit::FightPrevious));
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Despair(Clone) on phase: 0"
    ));
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: DespairPhase2(Clone) on phase: 0"
    ));
    assert_eq!(app.group_pages(), 1);
    assert!(
        app.viewed_group()
            .is_some_and(|(index, page)| index == 0 && page == Page::Boss(0..2))
    );
    assert!(!app.is_hit_enabled(Hit::FightPrevious));
    app.game_state.feed(&format!(
        "{LINE_PREFIX}Boss DespairPhase2 dead, personal damage dealt: "
    ));
    app.game_state
        .feed(&format!("{LINE_PREFIX}STRIKE DMG: 100"));
    app.game_state
        .feed(&format!("{LINE_PREFIX}NON-STRIKE DMG: 0"));
    app.game_state
        .feed(&format!("{LINE_PREFIX}ECLIPTICA - now in intermission"));
    app.game_state.feed(&format!("{LINE_PREFIX}{SECOND_STAGE}"));
    assert_eq!(app.group_pages(), 2);
    assert!(app.is_live());
    assert!(app.viewed_group().is_none());
    assert!(app.is_hit_enabled(Hit::FightPrevious));
    assert!(app.group_previous());
    assert!(
        app.viewed_group()
            .is_some_and(|(index, page)| index == 0 && page == Page::Boss(0..2))
    );
    assert!(!app.group_previous());
    assert!(app.group_next());
    assert!(app.is_live());
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0"
    ));
    assert_eq!(app.group_pages(), 2);
    assert!(app.viewed_group().is_some_and(|(index, _)| index == 1));
    assert!(app.group_previous());
    assert!(app.viewed_group().is_some_and(|(index, _)| index == 0));
    assert!(app.group_next());
    assert!(app.is_live());
}

#[test]
fn token_warning_when_enemies_clear_with_tokens_missing() {
    let mut app = headless();
    let clock = std::cell::Cell::new(9 * 3600 + 13 * 60);
    let feed = |app: &mut App, message: &str| {
        let seconds = clock.get();
        let (hours, minutes, secs) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
        app.game_state.feed(&format!(
            "2026.09.07 {hours:02}:{minutes:02}:{secs:02} Debug      -  {message}"
        ))
    };
    let wait = |app: &mut App| {
        clock.set(clock.get() + crate::game::state::TOKEN_ALERT_SECS);
        feed(app, "waiting");
    };
    let spawn_stage = |app: &mut App, stage: &str| {
        for _ in 0..3 {
            feed(app, "spawn token, False, 0");
        }
        feed(app, stage);
    };
    feed(&mut app, "Retiring Enemy POOL ID0");
    spawn_stage(&mut app, SECOND_STAGE);
    feed(&mut app, "Initializing Enemy POOL ID0 as ENEMY ID 1");
    feed(&mut app, "Retiring Enemy POOL ID0");
    wait(&mut app);
    app.tick();
    assert!(app.warning_at.is_none());
    spawn_stage(&mut app, FIRST_STAGE);
    feed(&mut app, "ECLIPTICA saving SESSION ID 2505");
    feed(&mut app, "Initializing Enemy POOL ID0 as ENEMY ID 1");
    app.tick();
    assert!(app.warning_at.is_none());
    feed(&mut app, "Retiring Enemy POOL ID0");
    app.tick();
    assert!(app.warning_at.is_none());
    wait(&mut app);
    let tick = app.tick();
    assert!(app.warning_at.is_some());
    assert_eq!(tick.timer_ms, Some(ANIMATION_MS));
    app.warning_at = None;
    app.tick();
    assert!(app.warning_at.is_none());
    feed(&mut app, "Initializing Enemy POOL ID3 as ENEMY ID 1");
    feed(&mut app, "Retiring Enemy POOL ID3");
    feed(&mut app, "Initializing Enemy POOL ID3 as ENEMY ID 1");
    wait(&mut app);
    app.tick();
    assert!(app.warning_at.is_none());
    feed(&mut app, "Retiring Enemy POOL ID3");
    wait(&mut app);
    app.tick();
    assert!(app.warning_at.is_some());
    app.warning_at = None;
    feed(&mut app, "Initializing Enemy POOL ID3 as ENEMY ID 1");
    for _ in 0..2 {
        feed(&mut app, "ECLIPTICA saving SESSION ID 2505");
    }
    feed(&mut app, "Retiring Enemy POOL ID3");
    wait(&mut app);
    app.tick();
    assert!(app.warning_at.is_none());
}

#[test]
fn timer_settles_after_animation() {
    let mut app = headless();
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now in stage: Stage_Test on phase: 0.5 as class: Blade"
    ));
    let tick = app.tick();
    assert!(tick.redraw.is_main_dirty);
    assert_eq!(tick.timer_ms, Some(ANIMATION_MS));
    for _ in 0..200 {
        if app.tick().timer_ms == Some(1000) {
            assert_eq!(app.progress_shown, 0.5);
            return;
        }
    }
    panic!("animation never settled");
}

#[test]
fn live_run_redraws_every_tick() {
    fn settled(app: &mut App) -> Tick {
        for _ in 0..200 {
            if app.tick().timer_ms.is_none() && app.timer_ms == 1000 {
                return app.tick();
            }
        }
        panic!("animation never settled");
    }
    let mut app = headless();
    app.game_state.feed(&format!("{LINE_PREFIX}{FIRST_STAGE}"));
    assert!(settled(&mut app).redraw.is_main_dirty);
    app.game_state
        .feed(&format!("{LINE_PREFIX}ECLIPTICA - now in intermission"));
    assert!(settled(&mut app).redraw.is_main_dirty);
    app.game_state
        .feed(&format!("{LINE_PREFIX}ECLIPTICA - now in lobby"));
    assert!(!settled(&mut app).redraw.is_main_dirty);
}

#[test]
fn tooltip_after_hover_delay() {
    let mut app = headless();
    app.tick();
    assert!(app.set_hover(Some(Hit::Log)));
    assert!(!app.set_hover(Some(Hit::Log)));
    assert_eq!(app.tip(), None);
    let tick = app.tick();
    assert_eq!(tick.timer_ms, Some(ANIMATION_MS));
    std::thread::sleep(std::time::Duration::from_millis(500));
    let tick = app.tick();
    assert_eq!(app.tip(), Some(Hit::Log));
    assert!(tick.redraw.is_main_dirty);
    assert_eq!(tick.timer_ms, Some(1000));
    assert!(!app.tick().redraw.is_main_dirty);
    assert!(app.set_hover(None));
    assert_eq!(app.tip(), None);
    app.log_open();
    assert!(app.log_set_hover(Some(LogHit::Close)));
    assert_eq!(app.log_tip(), None);
    app.tick();
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert!(app.tick().redraw.is_log_dirty);
    assert_eq!(app.log_tip(), Some(LogHit::Close));
    assert!(!app.tick().redraw.is_log_dirty);
}

#[test]
fn taken_pulse_only_after_first_tick() {
    let mut app = headless();
    app.game_state.feed(&format!(
        "{LINE_PREFIX}damage has been taken: 5, from source: "
    ));
    app.tick();
    assert!(app.taken_flash_at.is_none());
    app.game_state.feed(&format!(
        "{LINE_PREFIX}damage has been taken: 5, from source: "
    ));
    let tick = app.tick();
    assert!(app.taken_flash_at.is_some());
    assert!(
        tick.timer_ms
            .is_none_or(|milliseconds| milliseconds == ANIMATION_MS)
    );
    assert_eq!(app.timer_ms, ANIMATION_MS);
    assert!(app.taken_shown > 0.0);
}

#[test]
fn log_scroll_filter_and_fade() {
    let mut app = headless();
    for index in 0..60 {
        app.game_state.feed(&format!(
            "2026.09.07 09:12:{:02} Debug      -  damage has been taken: 1, from source: ",
            index % 60
        ));
    }
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0"
    ));
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ownership of Yuki transferred to Alice"
    ));
    let tick = app.tick();
    assert!(!tick.redraw.is_log_dirty);
    assert!(app.activate(Hit::Log));
    assert!(app.log.is_visible);
    assert_eq!(app.log.alpha, 0);
    let tick = app.tick();
    assert!(tick.redraw.is_log_dirty);
    assert_eq!(app.log.rows, 62);
    let max = timeline::max_scroll(62, Renderer::body_height());
    app.log_wheel(-WHEEL_DELTA * 100);
    assert_eq!(app.log.scroll, max);
    app.log_wheel(WHEEL_DELTA / 2);
    assert_eq!(app.log.scroll, max);
    app.log_wheel(WHEEL_DELTA / 2);
    assert_eq!(
        app.log.scroll,
        max - 3.0 * crate::numeric::to_f32(timeline::ROW_HEIGHT)
    );
    app.log_press(LogHit::Tab(Filter::Targets), 0);
    assert_eq!(app.log.scroll, 0.0);
    assert_eq!(app.log.rows, 2);
    app.log_press(LogHit::Tab(Filter::All), 0);
    app.log_wheel(-WHEEL_DELTA * 100);
    app.log.scroll_shown = app.log.scroll;
    app.log_press(LogHit::Thumb, 100);
    app.log_drag_to(-5000);
    assert_eq!(app.log.scroll, 0.0);
    app.log_release();
    assert!(app.log.drag.is_none());
    app.game_state.log_rotated();
    app.tick();
    assert_eq!(app.log.rows, 0);
    assert_eq!(app.log.scroll, 0.0);
    std::thread::sleep(std::time::Duration::from_millis(220));
    app.tick();
    assert_eq!(app.log.alpha, 255);
    app.log_press(LogHit::Close, 0);
    assert!(!app.log.is_visible);
}

#[test]
fn update_prompt_is_modal_and_waits_for_boss_fights() {
    let mut app = headless();
    let center = |bounds: (i32, i32, i32, i32)| (bounds.0 + bounds.2 / 2, bounds.1 + bounds.3 / 2);
    let (now_x, now_y) = center(UPDATE_NOW_HIT);
    let (mute_x, mute_y) = center(MUTE_HIT);
    assert!(!app.is_prompt_shown());
    assert_ne!(app.enabled_hit(now_x, now_y), Some(Hit::UpdateNow));
    app.badge = Badge::Ready("v2026.10.29.0".into());
    assert!(!app.is_prompt_shown());
    assert!(app.activate(Hit::Update));
    assert!(app.is_prompt_shown());
    assert_eq!(app.enabled_hit(now_x, now_y), Some(Hit::UpdateNow));
    let (skip_x, skip_y) = center(UPDATE_SKIP_HIT);
    assert_eq!(app.enabled_hit(skip_x, skip_y), Some(Hit::UpdateSkip));
    let (later_x, later_y) = center(UPDATE_LATER_HIT);
    assert_eq!(app.enabled_hit(later_x, later_y), Some(Hit::UpdateLater));
    assert_eq!(app.enabled_hit(LOGICAL_WIDTH - 1, 0), Some(Hit::Close));
    assert_eq!(app.enabled_hit(240, 10), None);
    assert_eq!(app.enabled_hit(210, 10), Some(Hit::Party));
    assert_eq!(app.enabled_hit(300, app.logical_height() - 20), None);
    for hit in [
        Hit::Settings,
        Hit::Mute,
        Hit::RunPrevious,
        Hit::Info(Info::Boss),
    ] {
        assert!(!app.is_hit_enabled(hit));
    }
    assert!(app.activate(Hit::UpdateLater));
    assert!(!app.is_prompt_shown());
    assert_eq!(
        app.enabled_hit(300, app.logical_height() - 20),
        Some(Hit::Update)
    );
    app.activate(Hit::Update);
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.1"
    ));
    assert!(!app.is_prompt_shown());
    assert_ne!(app.enabled_hit(now_x, now_y), Some(Hit::UpdateNow));
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ownership of Kakarot transferred to Alice"
    ));
    assert_eq!(app.enabled_hit(mute_x, mute_y), Some(Hit::Mute));
    app.game_state.feed(&format!(
        "{LINE_PREFIX}Boss Kakarot dead, personal damage dealt: "
    ));
    assert!(app.is_prompt_shown());
    app.badge = Badge::Installing("v2026.10.29.0".into());
    assert!(app.is_prompt_shown());
    assert_eq!(app.enabled_hit(now_x, now_y), None);
    assert_eq!(app.enabled_hit(skip_x, skip_y), None);
    assert_eq!(app.enabled_hit(later_x, later_y), Some(Hit::UpdateLater));
    assert!(app.activate(Hit::UpdateLater));
    assert!(!app.is_prompt_shown());
    assert!(app.is_hit_enabled(Hit::Settings));
    assert_eq!(
        app.enabled_hit(300, app.logical_height() - 20),
        Some(Hit::Update)
    );
    assert!(app.activate(Hit::Update));
    assert!(app.is_prompt_shown());
    app.badge = Badge::Failed("v2026.10.29.0".into());
    assert_eq!(app.enabled_hit(now_x, now_y), Some(Hit::UpdateNow));
    assert_eq!(app.enabled_hit(skip_x, skip_y), None);
}

#[test]
fn update_restart_waits_for_boss_fights() {
    let mut app = headless();
    assert!(app.can_restart());
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.1"
    ));
    assert!(!app.can_restart());
    app.game_state.feed(&format!(
        "{LINE_PREFIX}Boss Kakarot dead, personal damage dealt: "
    ));
    assert!(app.can_restart());
}

#[test]
fn usage_question_waits_its_turn_and_saves_the_answer() {
    let center = |bounds: (i32, i32, i32, i32)| (bounds.0 + bounds.2 / 2, bounds.1 + bounds.3 / 2);
    let (yes_x, yes_y) = center(USAGE_YES_HIT);
    let (refuse_x, refuse_y) = center(USAGE_NO_HIT);
    let mut app = headless();
    assert!(!app.is_usage_prompt_shown());
    assert_ne!(app.enabled_hit(yes_x, yes_y), Some(Hit::UsageYes));
    app.flags.set(Flag::UsageAsk, true);
    assert!(app.is_usage_prompt_shown());
    assert_eq!(app.enabled_hit(yes_x, yes_y), Some(Hit::UsageYes));
    assert_eq!(app.enabled_hit(refuse_x, refuse_y), Some(Hit::UsageNo));
    assert_eq!(app.enabled_hit(LOGICAL_WIDTH - 1, 0), Some(Hit::Close));
    assert_eq!(app.enabled_hit(210, 10), Some(Hit::Party));
    assert_eq!(app.enabled_hit(240, 10), None);
    for hit in [
        Hit::Settings,
        Hit::Usage,
        Hit::RunPrevious,
        Hit::Info(Info::Boss),
    ] {
        assert!(!app.is_hit_enabled(hit));
    }
    app.badge = Badge::Ready("v2026.10.29.0".into());
    app.activate(Hit::Update);
    assert!(app.is_prompt_shown());
    assert!(!app.is_usage_prompt_shown());
    assert!(!app.is_hit_enabled(Hit::UsageYes));
    app.activate(Hit::UpdateLater);
    assert!(app.is_usage_prompt_shown());
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.1"
    ));
    assert!(!app.is_usage_prompt_shown());
    assert_ne!(app.enabled_hit(yes_x, yes_y), Some(Hit::UsageYes));
    app.game_state.feed(&format!(
        "{LINE_PREFIX}Boss Kakarot dead, personal damage dealt: "
    ));
    assert!(app.is_usage_prompt_shown());
    assert!(app.activate(Hit::UsageYes));
    assert!(app.flags.has(Flag::Usage));
    assert!(!app.flags.has(Flag::UsageAsk));
    assert!(!app.is_usage_prompt_shown());

    let mut app = headless();
    app.flags.set(Flag::UsageAsk, true);
    assert!(app.activate(Hit::UsageNo));
    assert!(!app.flags.has(Flag::Usage));
    assert!(!app.flags.has(Flag::UsageAsk));
    assert!(!crate::usage::IS_ENABLED.load(std::sync::atomic::Ordering::Relaxed));
    assert!(app.is_hit_enabled(Hit::Settings));
}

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
    let (track_left, track_width) = app.renderer.sound_slider();
    let center = crate::hud::render::SOUND_VOLUME_HIT;
    assert_eq!(
        app.enabled_hit(
            center.0 + center.2 / 2,
            center.1 + BODY_OFFSET_Y + center.3 / 2
        ),
        Some(Hit::SoundVolume)
    );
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
    assert_eq!(
        app.hover_hit(MUSIC_SKIP_HIT.0 + 4, MUSIC_SKIP_HIT.1 + 4),
        Some(Hit::MusicSkip)
    );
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
