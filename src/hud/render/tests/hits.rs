use super::*;

#[test]
fn hit_test_regions() {
    let (game_state, now) = fight_log(15, false);
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let viewport = viewport_rect(&renderer);
    let test_frame = Frame {
        now,
        pages: 2,
        view_page: 1,
        view_run: Some(0),
        view_group: None,
        group_pages: 2,
        update: Badge::Ready("v2026.10.29.0".to_string()),
        ..frame()
    };
    renderer.draw_main(&game_state, &test_frame);

    let closed =
        |point_x, point_y| renderer.hit_test_where(point_x, point_y, |hit| !is_settings_hit(hit));
    let boss_card = selector_rect(&renderer, ".boss-card").expect("boss card");
    let mute_rect = id_rect(&renderer, "hit-mute").expect("mute rect");
    assert!(
        mute_rect.inside(boss_card),
        "{mute_rect:?} vs {boss_card:?}"
    );
    let (mute_x, mute_y) = renderer.hit_center_px("mute").expect("mute center");
    assert_eq!(closed(mute_x, mute_y), Some(Hit::Mute));

    let toolbar = [Hit::Party, Hit::Settings, Hit::Pin, Hit::Log, Hit::Close];
    let mut toolbar_rects = Vec::new();
    for hit in toolbar {
        let rect = id_rect(&renderer, &format!("hit-{}", hit.attr_name())).expect("toolbar rect");
        assert!(rect.inside(viewport), "{hit:?}");
        let (center_x, center_y) = renderer
            .hit_center_px(hit.attr_name())
            .expect("toolbar center");
        assert_eq!(renderer.hit_test(center_x, center_y), Some(hit), "{hit:?}");
        toolbar_rects.push(rect);
    }
    for pair in toolbar_rects.windows(2) {
        assert!(!pair[0].overlaps(pair[1]), "{pair:?}");
        assert!(pair[0].right <= pair[1].left + 0.5, "{pair:?}");
    }

    for hit in [
        Hit::Info(Info::Status),
        Hit::Info(Info::Discord),
        Hit::Update,
        Hit::RunPrevious,
        Hit::RunNext,
        Hit::FightPrevious,
        Hit::FightNext,
    ] {
        let rect = id_rect(&renderer, &format!("hit-{}", hit.attr_name())).expect("hit rect");
        assert!(rect.width() > 0.0 && rect.height() > 0.0, "{hit:?}");
        assert!(rect.inside(viewport), "{hit:?}: {rect:?}");
        let (center_x, center_y) = renderer.hit_center_px(hit.attr_name()).expect("hit center");
        assert_eq!(
            renderer.hit_test_where(center_x, center_y, |found| found == hit),
            Some(hit),
            "{hit:?}"
        );
    }
    let discord_rect = id_rect(&renderer, "hit-info-discord").expect("discord rect");
    let update_rect = id_rect(&renderer, "hit-update").expect("update rect");
    assert!(discord_rect.right <= update_rect.left + 0.5);
    assert!(!discord_rect.overlaps(update_rect));
}

#[test]
fn settings_hits_sit_inside_the_settings_card() {
    let (game_state, now) = fight_log(15, false);
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let viewport = viewport_rect(&renderer);
    let open_frame = Frame {
        now,
        flags: frame().flags.with(Flag::SettingsOpen, true),
        music_cache_bytes: 2048,
        ..frame()
    };
    renderer.draw_main(&game_state, &open_frame);
    let card = selector_rect(&renderer, ".settings-card").expect("settings card");
    assert!(card.inside(viewport), "{card:?} vs {viewport:?}");

    let settings_hits = [
        Hit::ScaleDown,
        Hit::ScaleUp,
        Hit::AlphaDown,
        Hit::AlphaUp,
        Hit::WindowDown,
        Hit::WindowUp,
        Hit::Sound,
        Hit::SoundVolume,
        Hit::Music,
        Hit::MusicVolume,
        Hit::MusicCacheClear,
        Hit::VrHand,
        Hit::VrPlace,
        Hit::Discord,
        Hit::Usage,
        Hit::Board,
        Hit::BoardDelete,
    ];
    for hit in settings_hits {
        assert!(is_settings_hit(hit));
        let rect = id_rect(&renderer, &format!("hit-{}", hit.attr_name())).expect("settings hit");
        assert!(rect.width() > 0.0 && rect.height() > 0.0, "{hit:?}");
        assert!(rect.inside(card), "{hit:?}: {rect:?} vs {card:?}");
        let (center_x, center_y) = renderer.hit_center_px(hit.attr_name()).expect("hit center");
        assert_eq!(renderer.hit_test(center_x, center_y), Some(hit), "{hit:?}");
    }
    let hand_rect = id_rect(&renderer, "hit-vr-hand").expect("vr hand");
    let place_rect = id_rect(&renderer, "hit-vr-place").expect("vr place");
    assert!(hand_rect.right <= place_rect.left + 0.5);
    assert!(!hand_rect.overlaps(place_rect));

    let (dealt_x, dealt_y) = renderer
        .hit_center_px("info-dealt-0")
        .expect("dealt center");
    assert_ne!(
        renderer.hit_test(dealt_x, dealt_y),
        Some(Hit::Info(Info::Dealt(0)))
    );
}

