use super::*;

#[test]
fn close_button_inside_hit() {
    let game_state = smoke_game_state();
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    renderer.draw_main(&game_state, &frame());
    let viewport = viewport_rect(&renderer);
    let titlebar = selector_rect(&renderer, ".titlebar").expect("titlebar exists");
    let order = [Hit::Party, Hit::Settings, Hit::Pin, Hit::Log, Hit::Close];
    let mut rects = Vec::new();
    for hit in order {
        let rect = id_rect(&renderer, &format!("hit-{}", hit.attr_name())).expect("button rect");
        assert!(rect.width() > 0.0 && rect.height() > 0.0, "{hit:?}");
        assert!(rect.inside(titlebar), "{hit:?}: {rect:?} vs {titlebar:?}");
        assert!(rect.inside(viewport), "{hit:?}: {rect:?} vs {viewport:?}");
        let (center_x, center_y) = renderer
            .hit_center_px(hit.attr_name())
            .expect("button center");
        assert_eq!(renderer.hit_test(center_x, center_y), Some(hit));
        rects.push(rect);
    }
    for pair in rects.windows(2) {
        assert!(!pair[0].overlaps(pair[1]), "{pair:?}");
        assert!(pair[0].right <= pair[1].left + 0.5, "{pair:?}");
    }
}

#[test]
fn toolbar_ink_gaps() {
    let game_state = smoke_game_state();
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    renderer.draw_main(&game_state, &frame());
    let buttons = [
        "hit-party",
        "hit-settings",
        "hit-pin",
        "hit-log",
        "hit-close",
    ];
    let rects: Vec<RectF> = buttons
        .iter()
        .map(|element_id| id_rect(&renderer, element_id).expect("toolbar button rect"))
        .collect();
    let gaps: Vec<f32> = rects
        .windows(2)
        .map(|pair| pair[1].left - pair[0].right)
        .collect();
    let low = gaps.iter().copied().fold(f32::INFINITY, f32::min);
    let high = gaps.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    assert!(high - low <= 2.0, "toolbar rects {rects:?} gaps {gaps:?}");
    let first_center_y = f32::midpoint(rects[0].top, rects[0].bottom);
    for rect in &rects[1..] {
        let center_y = f32::midpoint(rect.top, rect.bottom);
        assert!(
            (center_y - first_center_y).abs() <= 1.0,
            "toolbar misaligned: {rects:?}"
        );
    }
}

