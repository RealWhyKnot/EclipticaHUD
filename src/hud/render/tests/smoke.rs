use super::*;

#[test]
fn close_button_inside_hit() {
    let (hit_x, hit_y, hit_width, hit_height) = CLOSE_HIT;
    let (button_x, button_y, button_width, button_height) = CLOSE_BUTTON;
    assert_eq!(hit_x + hit_width, LOGICAL_WIDTH);
    assert_eq!(hit_y, 0);
    assert!(button_x >= hit_x && button_y >= hit_y);
    assert!(
        button_x + button_width <= hit_x + hit_width
            && button_y + button_height <= hit_y + hit_height
    );
    assert!(button_y >= 8);
    assert!(LOGICAL_WIDTH - (button_x + button_width) >= 8);
    let (log_x, log_y, log_width, log_height) = LOG_HIT;
    let (button_x, button_y, button_width, button_height) = LOG_BUTTON;
    assert_eq!(log_x + log_width, hit_x);
    assert!(
        button_x >= log_x
            && button_y >= log_y
            && button_x + button_width <= log_x + log_width
            && button_y + button_height <= log_y + log_height
    );
}

#[test]
fn toolbar_ink_gaps() {
    let renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    renderer.fill(0, 0, LOGICAL_WIDTH, LOGICAL_HEIGHT, BACKGROUND);
    let buttons = [
        (PARTY_BUTTON, GLYPH_PARTY),
        (SETTINGS_BUTTON, GLYPH_SETTINGS),
        (PIN_BUTTON, GLYPH_PIN),
        (LOG_BUTTON, GLYPH_LOG),
        (CLOSE_BUTTON, GLYPH_CLOSE),
    ];
    let mut spans = Vec::new();
    for (button, gap) in buttons {
        renderer.glyph_button(button, Control::Rest, gap);
        // SAFETY: GdiFlush takes no arguments and only waits for pending drawing.
        unsafe { GdiFlush() };
        let (button_x, button_y, button_width, button_height) = button;
        let is_inked = |pixel_x: i32| {
            (button_y..button_y + button_height)
                .any(|pixel_y| pixel_at(&renderer, pixel_x, pixel_y) != BACKGROUND)
        };
        let columns: Vec<i32> = (button_x..button_x + button_width)
            .filter(|&pixel_x| is_inked(pixel_x))
            .collect();
        let rows: Vec<i32> = (button_y..button_y + button_height)
            .filter(|&pixel_y| {
                (button_x..button_x + button_width)
                    .any(|pixel_x| pixel_at(&renderer, pixel_x, pixel_y) != BACKGROUND)
            })
            .collect();
        spans.push((
            columns[0],
            columns[columns.len() - 1],
            rows[0],
            rows[rows.len() - 1],
        ));
    }
    let gaps: Vec<i32> = spans.windows(2).map(|pair| pair[1].0 - pair[0].1).collect();
    crate::console::say(format_args!("toolbar ink spans {spans:?} gaps {gaps:?}"));
    let low = gaps.iter().min().unwrap();
    let high = gaps.iter().max().unwrap();
    assert!(high - low <= 2, "ink spans {spans:?} gaps {gaps:?}");
}

#[test]
fn footer_text_fits_its_regions() {
    let renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let end = |left: i32, text: &str| left + text_width_of(&renderer, FONT_TINY, text);
    let region = |info: Info| {
        info_regions(false)
            .iter()
            .find(|(candidate, _)| *candidate == info)
            .unwrap()
            .1
    };
    let (vr_left, _, vr_width, _) = region(Info::Vr);
    let (log_x, _, log_width, _) = region(Info::LogDot);
    let (discord_x, _, discord_width, _) = DISCORD_DOT;
    assert!(end(28, "STEAMVR") <= vr_left + vr_width);
    assert!(end(104, "LOG") <= log_x + log_width);
    assert!(log_x + log_width <= discord_x);
    assert!(end(discord_x + 18, "DISCORD") <= discord_x + discord_width);
    for badge in [
        "update v2026.12.31.10",
        "v2026.12.31.10-beta",
        "update failed",
    ] {
        assert!(
            LOGICAL_WIDTH - 14 - text_width_of(&renderer, FONT_TINY, badge) >= UPDATE_HIT.0,
            "{badge}"
        );
    }
}