#[test]
fn log_hit_test_regions() {
    let mut game_state = GameState::default();
    game_state.feed(
        "2026.09.07 09:12:00 Debug      -  ECLIPTICA - now in stage: Stage_Forest on phase: 0 as class: Blade",
    );
    for index in 0..42 {
        game_state.feed(&format!(
            "2026.09.07 09:12:{:02} Debug      -  damage has been taken: {index}, from source: attack_Spit",
            index % 60
        ));
    }
    let mut renderer = Renderer::new(96, LOG_WIDTH, LOG_HEIGHT);
    let viewport = viewport_rect(&renderer);
    let thumb = timeline::thumb(42, renderer.log_body_height(), 0.0).expect("thumb");
    let mut view = log_view(Filter::All);
    view.thumb = Some(thumb);
    renderer.draw_log(timeline::live(&game_state), &view);

    for hit in [
        LogHit::Title,
        LogHit::Count,
        LogHit::Tab(Filter::All),
        LogHit::Tab(Filter::Damage),
        LogHit::Tab(Filter::Targets),
        LogHit::Close,
    ] {
        let rect = id_rect(&renderer, &format!("hit-{}", hit.attr_name())).expect("log hit");
        assert!(rect.width() > 0.0 && rect.height() > 0.0, "{hit:?}");
        assert!(rect.inside(viewport), "{hit:?}: {rect:?}");
        let (center_x, center_y) = renderer.hit_center_px(hit.attr_name()).expect("log center");
        assert_eq!(
            renderer.log_hit_test(center_x, center_y, None),
            Some(hit),
            "{hit:?}"
        );
    }
    assert!(!LogHit::Count.is_clickable());
    assert!(LogHit::Close.is_clickable());

    let (thumb_x, thumb_y) = renderer.hit_center_px("log-thumb").expect("thumb center");
    assert_eq!(
        renderer.log_hit_test(thumb_x, thumb_y, Some(thumb)),
        Some(LogHit::Thumb)
    );
    assert_eq!(renderer.log_hit_test(thumb_x, thumb_y, None), None);

    let (track_left, track_top, track_width, track_height) =
        renderer.hit_rect_px("log-track").expect("track rect");
    let bottom_x = track_left + track_width / 2;
    let bottom_y = track_top + track_height - 4;
    assert_eq!(
        renderer.log_hit_test(bottom_x, bottom_y, Some(thumb)),
        Some(LogHit::Track)
    );
    assert_eq!(renderer.log_hit_test(bottom_x, bottom_y, None), None);
}

#[test]
fn music_strip_and_shifted_footer_hits() {
    let game_state = smoke_game_state();
    let mut off_renderer = Renderer::for_main(96, false);
    off_renderer.draw_main(
        &game_state,
        &Frame {
            flags: frame().flags.with(Flag::Music, false),
            update: Badge::Ready("v2026.10.29.0".to_string()),
            ..frame()
        },
    );
    assert!(!has_visible_box(&off_renderer, "hit-music-mute"));
    assert!(!has_visible_box(&off_renderer, "hit-music-skip"));
    assert!(!has_visible_box(&off_renderer, "hit-info-music-track"));
    let off_footer = selector_rect(&off_renderer, ".footer").expect("off footer");

    let mut on_renderer = Renderer::for_main(96, true);
    on_renderer.draw_main(
        &game_state,
        &Frame {
            flags: frame().flags.with(Flag::Music, true),
            music_track: Some("Okh-AFhiMaY"),
            update: Badge::Ready("v2026.10.29.0".to_string()),
            ..frame()
        },
    );
    let viewport = viewport_rect(&on_renderer);
    let strip = selector_rect(&on_renderer, ".music-strip").expect("music strip");
    let on_footer = selector_rect(&on_renderer, ".footer").expect("on footer");
    assert!(strip.inside(viewport));
    assert!(on_footer.inside(viewport));
    assert!(on_footer.top >= strip.bottom - 0.5);
    assert!(on_footer.top > off_footer.top);

    for hit in [
        Hit::Info(Info::MusicTrack),
        Hit::MusicMute,
        Hit::MusicSkip,
        Hit::Info(Info::Vr),
        Hit::Info(Info::LogDot),
        Hit::Info(Info::Discord),
        Hit::Update,
    ] {
        let (center_x, center_y) = on_renderer.hit_center_px(hit.attr_name()).expect("center");
        assert_eq!(
            on_renderer.hit_test(center_x, center_y),
            Some(hit),
            "{hit:?}"
        );
    }
}

