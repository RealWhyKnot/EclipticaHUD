use super::*;

fn assert_hit_elements_in_bounds(renderer: &Renderer, label: &str) {
    let viewport = viewport_rect(renderer);
    let nodes = renderer.doc().query_selector_all("[id^=\"hit-\"]").unwrap();
    assert!(!nodes.is_empty(), "{label}: expected hit elements");
    let mut visible_count = 0usize;
    for node_id in nodes {
        let Some(bounding) = renderer.doc().get_client_bounding_rect(node_id) else {
            continue;
        };
        let rect = RectF::from_bounding(bounding);
        if rect.width() <= 0.5 || rect.height() <= 0.5 {
            continue;
        }
        visible_count += 1;
        let hit_id = renderer
            .doc()
            .get_node(node_id)
            .and_then(|node| node.attrs())
            .and_then(|attrs| {
                attrs
                    .iter()
                    .find(|attr| AsRef::<str>::as_ref(&attr.name.local) == "id")
            })
            .map_or("unknown", |attr| attr.value.as_str());
        assert!(
            rect.left >= viewport.left - 0.5 && rect.right <= viewport.right + 0.5,
            "{label} #{hit_id}: horizontal overflow {rect:?} vs {viewport:?}"
        );
        assert!(
            rect.top >= viewport.top - 0.5 && rect.bottom <= viewport.bottom + 0.5,
            "{label} #{hit_id}: vertical overflow {rect:?} vs {viewport:?}"
        );
    }
    assert!(visible_count > 0, "{label}: no visible hit elements");
}

fn assert_music_strip_visible(renderer: &Renderer, label: &str) {
    let viewport = viewport_rect(renderer);
    let strip = selector_rect(renderer, ".music-strip").expect("music strip");
    let footer = selector_rect(renderer, ".footer").expect("footer");
    assert!(
        strip.width() > 0.5 && strip.height() >= 30.0,
        "{label}: .music-strip collapsed {strip:?}"
    );
    assert!(
        strip.inside(viewport),
        "{label}: .music-strip {strip:?} outside {viewport:?}"
    );
    assert!(
        strip.bottom <= footer.top + 0.5,
        "{label}: .music-strip {strip:?} overlaps .footer {footer:?}"
    );
}

fn populated_log_state() -> GameState {
    let mut game_state = GameState::default();
    for index in 0..35 {
        game_state.feed(&format!(
            "2026.09.07 09:12:{:02} Debug      -  damage has been taken: {}, from source: (Kakarot) attack_Kick",
            index % 60,
            50 + index * 3
        ));
    }
    game_state.feed(
        "2026.09.07 09:13:00 Debug      -  ECLIPTICA - now fighting boss: Hakli(Clone) on phase: 0.7",
    );
    game_state.feed("2026.09.07 09:13:01 Debug      -  ownership of Hakli transferred to Me (Alt)");
    game_state
}

fn ten_page_history_state() -> (GameState, u64) {
    let mut game_state = GameState::default();
    let feed = |state: &mut GameState, minute: u64, second: u64, message: &str| {
        state.feed(&format!(
            "2026.10.26 15:{minute:02}:{second:02} Debug      -  {message}"
        ));
    };
    let stages = [
        ("Stage_Hall of Beginnings", "0"),
        ("Stage_Hallow", "0.2"),
        ("Stage_BringersDesert", "0.4"),
        ("Stage_Forest", "0.6"),
        ("Stage_Test", "0.8"),
    ];
    for (stage_index, (stage_name, phase)) in stages.iter().enumerate() {
        let base_min = crate::numeric::to_u64(stage_index) * 2;
        feed(
            &mut game_state,
            base_min,
            0,
            &format!(
                "ECLIPTICA - now in stage: {stage_name} on phase: {phase} as class: Spellhammer"
            ),
        );
        feed(&mut game_state, base_min, 20, "Dealing 4000 STRIKE damage");
        feed(
            &mut game_state,
            base_min,
            40,
            "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0",
        );
        feed(
            &mut game_state,
            base_min + 1,
            0,
            "Dealing 9000 STRIKE damage",
        );
        feed(
            &mut game_state,
            base_min + 1,
            10,
            "damage has been taken: 45, from source: (Nan) attack_Slam",
        );
        feed(
            &mut game_state,
            base_min + 1,
            30,
            "Boss Nan dead, personal damage dealt: ",
        );
        feed(&mut game_state, base_min + 1, 30, "STRIKE DMG: 9000");
        feed(&mut game_state, base_min + 1, 30, "NON-STRIKE DMG: 0");
        feed(
            &mut game_state,
            base_min + 1,
            40,
            "ECLIPTICA - now in intermission",
        );
    }
    let now = crate::game::event::split_line("2026.10.26 15:10:00 Debug      -  x")
        .unwrap()
        .timestamp;
    assert_eq!(game_state.runs[0].pages().len(), 10);
    (game_state, now)
}