#[test]
fn easing() {
    assert_eq!(ease_out_cubic(0.0), 0.0);
    assert_eq!(ease_out_cubic(1.0), 1.0);
    let mut previous = 0.0;
    for step in 1..=10 {
        let value = ease_out_cubic(crate::numeric::to_f32(step) / 10.0);
        assert!(value >= previous);
        previous = value;
    }
    assert_eq!(interpolate(2.0, 6.0, 0.0), 2.0);
    assert_eq!(interpolate(2.0, 6.0, 1.0), 6.0);
}

#[test]
fn mix_endpoints() {
    assert_eq!(mix(ACCENT, TEXT, 0.0), ACCENT);
    assert_eq!(mix(ACCENT, TEXT, 1.0), TEXT);
}

#[test]
fn draw_smoke_bars() {
    const LINE_PREFIX: &str = "2026.09.07 09:12:28 Debug      -  ";
    let mut game_state = smoke_game_state();
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let base_frame = frame();
    renderer.draw_main(&game_state, &base_frame);
    assert_eq!(pixel_at(&renderer, 0, 0), BACKGROUND);
    assert_eq!(pixel_at(&renderer, 100, 55), GOOD);
    assert_eq!(pixel_at(&renderer, 300, 55), CARD);
    assert_eq!(pixel_at(&renderer, 100, 256), mix(CARD, BACKGROUND, 0.55));
    assert_eq!(pixel_at(&renderer, 20, 96), mix(CARD, DANGER, 0.08));
    assert_eq!(pixel_at(&renderer, 336, 11), CONTROL_HOVER);
    assert_eq!(pixel_at(&renderer, 20, 346), CARD);
    let taken_top = TAKEN_CARD_TOP + GRAPH_OFFSET_Y + BODY_OFFSET_Y;
    let hot = mix(CARD, DANGER, 0.7);
    assert_eq!(pixel_at(&renderer, 196, taken_top + 199), hot);
    assert_eq!(pixel_at(&renderer, 254, taken_top + 221), BACKGROUND);
    assert_eq!(pixel_at(&renderer, 254, taken_top + 243), CARD);
    assert_eq!(pixel_at(&renderer, 20, 166), mix(CARD, DANGER, 0.08));
    let warned = Frame {
        warning_progress: 0.5,
        ..frame()
    };
    renderer.draw_main(&game_state, &warned);
    assert_eq!(pixel_at(&renderer, 20, 166), mix(BACKGROUND, AMBER, 0.18));
    assert!(text_width_of(&renderer, FONT_BIG, "COLLECT YOUR TOKENS") <= LOGICAL_WIDTH - 28);
    renderer.draw_main(&game_state, &frame());
    assert_eq!(pixel_at(&renderer, 20, 166), mix(CARD, DANGER, 0.08));

    for environment in [Environment::NotInWorld, Environment::NoVrchat] {
        let away = Frame {
            environment,
            ..frame()
        };
        renderer.draw_main(&game_state, &away);
        assert_eq!(pixel_at(&renderer, 100, 55), BACKGROUND);
        assert_eq!(pixel_at(&renderer, 100, 240), CARD);
        assert_eq!(pixel_at(&renderer, 196, taken_top + 199), CARD);
    }
    game_state.feed(&format!("{LINE_PREFIX}ECLIPTICA - now in lobby"));
    let ended = Frame {
        view_run: None,
        view_group: None,
        pages: 2,
        view_page: 1,
        ..frame()
    };
    renderer.draw_main(&game_state, &ended);
    assert_eq!(pixel_at(&renderer, 100, 55), BACKGROUND);
    assert_eq!(pixel_at(&renderer, 100, 240), CARD);
    assert_eq!(pixel_at(&renderer, 196, taken_top + 199), CARD);
    renderer.draw_main(&game_state, &frame());
    let settings = Frame {
        flags: frame().flags.with(Flag::SettingsOpen, true),
        scale: 2.0,
        alpha: 30,
        ..frame()
    };
    renderer.draw_main(&game_state, &settings);
    assert_eq!(pixel_at(&renderer, 120, 106), CARD_HIGHLIGHT);
    assert_eq!(pixel_at(&renderer, 120, 156), CARD_HIGHLIGHT);
    assert_eq!(pixel_at(&renderer, 120, 242), CARD_HIGHLIGHT);
    renderer.draw_main(&game_state, &frame());
    assert_eq!(pixel_at(&renderer, 20, 106), CARD);
    assert_eq!(pixel_at(&renderer, 120, 238), CARD);
}

