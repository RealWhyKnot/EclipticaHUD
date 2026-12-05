use super::*;

#[test]
fn flash_on_target_change() {
    let mut app = headless();
    assert!(app.flags.has(Flag::Sound));
    let tick = app.tick();
    assert!(!tick.redraw.is_main_dirty);
    assert_eq!(tick.timer_ms, None);
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.1"
    ));
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ownership of Kakarot transferred to Alice"
    ));
    let tick = app.tick();
    assert!(tick.redraw.is_main_dirty);
    assert_eq!(tick.timer_ms, Some(ANIMATION_MS));
    assert!(app.flash_at.is_some());
    app.game_state.feed(&format!(
        "{LINE_PREFIX}Boss Kakarot dead, personal damage dealt: "
    ));
    app.tick();
}

#[test]
fn scale_fits_the_screen() {
    assert_eq!(
        fit_scale(96, (LOGICAL_WIDTH, LOGICAL_HEIGHT), (1920, 1040)),
        1.6
    );
    assert_eq!(
        fit_scale(96, (LOGICAL_WIDTH, LOGICAL_HEIGHT), (3440, 1400)),
        MAX_SCALE
    );
    assert_eq!(
        fit_scale(144, (LOGICAL_WIDTH, LOGICAL_HEIGHT), (1920, 1040)),
        1.0
    );
    assert_eq!(
        fit_scale(96, (LOGICAL_WIDTH, LOGICAL_HEIGHT), (200, 200)),
        MIN_SCALE
    );
    for dpi in [96, 120, 144, 168, 192] {
        for work in [(1280, 680), (1920, 1040), (2560, 1400), (3440, 1400)] {
            let scale = fit_scale(dpi, (LOGICAL_WIDTH, LOGICAL_HEIGHT), work);
            let renderer = Renderer::new(
                crate::numeric::to_u32((crate::numeric::to_f32(dpi) * scale).round()),
                LOGICAL_WIDTH,
                LOGICAL_HEIGHT,
            );
            assert!(
                scale <= MIN_SCALE || renderer.height <= work.1,
                "{dpi} {work:?} {scale}"
            );
            if scale < MAX_SCALE {
                let up = ((scale + 0.1) * 10.0).round() / 10.0;
                let renderer = Renderer::new(
                    crate::numeric::to_u32((crate::numeric::to_f32(dpi) * up).round()),
                    LOGICAL_WIDTH,
                    LOGICAL_HEIGHT,
                );
                assert!(
                    renderer.height > work.1 || renderer.width > work.0,
                    "{dpi} {work:?} {up}"
                );
            }
        }
    }
}

#[test]
fn scale_stops_where_the_screen_ends() {
    let mut app = headless();
    let base = app.renderer.height;
    app.activate(Hit::Settings);
    app.set_scale(MAX_SCALE);
    assert!(app.set_scale_limit(1.6));
    assert_eq!(app.scale, MAX_SCALE);
    assert!((app.shown_scale() - 1.6).abs() < 0.001);
    assert_eq!(
        app.renderer.height,
        Renderer::new(154, LOGICAL_WIDTH, app.logical_height()).height
    );
    assert!(!app.is_hit_enabled(Hit::ScaleUp));
    assert!(!app.activate(Hit::ScaleUp));
    assert!(app.activate(Hit::ScaleDown));
    assert!((app.scale - 1.5).abs() < 0.001);
    assert!(app.activate(Hit::ScaleUp));
    assert!((app.scale - 1.6).abs() < 0.001);
    assert!(!app.set_scale_limit(1.8));
    app.set_scale(MAX_SCALE);
    assert!(app.set_scale_limit(MAX_SCALE));
    assert_eq!(app.renderer.height, base * 2);
    assert!(!app.set_scale_limit(MAX_SCALE));
}

#[test]
fn each_window_keeps_its_own_dpi() {
    let mut app = headless();
    app.log.dpi = 144;
    app.rescale();
    assert_eq!(app.renderer.width, LOGICAL_WIDTH);
    assert_eq!(app.log.renderer.width, LOG_WIDTH * 3 / 2);
    assert_eq!(app.party_window.renderer.width, PARTY_WIDTH);
    app.set_scale(2.0);
    assert_eq!(app.log.renderer.width, LOG_WIDTH * 3);
    assert_eq!(app.party_window.renderer.width, PARTY_WIDTH * 2);
}

