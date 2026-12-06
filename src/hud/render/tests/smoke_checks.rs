use super::*;

#[test]
fn info_regions_stay_apart() {
    let (game_state, now) = fight_log(20, false);
    for is_music_on in [false, true] {
        let mut renderer = Renderer::for_main(96, is_music_on);
        let viewport = viewport_rect(&renderer);
        let test_frame = Frame {
            now,
            flags: frame()
                .flags
                .with(Flag::Music, is_music_on)
                .with(Flag::StagesButton, true),
            music_track: is_music_on.then_some("Okh-AFhiMaY"),
            ..frame()
        };
        renderer.draw_main(&game_state, &test_frame);

        let mut info_rects: Vec<(Info, RectF)> = Vec::new();
        for node_id in renderer.doc().query_selector_all("[data-hit]").unwrap() {
            let Some(node) = renderer.doc().get_node(node_id) else {
                continue;
            };
            let Some(hit_name) = node
                .attrs()
                .and_then(|attrs| {
                    attrs
                        .iter()
                        .find(|attr| AsRef::<str>::as_ref(&attr.name.local) == "data-hit")
                })
                .map(|attr| attr.value.as_str())
            else {
                continue;
            };
            let Some(Hit::Info(info)) = Hit::from_attr(hit_name) else {
                continue;
            };
            let Some(bounding) = renderer.doc().get_client_bounding_rect(node_id) else {
                continue;
            };
            let rect = RectF::from_bounding(bounding);
            assert!(
                rect.width() > 0.0 && rect.height() > 0.0,
                "{info:?} music={is_music_on}"
            );
            assert!(
                rect.inside(viewport),
                "{info:?} music={is_music_on}: {rect:?} vs {viewport:?}"
            );
            let (center_x, center_y) = renderer
                .hit_center_px(info.attr_name())
                .expect("info center");
            assert_eq!(
                renderer.hit_test_where(center_x, center_y, |candidate| {
                    candidate == Hit::Info(info)
                }),
                Some(Hit::Info(info)),
                "{info:?} music={is_music_on}"
            );
            assert!(!Hit::Info(info).is_clickable());
            for is_live in [true, false] {
                let tip = info.tip(is_live);
                let is_unused = info == Info::MusicTrack
                    || (info.is_live_only() && !is_live)
                    || (info.is_history_only() && is_live);
                assert!(is_unused || !tip.is_empty(), "{info:?} live={is_live}");
                assert!(tip.chars().count() <= 70, "{info:?} live={is_live}");
            }
            info_rects.push((info, rect));
        }
        assert!(info_rects.len() >= 10, "expected info regions");
        for first in 0..info_rects.len() {
            for second in (first + 1)..info_rects.len() {
                assert!(
                    !info_rects[first].1.overlaps(info_rects[second].1),
                    "{:?} overlaps {:?} (music={is_music_on})",
                    info_rects[first].0,
                    info_rects[second].0
                );
            }
        }
    }

    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    renderer.draw_main(
        &game_state,
        &Frame {
            now,
            flags: frame()
                .flags
                .with(Flag::StagesButton, true)
                .with(Flag::Stages, true),
            ..frame()
        },
    );
    let (splits_x, splits_y) = renderer.hit_center_px("splits").expect("splits center");
    assert_eq!(
        renderer.hit_test_where(splits_x, splits_y, |hit| matches!(hit, Hit::Splits)),
        Some(Hit::Splits)
    );
    assert!(Hit::Log.is_clickable());
}

#[test]
fn tooltips_name_what_a_click_does() {
    let context = tip_context();
    assert!(Hit::Pin.tip(context).contains("keep it on top"));
    assert!(Hit::Discord.tip(context).starts_with("Show your run"));
    let discord_on = TooltipContext {
        flags: context.flags.with(Flag::Discord, true),
        ..context
    };
    assert!(Hit::Discord.tip(discord_on).ends_with("click to stop"));
    assert!(Hit::Discord.tip(context).chars().count() <= 70);
    assert!(Hit::Settings.tip(context).chars().count() <= 70);
    let stages_on = TooltipContext {
        flags: context.flags.with(Flag::Stages, true),
        ..context
    };
    for case in [context, stages_on] {
        for hit in [Hit::Stages, Hit::Splits] {
            assert!(hit.tip(case).chars().count() <= 70, "{hit:?}");
        }
    }
    assert!(Hit::Stages.tip(stages_on).starts_with("Back"));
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
    let party_on = TooltipContext {
        flags: context.flags.with(Flag::PartyOpen, true),
        ..context
    };
    assert!(Hit::Party.tip(party_on).starts_with("Close"));
    assert!(Hit::Log.tip(context).starts_with("Close"));
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    renderer.draw_main(&GameState::default(), &frame());
    let (ver_x, ver_y) = renderer
        .hit_center_px("info-version")
        .expect("version center");
    assert_eq!(
        renderer.hit_test_where(ver_x, ver_y, |hit| hit != Hit::Update),
        Some(Hit::Info(Info::Version))
    );
}