#[test]
fn draw_smoke_cards() {
    const LINE_PREFIX: &str = "2026.09.07 09:12:28 Debug      -  ";
    let taken_top = TAKEN_CARD_TOP + GRAPH_OFFSET_Y + BODY_OFFSET_Y;
    let hot = mix(CARD, DANGER, 0.7);
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let mut game_state = smoke_game_state();
    game_state.feed(&format!("{LINE_PREFIX}ECLIPTICA - now in lobby"));
    let mut pre_boss = GameState::default();
    pre_boss.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now in stage: Stage_Test on phase: 0.5 as class: Blade"
    ));
    pre_boss.feed(&format!("{LINE_PREFIX}Dealing 100 STRIKE damage"));
    pre_boss.feed(&format!(
        "{LINE_PREFIX}damage has been taken: 12, from source: machinegunShooter1"
    ));
    renderer.draw_main(&pre_boss, &frame());
    assert_eq!(pixel_at(&renderer, 100, 240), CARD);
    assert_eq!(pixel_at(&renderer, 196, taken_top + 199), hot);
    assert_eq!(pixel_at(&renderer, 254, taken_top + 221), CARD);
    pre_boss.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.5"
    ));
    pre_boss.feed(&format!(
        "{LINE_PREFIX}Boss Kakarot dead, personal damage dealt: "
    ));
    pre_boss.feed(&format!("{LINE_PREFIX}STRIKE DMG: 300"));
    pre_boss.feed(&format!("{LINE_PREFIX}NON-STRIKE DMG: 0"));
    pre_boss.feed(&format!("{LINE_PREFIX}ECLIPTICA - now in intermission"));
    renderer.draw_main(&pre_boss, &frame());
    assert_eq!(pixel_at(&renderer, 100, 240), CARD);
    let flashing = Frame {
        taken_flash_progress: 0.0,
        hover: Some(Hit::Log),
        pressed: Some(Hit::RunPrevious),
        ..frame()
    };
    renderer.draw_main(&game_state, &flashing);
    assert_ne!(pixel_at(&renderer, 20, 346), CARD);
    assert_eq!(pixel_at(&renderer, 304, 11), CONTROL_HOVER);

    let group = Frame {
        flags: frame()
            .flags
            .with(Flag::RunSelected, true)
            .with(Flag::GroupSelected, true),

        ..frame()
    };
    renderer.draw_main(&game_state, &group);
    assert_eq!(pixel_at(&renderer, 196, taken_top + 199), hot);
    assert_eq!(pixel_at(&renderer, 254, taken_top + 243), CARD);

    let tipped = Frame {
        tip: Some(Hit::Log),
        ..frame()
    };
    renderer.draw_main(&game_state, &tipped);
    assert_eq!(pixel_at(&renderer, 300, 45), CARD_HIGHLIGHT);
    assert!(!is_tip_ready(None));
    assert!(!is_tip_ready(Some(std::time::Instant::now())));
}