#[test]
fn usage_ask_disables_titlebar_settings_gear() {
    let (game_state, now) = fight_log(15, false);
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let viewport = viewport_rect(&renderer);
    let ask_frame = Frame {
        now,
        flags: frame().flags.with(Flag::UsageAsk, true),
        hover: None,
        ..frame()
    };
    renderer.draw_main(&game_state, &ask_frame);
    assert!(
        renderer
            .doc()
            .query_selector("#hit-settings.ctrl-off")
            .unwrap()
            .is_some()
    );
    let overlay = selector_rect(&renderer, ".prompt-overlay").expect("prompt overlay");
    assert!(overlay.inside(viewport));
    for hit in [Hit::UsageYes, Hit::UsageNo] {
        let (center_x, center_y) = renderer.hit_center_px(hit.attr_name()).expect("usage btn");
        assert_eq!(renderer.hit_test(center_x, center_y), Some(hit), "{hit:?}");
    }
    let (dealt_x, dealt_y) = renderer
        .hit_center_px("info-dealt-0")
        .expect("dealt center");
    assert_ne!(
        renderer.hit_test(dealt_x, dealt_y),
        Some(Hit::Info(Info::Dealt(0)))
    );
}

#[test]
fn volume_sliders_dim_when_parent_toggle_is_off() {
    let game_state = GameState::default();
    let mut on_renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let mut off_renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let on_frame = Frame {
        flags: frame()
            .flags
            .with(Flag::SettingsOpen, true)
            .with(Flag::Sound, true)
            .with(Flag::Music, true),
        sound_volume: 60,
        music_volume: 60,
        hover: None,
        ..frame()
    };
    let off_frame = Frame {
        flags: frame()
            .flags
            .with(Flag::SettingsOpen, true)
            .with(Flag::Sound, false)
            .with(Flag::Music, false),
        sound_volume: 60,
        music_volume: 60,
        hover: None,
        ..frame()
    };
    on_renderer.draw_main(&game_state, &on_frame);
    off_renderer.draw_main(&game_state, &off_frame);

    let (sound_left, sound_width) = on_renderer.sound_slider();
    let (music_left, music_width) = on_renderer.music_slider();
    assert!(sound_width > 20 && music_width > 20);
    let (_, sound_top, _, sound_height) = on_renderer
        .element_rect_px("sound-slider-track")
        .expect("sound track");
    let (_, music_top, _, music_height) = on_renderer
        .element_rect_px("music-slider-track")
        .expect("music track");
    let sound_y = sound_top + sound_height / 2;
    let music_y = music_top + music_height / 2;
    assert_eq!(pixel_at(&on_renderer, sound_left + 10, sound_y), ACCENT);
    assert_eq!(pixel_at(&off_renderer, sound_left + 10, sound_y), INK_OFF);
    assert_eq!(pixel_at(&on_renderer, music_left + 10, music_y), ACCENT);
    assert_eq!(pixel_at(&off_renderer, music_left + 10, music_y), INK_OFF);
}

#[test]
fn live_strike_breakdown_renders_during_combat() {
    let (game_state, now) = fight_log(15, false);
    assert!(game_state.fight_strike > 0);
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    renderer.draw_main(&game_state, &Frame { now, ..frame() });
    let dealt_card = selector_rect(&renderer, ".dealt-card").expect("dealt card");
    let bar = selector_rect(&renderer, ".strike-bar").expect("strike bar");
    let fill = selector_rect(&renderer, ".strike-bar-fill").expect("strike bar fill");
    assert!(bar.inside(dealt_card));
    assert!(fill.inside(bar));
    assert!(fill.width() > 0.0);
}