#[test]
fn draw_log_smoke() {
    let mut game_state = GameState::default();
    let mut renderer = Renderer::new(96, LOG_WIDTH, LOG_HEIGHT);
    let viewport = viewport_rect(&renderer);
    let mut view = log_view(Filter::All);
    renderer.draw_log(timeline::live(&game_state), &view);
    assert_eq!(pixel_at(&renderer, 2, 2), BACKGROUND);
    assert!(
        renderer
            .doc()
            .query_selector("#hit-log-tab-all.ctrl-on")
            .unwrap()
            .is_some()
    );
    assert!(renderer.doc().get_element_by_id("hit-log-track").is_none());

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
    assert!(renderer.doc().get_element_by_id("hit-log-track").is_none());
    assert!(
        !renderer
            .doc()
            .query_selector_all(".log-row")
            .unwrap()
            .is_empty()
    );

    view.filter = Filter::All;
    view.scroll = timeline::max_scroll(42, Renderer::body_height());
    renderer.draw_log(timeline::live(&game_state), &view);
    let track = id_rect(&renderer, "hit-log-track").expect("log track exists");
    let thumb = id_rect(&renderer, "hit-log-thumb").expect("log thumb exists");
    assert!(track.inside(viewport));
    assert!(thumb.inside(track));
    assert!(
        !renderer
            .doc()
            .query_selector_all(".log-row")
            .unwrap()
            .is_empty()
    );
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
    let cached = TooltipContext {
        music_cache_bytes: 1024,
        ..playing
    };
    assert!(Hit::MusicCacheClear.tip(cached).starts_with("Delete"));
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
    for dpi in [96u32, 192] {
        for track_id in ["VKfyq_hOL0c", "0bOUOCo6NLQ", "MeZ6ECW4tWk"] {
            let mut renderer = Renderer::for_main(dpi, true);
            let viewport = viewport_rect(&renderer);
            let test_frame = Frame {
                flags: frame().flags.with(Flag::Music, true),
                music_track: Some(track_id),
                ..frame()
            };
            renderer.draw_main(&game_state, &test_frame);
            let strip = selector_rect(&renderer, ".music-strip").expect("music strip");
            let track = id_rect(&renderer, "hit-info-music-track").expect("music track");
            let mute = id_rect(&renderer, "hit-music-mute").expect("music mute");
            let skip = id_rect(&renderer, "hit-music-skip").expect("music skip");
            let title = selector_rect(&renderer, ".music-track").expect("music title");
            assert!(strip.inside(viewport), "{dpi} {track_id}");
            assert!(track.inside(strip), "{dpi} {track_id}");
            assert!(title.inside(track), "{dpi} {track_id}");
            assert!(mute.inside(strip) && skip.inside(strip), "{dpi} {track_id}");
            assert!(
                !track.overlaps(mute) && !mute.overlaps(skip),
                "{dpi} {track_id}"
            );
        }
    }
}

#[test]
fn music_strip_visible_in_vr_mode_without_desktop_buttons() {
    let (game_state, now) = fight_log(20, false);
    let music_frame = Frame {
        now,
        flags: frame().flags.with(Flag::Music, true),
        music_track: Some("Okh-AFhiMaY"),
        ..frame()
    };
    let mut renderer = Renderer::new(96, 360, 680);
    renderer.draw_main_vr(&game_state, &music_frame);
    let viewport = viewport_rect(&renderer);
    let strip = selector_rect(&renderer, ".music-strip").expect("vr music strip");
    let track = id_rect(&renderer, "hit-info-music-track").expect("vr music track");
    assert!(
        strip.width() > 0.5 && strip.height() >= 30.0,
        "vr .music-strip collapsed {strip:?}"
    );
    assert!(strip.inside(viewport), "vr {strip:?} vs {viewport:?}");
    assert!(has_visible_box(&renderer, "hit-info-music-track"));
    assert!(track.inside(strip), "vr track {track:?} vs {strip:?}");
    assert!(!has_visible_box(&renderer, "hit-music-mute"));
    assert!(!has_visible_box(&renderer, "hit-music-skip"));
}

#[test]
fn music_strip_not_covered_by_prompts() {
    let (game_state, now) = fight_log(25, true);
    let update_base = prompt_frame(Badge::Ready("v2026.12.05.1".to_string()));
    let update_music = Frame {
        now,
        flags: update_base.flags.with(Flag::Music, true),
        music_track: Some("Okh-AFhiMaY"),
        ..update_base
    };
    let usage_music = Frame {
        now,
        flags: frame()
            .flags
            .with(Flag::UsageAsk, true)
            .with(Flag::Music, true),
        music_track: Some("Okh-AFhiMaY"),
        ..frame()
    };
    for (prompt_kind, test_frame) in [
        ("update-prompt-music", &update_music),
        ("usage-prompt-music", &usage_music),
    ] {
        for (width, height) in [(300, 520), (360, 580), (360, 680)] {
            let tag = format!("{prompt_kind}-{width}x{height}");
            let mut renderer = Renderer::new(96, width, height);
            renderer.draw_main(&game_state, test_frame);
            let viewport = viewport_rect(&renderer);
            let strip = selector_rect(&renderer, ".music-strip").expect("music strip");
            let footer = selector_rect(&renderer, ".footer").expect("footer");
            let overlay = selector_rect(&renderer, ".prompt-overlay").expect("prompt overlay");
            let card = selector_rect(&renderer, ".prompt-card").expect("prompt card");
            assert!(
                strip.width() > 0.5 && strip.height() >= 30.0,
                "{tag}: .music-strip collapsed {strip:?}"
            );
            assert!(strip.inside(viewport), "{tag}: {strip:?} vs {viewport:?}");
            assert!(
                strip.bottom <= footer.top + 0.5,
                "{tag}: .music-strip {strip:?} overlaps .footer {footer:?}"
            );
            assert!(
                overlay.bottom <= strip.top + 0.5,
                "{tag}: overlay {overlay:?} covers music strip {strip:?}"
            );
            assert!(
                card.inside(overlay),
                "{tag}: prompt card {card:?} overflows overlay {overlay:?}"
            );
        }
    }
}