#[test]
fn info_regions_stay_apart() {
    for is_music_on in [false, true] {
        let height_limit = main_logical_height(is_music_on);
        let renderer = Renderer::for_main(96, is_music_on);
        let regions = info_regions(is_music_on);
        for &(info, (left, top, width, height)) in regions {
            let hit = Hit::Info(info);
            assert!(left >= 14 && left + width <= LOGICAL_WIDTH - 14, "{info:?}");
            assert!(top + height <= height_limit, "{info:?}");
            let is_this_hit = |candidate: Hit| candidate == hit;
            assert_eq!(
                renderer.hit_test_where(left, top, is_this_hit),
                Some(hit),
                "{info:?} music={is_music_on}"
            );
            assert_eq!(
                renderer.hit_test_where(left + width - 1, top + height - 1, is_this_hit),
                Some(hit),
                "{info:?} music={is_music_on}"
            );
            assert!(!hit.is_clickable());
            for is_live in [true, false] {
                let tip = info.tip(is_live);
                let is_unused = info == Info::MusicTrack
                    || (info.is_live_only() && !is_live)
                    || (info.is_history_only() && is_live);
                assert!(is_unused || !tip.is_empty(), "{info:?} live={is_live}");
                assert!(tip.chars().count() <= 70, "{info:?} live={is_live}");
            }
        }
        for (first, second) in regions
            .iter()
            .flat_map(|first| regions.iter().map(move |second| (first, second)))
        {
            if first.0 == second.0 {
                continue;
            }
            let is_live_pair = !first.0.is_history_only() && !second.0.is_history_only();
            let is_history_pair = !first.0.is_live_only() && !second.0.is_live_only();
            let (first_x, first_y, first_width, first_height) = first.1;
            let (second_x, second_y, second_width, second_height) = second.1;
            let is_overlapping = first_x < second_x + second_width
                && second_x < first_x + first_width
                && first_y < second_y + second_height
                && second_y < first_y + first_height;
            assert!(
                !(is_overlapping && (is_live_pair || is_history_pair)),
                "{:?} overlaps {:?} (music={is_music_on})",
                first.0,
                second.0
            );
        }
    }
    let renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let closed =
        |point_x, point_y| renderer.hit_test_where(point_x, point_y, |hit| !is_settings_hit(hit));
    assert!(Hit::Log.is_clickable());
    assert_eq!(closed(150, 36), Some(Hit::Info(Info::Status)));
    assert_eq!(closed(200, 30), Some(Hit::Party));
    assert_eq!(closed(200, 40), Some(Hit::Info(Info::Status)));
    assert_eq!(closed(150, 295), Some(Hit::Info(Info::LastKill)));
    assert_eq!(closed(200, 250), Some(Hit::Info(Info::DealtGraph)));
    assert_eq!(closed(30, 200), Some(Hit::Info(Info::Dealt(0))));
    assert_eq!(closed(300, 470), Some(Hit::Info(Info::TakenMore(2))));
    assert_eq!(closed(320, 200), Some(Hit::Stages));
    assert_eq!(closed(300, 205), Some(Hit::Info(Info::Dealt(2))));
    assert_eq!(closed(260, 205), Some(Hit::Info(Info::Dealt(2))));
    let only_splits =
        |left, top| renderer.hit_test_where(left, top, |hit| matches!(hit, Hit::Splits));
    assert_eq!(only_splits(20, 196), Some(Hit::Splits));
    assert_eq!(only_splits(340, 600), Some(Hit::Splits));
    assert_eq!(only_splits(20, 191), None);
    assert_eq!(only_splits(20, 603), None);
}

#[test]
fn tooltips_name_what_a_click_does() {
    let context = tip_context();
    assert!(Hit::Pin.tip(context).contains("keep it on top"));
    assert!(Hit::Discord.tip(context).starts_with("Show your run"));
    assert!(
        Hit::Discord
            .tip(TooltipContext {
                flags: context.flags.with(Flag::Discord, true),
                ..context
            })
            .ends_with("click to stop")
    );
    assert!(Hit::Discord.tip(context).chars().count() <= 70);
    assert!(Hit::Settings.tip(context).chars().count() <= 70);
    for case in [
        context,
        TooltipContext {
            flags: context.flags.with(Flag::Stages, true),
            ..context
        },
    ] {
        for hit in [Hit::Stages, Hit::Splits] {
            assert!(hit.tip(case).chars().count() <= 70, "{hit:?}");
        }
    }
    assert!(
        Hit::Stages
            .tip(TooltipContext {
                flags: context.flags.with(Flag::Stages, true),
                ..context
            })
            .starts_with("Back")
    );
    assert!(Hit::Usage.tip(context).starts_with("Send boss"));
    let on = TooltipContext {
        flags: context
            .flags
            .with(Flag::Usage, true)
            .with(Flag::UsageFailing, false),

        ..context
    };
    assert!(Hit::Usage.tip(on).ends_with("click to stop"));
    for case in [context, on] {
        assert!(Hit::Usage.tip(case).chars().count() <= 70);
    }
}