#[test]
fn main_hud_responsive_states_stay_in_bounds() {
    let (game_state, now) = fight_log(25, true);
    let base_flags = frame().flags;

    let mut narrow = Renderer::new(96, 300, 480);
    narrow.draw_main(&game_state, &Frame { now, ..frame() });
    assert_hit_elements_in_bounds(&narrow, "main-narrow");
    assert!(
        selector_rect(&narrow, ".titlebar")
            .unwrap()
            .inside(viewport_rect(&narrow))
    );
    assert!(
        selector_rect(&narrow, ".footer")
            .unwrap()
            .inside(viewport_rect(&narrow))
    );

    let mut default = Renderer::new(96, 360, 640);
    default.draw_main(&game_state, &Frame { now, ..frame() });
    assert_hit_elements_in_bounds(&default, "main-default");

    let music_frame = Frame {
        now,
        flags: base_flags.with(Flag::Music, true),
        music_track: Some("Okh-AFhiMaY"),
        ..frame()
    };
    for (width, height, tag) in [
        (300, 520, "main-narrow-music"),
        (360, 580, "main-compact-music"),
        (360, 680, "main-music"),
        (560, 680, "main-wide-music"),
    ] {
        let mut music = Renderer::new(96, width, height);
        music.draw_main(&game_state, &music_frame);
        assert_hit_elements_in_bounds(&music, tag);
        assert_music_strip_visible(&music, tag);
    }

    let mut wide = Renderer::new(96, 600, 760);
    wide.draw_main(&game_state, &Frame { now, ..frame() });
    assert_hit_elements_in_bounds(&wide, "main-wide");
    let dealt_graph = id_rect(&wide, "hit-info-dealt-graph").expect("wide dealt graph");
    assert!(
        dealt_graph.height() > 120.0,
        "wide dealt graph should fill stretched card: {dealt_graph:?}"
    );

    let settings_frame = Frame {
        now,
        flags: base_flags.with(Flag::SettingsOpen, true),
        music_cache_bytes: 4096,
        ..frame()
    };
    for (width, height, tag) in [
        (300, 480, "settings-narrow"),
        (360, 640, "settings-default"),
        (600, 760, "settings-wide"),
    ] {
        let mut renderer = Renderer::new(96, width, height);
        renderer.draw_main(&game_state, &settings_frame);
        assert_hit_elements_in_bounds(&renderer, tag);
    }

    let settings_music_frame = Frame {
        now,
        flags: base_flags
            .with(Flag::SettingsOpen, true)
            .with(Flag::Music, true),
        music_track: Some("Okh-AFhiMaY"),
        music_cache_bytes: 4096,
        ..frame()
    };
    for (width, height, tag) in [
        (300, 520, "settings-narrow-music"),
        (360, 680, "settings-default-music"),
    ] {
        let mut renderer = Renderer::new(96, width, height);
        renderer.draw_main(&game_state, &settings_music_frame);
        assert_hit_elements_in_bounds(&renderer, tag);
        let overlay = selector_rect(&renderer, ".settings-overlay").expect("settings overlay");
        let strip = selector_rect(&renderer, ".music-strip").expect("music strip");
        assert!(
            overlay.bottom <= strip.top + 0.5,
            "{tag}: overlay {overlay:?} covers music strip {strip:?}"
        );
        let (mute_x, mute_y) = renderer
            .hit_center_px("music-mute")
            .expect("music mute center");
        assert_eq!(renderer.hit_test(mute_x, mute_y), Some(Hit::MusicMute));
    }
}