#[test]
fn settings_steps_and_clamps() {
    let mut app = headless();
    let base = app.renderer.width;
    assert!(!app.is_hit_enabled(Hit::ScaleUp));
    assert!(app.is_hit_enabled(Hit::Mute) || app.game_state.boss.is_none());
    assert!(app.activate(Hit::Settings));
    assert!(app.flags.has(Flag::SettingsOpen));
    assert!(!app.is_hit_enabled(Hit::Mute));
    assert!(!app.is_hit_enabled(Hit::Info(Info::Boss)));
    assert!(!app.is_hit_enabled(Hit::AlphaUp));
    assert!(app.is_hit_enabled(Hit::AlphaDown));
    assert!(app.activate(Hit::ScaleUp));
    assert!((app.scale - 1.1).abs() < 0.001);
    assert!(app.renderer.width > base);
    assert!(app.log.renderer.width > LOG_WIDTH);
    for _ in 0..20 {
        app.activate(Hit::ScaleUp);
    }
    assert_eq!(app.scale, MAX_SCALE);
    assert!(!app.is_hit_enabled(Hit::ScaleUp));
    assert!(!app.activate(Hit::ScaleUp));
    assert_eq!(app.renderer.width, base * 2);
    for _ in 0..20 {
        app.activate(Hit::ScaleDown);
    }
    assert_eq!(app.scale, MIN_SCALE);
    assert_eq!(app.renderer.width, base / 2);
    assert!(!app.is_hit_enabled(Hit::ScaleDown));
    for _ in 0..10 {
        app.activate(Hit::AlphaDown);
    }
    assert_eq!(app.alpha, MIN_ALPHA);
    assert!(!app.activate(Hit::AlphaDown));
    assert!(app.activate(Hit::AlphaUp));
    assert_eq!(app.alpha, MIN_ALPHA + ALPHA_STEP);
    assert_eq!(app.alpha_byte(), 102);
    assert_eq!(app.game_state.effective_window(), 10);
    assert!(app.is_hit_enabled(Hit::WindowUp) && app.is_hit_enabled(Hit::WindowDown));
    assert!(app.activate(Hit::WindowUp));
    assert_eq!(app.game_state.effective_window(), 15);
    for _ in 0..10 {
        app.activate(Hit::WindowUp);
    }
    assert_eq!(app.game_state.effective_window(), 30);
    assert!(!app.is_hit_enabled(Hit::WindowUp));
    assert!(!app.activate(Hit::WindowUp));
    for _ in 0..20 {
        app.activate(Hit::WindowDown);
    }
    assert_eq!(app.game_state.effective_window(), 3);
    assert!(!app.activate(Hit::WindowDown));
    app.set_window(12);
    assert_eq!(app.game_state.effective_window(), 12);
    assert!(app.activate(Hit::WindowDown));
    assert_eq!(app.game_state.effective_window(), 10);
    app.set_window(99);
    assert_eq!(app.game_state.effective_window(), 30);
    assert!(!app.is_hit_enabled(Hit::Info(Info::LastKill)));
    app.set_scale(9.0);
    assert_eq!(app.scale, MAX_SCALE);
    app.set_alpha(0);
    assert_eq!(app.alpha, MIN_ALPHA);
    assert!(app.activate(Hit::Settings));
    assert!(!app.flags.has(Flag::SettingsOpen));
    assert!(!app.is_hit_enabled(Hit::ScaleDown));
}

#[test]
fn empty_state_has_one_page() {
    let mut app = headless();
    assert_eq!(app.pages(), 1);
    assert_eq!(app.viewed_page(), 0);
    assert!(app.viewed_run().is_none());
    assert!(!app.is_hit_enabled(Hit::RunPrevious));
    assert!(!app.run_previous());
    assert_eq!(app.log_rows(), 0);
    app.game_state.feed(&format!("{LINE_PREFIX}{FIRST_STAGE}"));
    app.game_state
        .feed(&format!("{LINE_PREFIX}ECLIPTICA - now in lobby"));
    app.game_state.feed(&format!("{LINE_PREFIX}{SECOND_STAGE}"));
    assert_eq!(app.pages(), 2);
    assert!(app.run_previous());
    app.game_state
        .feed(&format!("{LINE_PREFIX}ECLIPTICA - now in lobby"));
    assert_eq!(app.selected_run, Some(0));
    assert_eq!(app.pages(), 3);
    assert!(app.run_next());
    assert_eq!(app.selected_run, Some(1));
    assert!(app.run_next());
    assert_eq!(app.selected_run, None);
}