#[test]
fn board_tooltips_follow_its_state() {
    let context = tip_context();
    let renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let board = |board_on, board_status| TooltipContext {
        flags: context.flags.with(Flag::Board, board_on),
        board_status,
        ..context
    };
    assert!(Hit::Board.tip(context).contains("ecliptica.whyknot.dev"));
    assert!(Hit::Board.tip(context).contains("VRChat name"));
    assert!(Hit::Board.tip(board(true, 0)).ends_with("click to stop"));
    assert!(
        Hit::Board
            .tip(board(true, crate::board::FAILING))
            .starts_with("Can't reach")
    );
    assert!(
        Hit::Board
            .tip(board(true, crate::board::TAKEN))
            .starts_with("Another PC")
    );
    assert_eq!(
        Hit::Board.tip(board(false, crate::board::TAKEN)),
        Hit::Board.tip(context)
    );
    for (on, status) in [(false, 0), (true, 0), (true, 1), (true, 2)] {
        let tip = Hit::Board.tip(board(on, status));
        assert!(tip.chars().count() <= 70, "{tip}");
        assert!(!tip.contains(['\u{2013}', '\u{2014}']), "{tip}");
    }
    assert!(Hit::ScaleUp.tip(context).contains("bigger"));
    assert!(Hit::Mute.tip(context).starts_with("Unmute"));
    assert_eq!(Hit::Sound.tip(context), Hit::Mute.tip(context));
    let sound_volume_tip = Hit::SoundVolume.tip(context);
    assert!(sound_volume_tip.contains("volume"));
    assert!(sound_volume_tip.chars().count() <= 70);
    assert!(!sound_volume_tip.contains(['\u{2013}', '\u{2014}']));
    assert!(Hit::Party.tip(context).starts_with("Open"));
    assert!(
        Hit::Party
            .tip(TooltipContext {
                flags: context.flags.with(Flag::PartyOpen, true),
                ..context
            })
            .starts_with("Close")
    );
    assert!(Hit::Log.tip(context).starts_with("Close"));
    assert_eq!(
        renderer.hit_test_where(340, LOGICAL_HEIGHT - 20, |hit| hit != Hit::Update),
        Some(Hit::Info(Info::Version))
    );
}

#[test]
fn draw_log_smoke() {
    let mut game_state = GameState::default();
    let mut renderer = Renderer::new(96, LOG_WIDTH, LOG_HEIGHT);
    let mut view = LogView {
        scroll: 0.0,
        filter: Filter::All,
        hover: None,
        is_dragging: false,
        thumb_progress: 0.0,
        slide: 0.0,
        tip: None,
        thumb: None,
    };
    renderer.draw_log(timeline::live(&game_state), &view);
    assert_eq!(pixel_at(&renderer, 0, 0), BACKGROUND);
    let (_, _, tab_x, tab_width) = LOG_TABS[0];
    assert_eq!(
        pixel_at(&renderer, tab_x + tab_width / 2, LOG_TAB_TOP + 2),
        ACCENT
    );
    let (track_x, track_y, _, _) = LOG_TRACK;
    assert_eq!(pixel_at(&renderer, track_x + 3, track_y + 3), BACKGROUND);
    for index in 0..40 {
        game_state.feed(&format!(
            "2026.09.07 09:12:{:02} Debug      -  damage has been taken: {index}, from source: attack_Spit",
            index % 60
        ));
    }
    game_state.feed(
        "2026.09.07 09:13:00 Debug      -  ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0",
    );
    game_state.feed("2026.09.07 09:13:01 Debug      -  ownership of Yuki transferred to Alice");
    view.filter = Filter::Targets;
    renderer.draw_log(timeline::live(&game_state), &view);
    assert_eq!(pixel_at(&renderer, track_x + 3, track_y + 3), BACKGROUND);
    let (body_x, body_y, _, _) = LOG_BODY;
    assert_eq!(pixel_at(&renderer, body_x + 1, body_y + 12), ACCENT);
    view.filter = Filter::All;
    view.scroll = timeline::max_scroll(42, Renderer::body_height());
    renderer.draw_log(timeline::live(&game_state), &view);
    assert_eq!(pixel_at(&renderer, track_x + 3, track_y + 3), CARD);
    assert_eq!(pixel_at(&renderer, track_x + 3, LOG_HEIGHT - 12), EDGE);
    assert_eq!(pixel_at(&renderer, body_x + 1, body_y + 12), DANGER);
}