#[test]
fn main_splits_and_prompts_stay_in_bounds() {
    let (game_state, now) = fight_log(25, true);
    let base_flags = frame().flags;
    let caught = caught_up();
    let [_, splits_frame] = missed_frames(&caught);
    for (width, height, tag) in [
        (300, 480, "splits-narrow"),
        (360, 640, "splits-default"),
        (360, 900, "splits-tall"),
    ] {
        let mut renderer = Renderer::new(96, width, height);
        renderer.draw_main(&caught, &splits_frame);
        assert_hit_elements_in_bounds(&renderer, tag);
    }

    let splits_music_frame = Frame {
        flags: splits_frame.flags.with(Flag::Music, true),
        music_track: Some("Okh-AFhiMaY"),
        ..splits_frame
    };
    for (width, height, tag) in [
        (300, 520, "splits-narrow-music"),
        (360, 680, "splits-default-music"),
    ] {
        let mut renderer = Renderer::new(96, width, height);
        renderer.draw_main(&caught, &splits_music_frame);
        assert_hit_elements_in_bounds(&renderer, tag);
        assert_music_strip_visible(&renderer, tag);
    }

    let mut prompt_renderer = Renderer::new(96, 360, 640);
    prompt_renderer.draw_main(
        &game_state,
        &Frame {
            now,
            ..prompt_frame(Badge::Ready("v2026.12.05.1".to_string()))
        },
    );
    assert_hit_elements_in_bounds(&prompt_renderer, "update-prompt");

    prompt_renderer.draw_main(
        &game_state,
        &Frame {
            now,
            flags: base_flags.with(Flag::UsageAsk, true),
            ..frame()
        },
    );
    assert_hit_elements_in_bounds(&prompt_renderer, "usage-prompt");
}

#[test]
fn narrow_main_history_strip_and_update_badge_stay_in_bounds() {
    let (game_state, now) = ten_page_history_state();
    let shown_frame = Frame {
        now,
        flags: frame()
            .flags
            .with(Flag::RunSelected, true)
            .with(Flag::GroupSelected, true),
        view_run: Some(0),
        view_group: Some(4),
        group_pages: 10,
        pages: 1,
        update: Badge::Ready("v2026.12.31.10".to_string()),
        ..frame()
    };
    let mut renderer = Renderer::new(96, 300, 480);
    renderer.draw_main(&game_state, &shown_frame);
    assert_hit_elements_in_bounds(&renderer, "main-narrow-history-update");

    let card = selector_rect(&renderer, ".boss-card").expect("boss card");
    let strip = id_rect(&renderer, "hit-info-pages").expect("history strip");
    assert!(strip.inside(card), "strip {strip:?} vs card {card:?}");
    let pills = renderer.doc().query_selector_all(".strip-pill").unwrap();
    assert!(!pills.is_empty());
    assert!(pills.len() < 10, "narrow strip should cap pill count");
    for pill_id in pills {
        let rect = RectF::from_bounding(
            renderer
                .doc()
                .get_client_bounding_rect(pill_id)
                .expect("strip pill"),
        );
        assert!(rect.inside(card), "pill {rect:?} vs card {card:?}");
    }

    let footer = selector_rect(&renderer, ".footer").expect("footer");
    let ids = [
        "hit-info-vr",
        "hit-info-log-dot",
        "hit-info-discord",
        "hit-update",
    ];
    let rects: Vec<RectF> = ids
        .iter()
        .map(|element_id| id_rect(&renderer, element_id).expect("footer item"))
        .collect();
    for (element_id, rect) in ids.iter().zip(&rects) {
        assert!(rect.inside(footer), "{element_id}: {rect:?} vs {footer:?}");
    }
    for pair in rects.windows(2) {
        assert!(!pair[0].overlaps(pair[1]), "footer overlap {pair:?}");
        assert!(pair[0].right <= pair[1].left + 0.5, "footer order {pair:?}");
    }
}