#[test]
fn environment_and_clock() {
    let mut app = headless();
    assert_eq!(app.environment(), Environment::InWorld);
    app.game_state.feed(&format!("{LINE_PREFIX}{FIRST_STAGE}"));
    app.tick();
    let timestamp = app.last_timestamp;
    app.last_timestamp_at = Instant::now();
    assert_eq!(app.now(), timestamp);
    app.last_timestamp_at = Instant::now()
        .checked_sub(std::time::Duration::from_secs(600))
        .unwrap();
    assert_eq!(app.now(), timestamp + 600);
    app.last_timestamp_at = Instant::now()
        .checked_sub(std::time::Duration::from_secs(10))
        .unwrap();
    assert_eq!(app.now(), timestamp + 10);
    app.game_state.feed(&format!(
        "{LINE_PREFIX}[Behaviour] Entering Room: Sky Dream"
    ));
    assert_eq!(app.environment(), Environment::NotInWorld);
    assert_eq!(app.now(), timestamp);
    assert!(app.game_state.runs[0].end_timestamp.is_some());
    assert_eq!(app.pages(), 2);
    assert_eq!(app.log_rows(), 0);
    app.flags.set(Flag::VrcRunning, false);
    assert_eq!(app.environment(), Environment::NoVrchat);
    let tick = app.tick();
    assert!(tick.redraw.is_main_dirty);
    assert!(!app.tick().redraw.is_main_dirty);
}