#[test]
fn music_strip_tooltips() {
    let context = tip_context();
    let playing = TooltipContext {
        flags: context.flags.with(Flag::Music, true),
        music_track: Some("Okh-AFhiMaY"),
        ..context
    };
    assert_eq!(
        Hit::Info(Info::MusicTrack).tip(playing),
        "Voices from the Past by Solaris"
    );
    assert_eq!(Hit::MusicSkip.tip(playing), "Fixed track for this zone");

    let rerollable = TooltipContext {
        flags: playing.flags.with(Flag::MusicReroll, true),
        ..playing
    };
    assert_eq!(Hit::MusicSkip.tip(rerollable), "Skip to next track");

    let failing = TooltipContext {
        flags: playing.flags.with(Flag::MusicFailing, true),
        ..playing
    };
    assert_eq!(
        Hit::Info(Info::MusicTrack).tip(failing),
        "Can't play this track; the HUD keeps trying"
    );
    let device_failing = TooltipContext {
        flags: playing.flags.with(Flag::MusicDeviceFailing, true),
        ..playing
    };
    assert!(
        Hit::Info(Info::MusicTrack)
            .tip(device_failing)
            .contains("Audio")
    );
    let muted = TooltipContext {
        flags: playing.flags.with(Flag::MusicMuted, true),
        ..playing
    };
    assert!(Hit::MusicMute.tip(playing).starts_with("Mute"));
    assert!(Hit::MusicMute.tip(muted).starts_with("Unmute"));
    assert!(Hit::Info(Info::MusicTrack).tip(muted).contains("muted"));
    assert!(Hit::MusicCacheClear.tip(playing).contains("empty"));
    assert!(
        Hit::MusicCacheClear
            .tip(TooltipContext {
                music_cache_bytes: 1024,
                ..playing
            })
            .starts_with("Delete")
    );
    for hit in [
        Hit::MusicMute,
        Hit::MusicCacheClear,
        Hit::VrHand,
        Hit::VrPlace,
    ] {
        let tip = hit.tip(playing);
        assert!(
            !tip.is_empty() && tip.chars().count() <= 70,
            "{hit:?}: {tip}"
        );
        assert!(!tip.contains(['\u{2013}', '\u{2014}']), "{hit:?}: {tip}");
    }

    let silent = TooltipContext {
        flags: context.flags.with(Flag::Music, true),
        music_track: None,
        ..context
    };
    assert_eq!(
        Hit::Info(Info::MusicTrack).tip(silent),
        "No old music plays in this zone"
    );
    assert_eq!(Hit::MusicSkip.tip(silent), "No track to skip");
}

#[test]
fn music_strip_titles_fit() {
    let game_state = smoke_game_state();
    let (strip_x, strip_y, strip_width, strip_height) = MUSIC_STRIP_BOUNDS;
    for dpi in [48, 96] {
        for track_id in ["VKfyq_hOL0c", "0bOUOCo6NLQ", "MeZ6ECW4tWk"] {
            let mut renderer = Renderer::for_main(dpi, true);
            let test_frame = Frame {
                flags: frame().flags.with(Flag::Music, true),
                music_track: Some(track_id),
                ..frame()
            };
            renderer.draw_main(&game_state, &test_frame);
            for pixel_y in
                renderer.device_pixels(strip_y)..renderer.device_pixels(strip_y + strip_height)
            {
                for pixel_x in (0..renderer.device_pixels(strip_x))
                    .chain(renderer.device_pixels(strip_x + strip_width)..renderer.width)
                {
                    assert_eq!(
                        pixel_at(&renderer, pixel_x, pixel_y),
                        BACKGROUND,
                        "outside strip {dpi} {track_id} {pixel_x},{pixel_y}"
                    );
                }
            }
            let text_pixels = (renderer.device_pixels(strip_y + 2)
                ..renderer.device_pixels(strip_y + strip_height - 2))
                .flat_map(|pixel_y| {
                    (renderer.device_pixels(strip_x + 36)..renderer.device_pixels(MUSIC_MUTE_HIT.0))
                        .map(move |pixel_x| (pixel_x, pixel_y))
                })
                .filter(|&(pixel_x, pixel_y)| pixel_at(&renderer, pixel_x, pixel_y) != CARD)
                .count();
            assert!(text_pixels > 0, "no title ink for {track_id} at {dpi}");
        }
    }
}