#[test]
fn main_hud_breakpoint_switches_stacked_and_side_by_side() {
    let (game_state, now) = fight_log(25, false);
    let test_frame = Frame { now, ..frame() };

    let mut default = Renderer::new(96, 360, 640);
    default.draw_main(&game_state, &test_frame);
    let dealt_default = id_rect(&default, "hit-info-dealt-0").expect("default dealt");
    let taken_default = id_rect(&default, "hit-info-taken-0").expect("default taken");
    assert!(
        taken_default.top > dealt_default.top,
        "default should stack vertically: dealt={dealt_default:?} taken={taken_default:?}"
    );

    let mut wide = Renderer::new(96, 600, 760);
    wide.draw_main(&game_state, &test_frame);
    let dealt_wide = id_rect(&wide, "hit-info-dealt-0").expect("wide dealt");
    let taken_wide = id_rect(&wide, "hit-info-taken-0").expect("wide taken");
    assert!(
        taken_wide.left > dealt_wide.left,
        "wide should sit side-by-side: dealt={dealt_wide:?} taken={taken_wide:?}"
    );
    assert!(
        dealt_wide.top < taken_wide.bottom && taken_wide.top < dealt_wide.bottom,
        "wide cards should share y range: dealt={dealt_wide:?} taken={taken_wide:?}"
    );
}

fn party_view(party_pane: &PartyPane, is_vr: bool) -> PartyView<'_> {
    PartyView {
        pane: party_pane,
        hover: None,
        pressed: None,
        tip: None,
        is_vr,
        is_copied: false,
    }
}

#[test]
fn party_hud_responsive_states_stay_in_bounds() {
    let large_rows: Vec<PartyRow> = (0..20)
        .map(|index| {
            party_row(
                &format!("Player_{index}"),
                index == 18,
                500_000 - crate::numeric::to_u64(index) * 10_000,
                crate::numeric::to_u64(index) * 500,
                None,
                5_000,
            )
        })
        .collect();
    let populated = PartyPane {
        pages: 2,
        page: 1,
        ..pane(large_rows)
    };

    for (width, height, tag) in [
        (280, 300, "party-narrow"),
        (360, 420, "party-default"),
        (360, 500, "party-mid-tall"),
        (560, 640, "party-wide"),
    ] {
        let mut renderer = Renderer::new(96, width, height);
        renderer.draw_party(&party_view(&populated, false));
        assert_hit_elements_in_bounds(&renderer, tag);
        let board = selector_rect(&renderer, ".party-board").expect("party board");
        for row_id in renderer.doc().query_selector_all(".party-row").unwrap() {
            let row_rect = RectF::from_bounding(
                renderer
                    .doc()
                    .get_client_bounding_rect(row_id)
                    .expect("party row"),
            );
            assert!(row_rect.inside(board), "{tag}: {row_rect:?} vs {board:?}");
        }
    }

    let off_pane = PartyPane {
        is_enabled: false,
        saved: None,
        rows: Vec::new(),
        ..pane(Vec::new())
    };
    let mut off_renderer = Renderer::new(96, 360, 420);
    off_renderer.draw_party(&party_view(&off_pane, false));
    assert_hit_elements_in_bounds(&off_renderer, "party-off");
}

#[test]
fn narrow_party_footer_with_mode_pager_and_copy_stays_in_bounds() {
    let mut rows = sample_party();
    rows[0].boss_strike = 400_000;
    let shown = PartyPane {
        pages: 3,
        page: 1,
        ..pane(rows)
    };
    let mut renderer = Renderer::new(96, 280, 300);
    renderer.draw_party(&party_view(&shown, false));
    assert_hit_elements_in_bounds(&renderer, "party-narrow-full-footer");

    let footer = selector_rect(&renderer, ".party-footer").expect("party footer");
    let ids = [
        "hit-party-mode",
        "hit-party-older",
        "hit-party-newer",
        "hit-party-copy",
    ];
    let rects: Vec<RectF> = ids
        .iter()
        .map(|element_id| id_rect(&renderer, element_id).expect("party footer control"))
        .collect();
    for (element_id, rect) in ids.iter().zip(&rects) {
        assert!(rect.inside(footer), "{element_id}: {rect:?} vs {footer:?}");
    }
    for pair in rects.windows(2) {
        assert!(!pair[0].overlaps(pair[1]), "party footer overlap {pair:?}");
        assert!(pair[0].right <= pair[1].left + 0.5, "party footer {pair:?}");
    }
}