#[test]
fn footer_text_fits_its_regions() {
    let game_state = smoke_game_state();
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let viewport = viewport_rect(&renderer);
    let badges = [
        (Badge::None, "hit-info-version"),
        (Badge::Ready("v2026.12.31.10".to_string()), "hit-update"),
        (Badge::Failed("v2026.12.31.10".to_string()), "hit-update"),
    ];
    for (badge, version_id) in badges {
        renderer.draw_main(
            &game_state,
            &Frame {
                update: badge,
                ..frame()
            },
        );
        let footer = selector_rect(&renderer, ".footer").expect("footer exists");
        assert!(footer.inside(viewport), "footer {footer:?}");
        let ids = [
            "hit-info-vr",
            "hit-info-log-dot",
            "hit-info-discord",
            version_id,
        ];
        let rects: Vec<RectF> = ids
            .iter()
            .map(|element_id| id_rect(&renderer, element_id).expect("footer item"))
            .collect();
        for (element_id, rect) in ids.iter().zip(&rects) {
            assert!(rect.width() > 0.0 && rect.height() > 0.0, "{element_id}");
            assert!(rect.inside(footer), "{element_id}: {rect:?} vs {footer:?}");
            assert!(
                rect.inside(viewport),
                "{element_id}: {rect:?} vs {viewport:?}"
            );
        }
        for first in 0..rects.len() {
            for second in (first + 1)..rects.len() {
                assert!(
                    !rects[first].overlaps(rects[second]),
                    "{} overlaps {}: {:?} vs {:?}",
                    ids[first],
                    ids[second],
                    rects[first],
                    rects[second]
                );
            }
        }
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
    let game_state = smoke_game_state();
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let viewport = viewport_rect(&renderer);
    let base_frame = frame();
    renderer.draw_main(&game_state, &base_frame);
    assert_eq!(pixel_at(&renderer, 2, 2), BACKGROUND);
    assert!(selector_rect(&renderer, ".progress-fill").is_some());
    assert!(selector_rect(&renderer, ".boss-card.tone-boss").is_some());
    assert!(
        selector_rect(&renderer, ".dealt-card")
            .unwrap()
            .inside(viewport)
    );
    assert!(
        selector_rect(&renderer, ".taken-card")
            .unwrap()
            .inside(viewport)
    );
    assert!(
        renderer
            .doc()
            .query_selector_all(".attack-row")
            .unwrap()
            .len()
            >= 2
    );
    assert!(
        renderer
            .doc()
            .query_selector("#hit-close.ctrl-hover")
            .unwrap()
            .is_some()
    );

    let warned = Frame {
        warning_progress: 0.5,
        ..frame()
    };
    renderer.draw_main(&game_state, &warned);
    let banner = selector_rect(&renderer, ".token-banner").expect("token banner exists");
    assert!(banner.inside(viewport), "banner {banner:?}");
    renderer.draw_main(&game_state, &frame());
    assert!(
        renderer
            .doc()
            .query_selector(".token-banner")
            .unwrap()
            .is_none()
    );

    for environment in [Environment::NotInWorld, Environment::NoVrchat] {
        renderer.draw_main(
            &game_state,
            &Frame {
                environment,
                ..frame()
            },
        );
        assert!(
            renderer
                .doc()
                .query_selector(".progress-track")
                .unwrap()
                .is_none()
        );
        assert!(
            renderer
                .doc()
                .query_selector(".boss-card.tone-boss")
                .unwrap()
                .is_none()
        );
    }
}

#[test]
fn draw_smoke_ended_and_settings() {
    const LINE_PREFIX: &str = "2026.09.07 09:12:28 Debug      -  ";
    let mut game_state = smoke_game_state();
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let viewport = viewport_rect(&renderer);
    game_state.feed(&format!("{LINE_PREFIX}ECLIPTICA - now in lobby"));
    let ended = Frame {
        view_run: None,
        view_group: None,
        pages: 2,
        view_page: 1,
        ..frame()
    };
    renderer.draw_main(&game_state, &ended);
    assert!(
        renderer
            .doc()
            .query_selector(".progress-track")
            .unwrap()
            .is_none()
    );

    let settings = Frame {
        flags: frame().flags.with(Flag::SettingsOpen, true),
        scale: 2.0,
        alpha: 30,
        ..frame()
    };
    renderer.draw_main(&game_state, &settings);
    let settings_card = selector_rect(&renderer, ".settings-card").expect("settings card");
    assert!(settings_card.inside(viewport), "settings {settings_card:?}");
    renderer.draw_main(&game_state, &frame());
    assert!(
        renderer
            .doc()
            .query_selector(".settings-card")
            .unwrap()
            .is_none()
    );
}

#[test]
fn draw_smoke_cards() {
    const LINE_PREFIX: &str = "2026.09.07 09:12:28 Debug      -  ";
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let viewport = viewport_rect(&renderer);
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
    assert!(
        renderer
            .doc()
            .query_selector(".boss-card.tone-stage")
            .unwrap()
            .is_some()
    );
    assert!(
        renderer
            .doc()
            .query_selector(".boss-clearing-row")
            .unwrap()
            .is_some()
    );
    assert!(
        !renderer
            .doc()
            .query_selector_all(".attack-row")
            .unwrap()
            .is_empty()
    );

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
    assert!(
        renderer
            .doc()
            .query_selector(".boss-result-row")
            .unwrap()
            .is_some()
    );
    assert!(
        renderer
            .doc()
            .query_selector(".boss-card.tone-boss")
            .unwrap()
            .is_none()
    );

    let flashing = Frame {
        taken_flash_progress: 0.0,
        hover: Some(Hit::Log),
        pressed: Some(Hit::RunPrevious),
        ..frame()
    };
    renderer.draw_main(&game_state, &flashing);
    assert!(
        renderer
            .doc()
            .query_selector("#hit-log.ctrl-hover")
            .unwrap()
            .is_some()
    );
    assert!(
        renderer
            .doc()
            .query_selector(".taken-card")
            .unwrap()
            .is_some()
    );

    let tipped = Frame {
        tip: Some(Hit::Log),
        ..frame()
    };
    renderer.draw_main(&game_state, &tipped);
    let tip_box = id_rect(&renderer, "hud-tip-box").expect("tooltip box exists");
    assert!(tip_box.width() > 0.0 && tip_box.height() > 0.0);
    assert!(
        tip_box.inside(viewport),
        "tooltip {tip_box:?} vs {viewport:?}"
    );
    assert!(!is_tip_ready(None));
    assert!(!is_tip_ready(Some(std::time::Instant::now())));
}