#[test]
fn backfill_reads_all_but_newest() {
    let directory = std::env::temp_dir().join(format!("ehud_backfill_{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let first_log = directory.join("output_log_2026-01-01_00-00-00.txt");
    std::fs::write(
        &first_log,
        format!("2026.01.01 10:00:00 Debug      -  {FIRST_STAGE}\r\n"),
    )
    .unwrap();
    let second_log = directory.join("output_log_2026-01-02_00-00-00.txt");
    std::fs::write(
        &second_log,
        format!("2026.01.02 10:00:00 Debug      -  {SECOND_STAGE}\n"),
    )
    .unwrap();
    let future = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    std::fs::File::options()
        .write(true)
        .open(&second_log)
        .unwrap()
        .set_modified(future)
        .unwrap();
    let mut game_state = GameState::default();
    archive::backfill(&mut game_state, Some(&directory), None);
    assert_eq!(game_state.runs.len(), 1);
    assert!(game_state.runs[0].end_timestamp.is_some());
    assert_eq!(game_state.runs[0].class, "Blade");
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn rotation_in_tick_closes_run() {
    let directory = std::env::temp_dir().join(format!("ehud_rotate_{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let first_log = directory.join("output_log_2026-01-01_00-00-00.txt");
    std::fs::write(
        &first_log,
        format!("2026.01.01 10:00:00 Debug      -  {FIRST_STAGE}\n"),
    )
    .unwrap();
    let mut app = App::new(96);
    app.watch = LogWatch::for_directory(directory.clone());
    app.tick();
    assert_eq!(app.game_state.runs.len(), 1);
    assert!(app.game_state.runs[0].end_timestamp.is_none());
    let second_log = directory.join("output_log_2026-01-02_00-00-00.txt");
    std::fs::write(
        &second_log,
        format!("2026.01.02 10:00:00 Debug      -  {SECOND_STAGE}\n"),
    )
    .unwrap();
    let future = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    std::fs::File::options()
        .write(true)
        .open(&second_log)
        .unwrap()
        .set_modified(future)
        .unwrap();
    app.tick();
    assert_eq!(app.game_state.runs.len(), 1);
    assert!(app.game_state.runs[0].end_timestamp.is_some());
    app.tick();
    assert_eq!(app.game_state.runs.len(), 2);
    assert_eq!(app.game_state.runs[1].class, "Twinmage");
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn closing_a_run_truncates_the_wal() {
    let directory = std::env::temp_dir().join(format!("ehud_wal_close_{}", std::process::id()));
    let logs = directory.join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    let wal = directory.join("history.db-wal");
    let wal_len = || std::fs::metadata(&wal).map_or(0, |file_info| file_info.len());
    let mut app = App::new(96);
    app.set_history(crate::history::History::open(&directory.join("history.db")));
    app.watch = LogWatch::for_directory(logs.clone());
    let first_log = logs.join("output_log_2026-01-01_00-00-00.txt");
    std::fs::write(
        &first_log,
        format!("2026.01.01 10:00:00 Debug      -  {FIRST_STAGE}\n"),
    )
    .unwrap();
    app.tick();
    assert!(app.game_state.live_run().is_some());
    assert!(wal_len() > 0);
    std::fs::OpenOptions::new()
        .append(true)
        .open(&first_log)
        .unwrap()
        .write_all(format!("2026.01.01 10:00:05 Debug      -  {FIRST_STAGE}\n").as_bytes())
        .unwrap();
    app.tick();
    assert!(app.game_state.live_run().is_some());
    assert!(wal_len() > 0);
    let second_log = logs.join("output_log_2026-01-02_00-00-00.txt");
    std::fs::write(&second_log, "").unwrap();
    app.tick();
    assert!(app.game_state.runs[0].end_timestamp.is_some());
    assert_eq!(wal_len(), 0);
    drop(app);
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn navigation() {
    let mut app = headless();
    app.game_state.feed(&format!("{LINE_PREFIX}{FIRST_STAGE}"));
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0"
    ));
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: YukiPhase2(Clone) on phase: 0"
    ));
    app.game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0"
    ));
    app.game_state
        .feed(&format!("{LINE_PREFIX}ECLIPTICA - now in lobby"));
    assert_eq!(app.pages(), 2);
    assert_eq!(app.viewed_page(), 1);
    assert!(app.viewed_run().is_none());
    assert!(app.is_hit_enabled(Hit::RunPrevious));
    assert!(!app.is_hit_enabled(Hit::RunNext));
    assert!(app.run_previous());
    assert_eq!(app.selected_run, Some(0));
    assert!(
        app.viewed_run()
            .is_some_and(|(index, run)| index == 0 && run.fights.len() == 3)
    );
    assert!(app.run_next());
    assert!(app.is_live() && app.selected_run.is_none());
    assert!(app.viewed_run().is_none());
    app.game_state.feed(&format!("{LINE_PREFIX}{SECOND_STAGE}"));
    assert_eq!(app.game_state.runs.len(), 2);
    assert_eq!(app.pages(), 2);
    assert!(app.viewed_run().is_some_and(|(index, _)| index == 1));
    assert!(app.is_live());
    assert!(!app.run_next());
    assert!(!app.group_next());
    assert!(!app.is_hit_enabled(Hit::RunNext));
    assert!(app.is_hit_enabled(Hit::RunPrevious));
    assert!(app.run_previous());
    assert_eq!(app.selected_run, Some(0));
    let (group_index, page) = app.viewed_group().unwrap();
    assert_eq!((group_index, page), (1, Page::Boss(2..3)));
    assert!(app.group_previous());
    let (group_index, page) = app.viewed_group().unwrap();
    assert_eq!((group_index, page), (0, Page::Boss(0..2)));
    assert!(!app.group_previous());
    assert!(app.group_next());
    assert_eq!(app.selected_group, None);
    assert!(app.run_next());
    assert!(app.is_live());
    assert!(!app.is_hit_enabled(Hit::Mute));
    assert!(app.is_hit_enabled(Hit::Log));
    assert!(app.flags.has(Flag::Topmost));
    assert!(app.activate(Hit::Pin));
    assert!(!app.flags.has(Flag::Topmost));
    assert!(!app.flags.has(Flag::Discord));
    assert!(!app.is_hit_enabled(Hit::Discord));
    app.flags.set(Flag::SettingsOpen, true);
    assert!(app.is_hit_enabled(Hit::Discord));
    assert!(app.activate(Hit::Discord));
    assert!(app.flags.has(Flag::Discord) && app.presence.is_some());
    assert!(app.activate(Hit::Discord));
    assert!(!app.flags.has(Flag::Discord));
    app.flags.set(Flag::SettingsOpen, false);
    assert!(app.is_hit_enabled(Hit::Info(Info::LastHit)));
    assert!(!app.is_hit_enabled(Hit::Info(Info::Result)));
    assert!(app.run_previous());
    assert!(!app.is_hit_enabled(Hit::Info(Info::LastHit)));
    assert!(app.is_hit_enabled(Hit::Info(Info::Result)));
}

#[test]
fn volume_wheel_accumulates_wheel_delta_sub_detents() {
    let mut app = headless();
    assert_eq!(app.sound_volume, 100);
    assert!(!app.sound_volume_wheel(-40));
    assert_eq!(app.sound_volume, 100);
    assert!(!app.sound_volume_wheel(-40));
    assert_eq!(app.sound_volume, 100);
    assert!(app.sound_volume_wheel(-40));
    assert_eq!(app.sound_volume, 95);
    assert!(!app.sound_volume_wheel(60));
    assert!(!app.sound_volume_wheel(-60));
    assert_eq!(app.sound_volume, 95);
    assert!(app.sound_volume_wheel(240));
    assert_eq!(app.sound_volume, 100);
    assert!(!app.sound_volume_wheel(120));

    app.set_music_volume(50);
    assert!(!app.music_volume_wheel(60));
    assert_eq!(app.music_volume, 50);
    assert!(app.music_volume_wheel(60));
    assert_eq!(app.music_volume, 55);
    assert!(app.music_volume_wheel(-240));
    assert_eq!(app.music_volume, 45);
}

#[test]
fn music_mute_and_settings_vr_and_cache_controls_work() {
    let mut app = headless();
    app.watch.path = Some(std::path::PathBuf::from("output_log.txt"));
    app.set_music(true);
    let height = app.logical_height();
    assert!(app.is_hit_enabled(Hit::MusicMute));
    assert!(!app.flags.has(Flag::MusicMuted));
    assert!(app.activate(Hit::MusicMute));
    assert!(app.flags.has(Flag::Music));
    assert!(app.flags.has(Flag::MusicMuted));
    assert_eq!(app.logical_height(), height);
    assert!(app.activate(Hit::MusicMute));
    assert!(!app.flags.has(Flag::MusicMuted));

    app.activate(Hit::Settings);
    assert!(!app.is_hit_enabled(Hit::MusicCacheClear));
    assert!(!app.activate(Hit::MusicCacheClear));
    app.render();
    let (clear_x, clear_y) = app
        .renderer
        .hit_center_px(Hit::MusicCacheClear.attr_name())
        .expect("music cache clear");
    assert_eq!(app.hover_hit(clear_x, clear_y), Some(Hit::MusicCacheClear));

    assert_eq!(
        app.vr_config(),
        crate::vr::VrConfig {
            hand: crate::vr::Hand::Left,
            place: crate::vr::Place::Back,
        }
    );
    assert!(app.is_hit_enabled(Hit::VrHand));
    assert!(app.is_hit_enabled(Hit::VrPlace));
    assert!(app.activate(Hit::VrHand));
    assert_eq!(app.vr_config().hand, crate::vr::Hand::Right);
    assert!(app.activate(Hit::VrHand));
    assert_eq!(app.vr_config().hand, crate::vr::Hand::Left);
    assert!(app.activate(Hit::VrPlace));
    assert_eq!(app.vr_config().place, crate::vr::Place::Inside);
    assert!(app.activate(Hit::VrPlace));
    assert_eq!(app.vr_config().place, crate::vr::Place::Old);
    assert!(app.activate(Hit::VrPlace));
    assert_eq!(app.vr_config().place, crate::vr::Place::Back);
}

#[test]
fn party_mode_toggle_and_copy_feedback_work() {
    let mut app = headless();
    assert!(!app.is_party_copied());
    assert!(!app.party_activate(crate::hud::render::PartyHit::Copy));
    assert!(app.party_activate(crate::hud::render::PartyHit::Mode));
    assert_eq!(app.party.pane().mode, crate::hud::render::DamageMode::Boss);
    assert!(app.party_activate(crate::hud::render::PartyHit::Mode));
    assert_eq!(app.party.pane().mode, crate::hud::render::DamageMode::Total);
}