#[test]
fn log_hud_responsive_states_stay_in_bounds() {
    let empty_state = GameState::default();
    let full_state = populated_log_state();
    let view = log_view(Filter::All);

    for (width, height, tag) in [
        (320, 320, "log-narrow"),
        (420, 560, "log-default"),
        (720, 800, "log-wide"),
    ] {
        let mut renderer = Renderer::new(96, width, height);
        renderer.draw_log(timeline::live(&empty_state), &view);
        assert_hit_elements_in_bounds(&renderer, &format!("{tag}-empty"));
        renderer.draw_log(timeline::live(&full_state), &view);
        assert_hit_elements_in_bounds(&renderer, &format!("{tag}-full"));
    }
}

#[test]
fn vr_mode_hides_desktop_controls_and_keeps_transparent_corners() {
    let (game_state, now) = fight_log(20, false);
    let test_frame = Frame { now, ..frame() };

    let mut desktop_main = Renderer::new(96, 360, 640);
    desktop_main.draw_main(&game_state, &test_frame);
    assert_eq!(desktop_main.rgba_bytes()[3], 255);
    assert!(has_visible_box(&desktop_main, "hit-close"));
    assert!(has_visible_box(&desktop_main, "hit-settings"));

    let mut vr_main = Renderer::new(96, 360, 640);
    vr_main.draw_main_vr(&game_state, &test_frame);
    assert_hit_elements_in_bounds(&vr_main, "main-vr");
    assert!(!has_visible_box(&vr_main, "hit-close"));
    assert!(!has_visible_box(&vr_main, "hit-settings"));
    assert_eq!(
        vr_main.rgba_bytes()[3],
        0,
        "main VR corner (0,0) must be transparent"
    );

    let party_pane = pane(sample_party());
    let mut vr_party = Renderer::new(96, 360, 420);
    vr_party.draw_party(&PartyView {
        pane: &party_pane,
        hover: None,
        pressed: None,
        tip: None,
        is_vr: true,
        is_copied: false,
    });
    assert_hit_elements_in_bounds(&vr_party, "party-vr");
    assert!(!has_visible_box(&vr_party, "hit-party-close"));
    assert!(!has_visible_box(&vr_party, "hit-party-toggle"));
    assert_eq!(
        vr_party.rgba_bytes()[3],
        0,
        "party VR corner (0,0) must be transparent"
    );
}

#[test]
fn dynamic_resize_updates_hit_targets_and_layout() {
    let (game_state, now) = fight_log(25, false);
    let test_frame = Frame { now, ..frame() };
    let mut renderer = Renderer::new(96, 360, 640);

    for (width, height, expect_wide) in [(360, 640, false), (600, 760, true), (300, 480, false)] {
        renderer.resize(96, width, height);
        renderer.draw_main(&game_state, &test_frame);
        assert_eq!(renderer.logical_width(), width);
        assert_eq!(renderer.logical_height(), height);

        let dealt = id_rect(&renderer, "hit-info-dealt-0").expect("dealt");
        let taken = id_rect(&renderer, "hit-info-taken-0").expect("taken");
        if expect_wide {
            assert!(taken.left > dealt.left, "wide resize {width}x{height}");
        } else {
            assert!(taken.top > dealt.top, "stacked resize {width}x{height}");
        }

        for hit in [
            Hit::Close,
            Hit::Settings,
            Hit::Party,
            Hit::Log,
            Hit::Pin,
            Hit::Mute,
        ] {
            let (center_x, center_y) = renderer
                .hit_center_px(hit.attr_name())
                .expect("resized button center");
            assert_eq!(
                renderer.hit_test_where(center_x, center_y, |candidate| candidate == hit),
                Some(hit),
                "resize {width}x{height} hit {hit:?}"
            );
        }
    }
}
