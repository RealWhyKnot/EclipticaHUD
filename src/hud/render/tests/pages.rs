use super::*;

#[test]
fn stage_table_never_leaves_its_card() {
    use crate::game::run::{BossFight, Run};
    let stage = |index: u64| BossFight {
        name: if index.is_multiple_of(3) {
            "Stage_BringersDesert".into()
        } else {
            format!("Stage_SomeUnlistedPlaceWithAVeryLongName{index}")
        },
        start_timestamp: 1000 + index * 600,
        end_timestamp: Some(1000 + index * 600 + 599),
        damage: 987_654_321_987 - index,
        taken: 98_765_432_198 + index,
        max_dealt: crate::numeric::to_u32((index % 4) * 25_000),
        ..Default::default()
    };
    let mut game_state = GameState::default();
    game_state.runs.push(Run {
        start_timestamp: 1000,
        end_timestamp: Some(1000 + 30 * 600),
        stages: (0..30).map(stage).collect(),
        ..Default::default()
    });
    let visible = crate::hud::render::splits_visible_rows(LOGICAL_HEIGHT, false);
    for dpi in [96u32, 120, 144, 192] {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        let viewport = viewport_rect(&renderer);
        for split_top in [0usize, 7, 999] {
            let shown_frame = Frame {
                flags: frame()
                    .flags
                    .with(Flag::RunSelected, true)
                    .with(Flag::GroupSelected, true)
                    .with(Flag::StagesButton, true)
                    .with(Flag::Stages, true),
                view_group: Some(20),
                group_pages: 30,
                split_top,
                now: 1000 + 30 * 600,
                hover: None,
                ..frame()
            };
            renderer.draw_main(&game_state, &shown_frame);
            let card = selector_rect(&renderer, ".splits-card").expect("splits card");
            assert!(card.inside(viewport), "{dpi} top={split_top}: {card:?}");
            let head = selector_rect(&renderer, ".splits-head").expect("splits head");
            let button = id_rect(&renderer, "hit-stages").expect("stages button");
            let total = selector_rect(&renderer, ".splits-total").expect("splits total");
            assert!(head.inside(card), "{dpi} top={split_top}");
            assert!(button.inside(head), "{dpi} top={split_top}");
            assert!(
                total.inside(card),
                "{dpi} top={split_top}: {total:?} vs {card:?}"
            );

            let rows = renderer.doc().query_selector_all(".splits-row").unwrap();
            assert_eq!(rows.len(), visible, "{dpi} top={split_top}");
            for row_id in rows {
                let row_rect = RectF::from_bounding(
                    renderer
                        .doc()
                        .get_client_bounding_rect(row_id)
                        .expect("split row"),
                );
                assert!(
                    row_rect.left >= card.left - 0.5 && row_rect.right <= card.right + 0.5,
                    "{dpi} top={split_top}: row {row_rect:?} escapes {card:?}"
                );
            }
            let has_current = renderer
                .doc()
                .query_selector(".splits-row.current")
                .unwrap()
                .is_some();
            let shown_start = split_top.min(30 - visible);
            let want_current = (shown_start..shown_start + visible).contains(&20);
            assert_eq!(
                has_current, want_current,
                "current row at {dpi} top {split_top}"
            );
        }
    }
}

#[test]
fn long_boss_names_stay_in_the_title_slot() {
    for dpi in [96u32, 120, 144, 192] {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        let viewport = viewport_rect(&renderer);
        for boss in LONG_BOSSES {
            let id = boss.repeat(8);
            assert!(
                crate::game::names::boss_name(&id).chars().count() > 100,
                "{dpi} {boss}"
            );
            let (game_state, now) = boss_fight(&id);
            renderer.draw_main(&game_state, &Frame { now, ..frame() });
            let card = selector_rect(&renderer, ".boss-card").expect("boss card");
            let head = selector_rect(&renderer, ".boss-head").expect("boss head");
            let title = selector_rect(&renderer, ".boss-name").expect("boss name");
            assert!(card.inside(viewport), "{dpi} {boss}");
            assert!(title.inside(head), "{dpi} {boss}: {title:?} vs {head:?}");
            assert!(title.inside(card), "{dpi} {boss}: {title:?} vs {card:?}");
            if let Some(pager) = selector_rect(&renderer, ".fight-pager") {
                assert!(
                    !title.overlaps(pager),
                    "{dpi} {boss}: {title:?} overlaps {pager:?}"
                );
            }
        }
    }
}

#[test]
fn long_boss_names_stay_in_the_log_body() {
    let mut renderer = Renderer::new(96, LOG_WIDTH, LOG_HEIGHT);
    let viewport = viewport_rect(&renderer);
    for boss in LONG_BOSSES {
        let (game_state, _) = boss_fight(&boss.repeat(8));
        renderer.draw_log(timeline::live(&game_state), &log_view(Filter::All));
        let log_viewport = selector_rect(&renderer, ".log-viewport").expect("log viewport");
        assert!(log_viewport.inside(viewport), "{boss}");
        let rows = renderer
            .doc()
            .query_selector_all(".log-row, .log-fight-sep")
            .unwrap();
        assert!(!rows.is_empty(), "{boss}");
        for row_id in rows {
            let row_rect = RectF::from_bounding(
                renderer
                    .doc()
                    .get_client_bounding_rect(row_id)
                    .expect("log row"),
            );
            assert!(
                row_rect.left >= log_viewport.left - 0.5
                    && row_rect.right <= log_viewport.right + 0.5,
                "{boss}: {row_rect:?} escapes {log_viewport:?}"
            );
        }
    }
}

#[test]
fn missed_pages_show_no_damage_numbers() {
    let game_state = caught_up();
    let run = &game_state.runs[0];
    assert!(run.page(0).unwrap().is_missed);
    assert!(!run.page(1).unwrap().is_missed);
    let splits = game_state.run_splits(0, u64::MAX);
    assert_eq!(splits.len(), 2);
    assert!(splits[0].is_missed);
    assert!(!splits[1].is_missed);

    for dpi in [96u32, 120, 144, 192] {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        let viewport = viewport_rect(&renderer);
        let [page, splits_frame] = missed_frames(&game_state);

        renderer.draw_main(&game_state, &page);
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
                .query_selector("#hit-info-dealt-0 .ink-dim")
                .unwrap()
                .is_some(),
            "{dpi}"
        );
        assert!(
            renderer
                .doc()
                .query_selector("#hit-info-dealt-0 .ink-amber")
                .unwrap()
                .is_none(),
            "{dpi}"
        );
        assert!(
            renderer
                .doc()
                .query_selector("#hit-info-dealt-graph .graph-empty")
                .unwrap()
                .is_some(),
            "{dpi}"
        );

        renderer.draw_main(&game_state, &splits_frame);
        assert!(
            selector_rect(&renderer, ".splits-card")
                .unwrap()
                .inside(viewport)
        );
    }
}

#[test]
#[ignore = "writes images for review"]
fn write_missed_page_images() {
    let tag = std::env::var("EHUD_PICK").unwrap_or_else(|_| "after".into());
    let game_state = caught_up();
    let (width, height) = (
        crate::numeric::to_u32(LOGICAL_WIDTH),
        crate::numeric::to_u32(LOGICAL_HEIGHT),
    );
    let mut sheet = Sheet::new(width * 2 + 12, height);
    for (index, frame) in missed_frames(&game_state).iter().enumerate() {
        let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        renderer.draw_main(&game_state, frame);
        sheet.put(
            &renderer,
            crate::numeric::to_u32(index) * (width + 12),
            0,
            (0, 0, LOGICAL_WIDTH, LOGICAL_HEIGHT),
        );
    }
    sheet.save(&format!("missed_{tag}.png"));
}

#[test]
fn sync_tag_shows_in_the_run_line() {
    for dpi in [96u32, 120, 144, 192] {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        for (_, game_state, sync) in sync_frames() {
            renderer.draw_main(
                &game_state,
                &Frame {
                    now: sync_now(),
                    sync,
                    ..frame()
                },
            );
            let pager = selector_rect(&renderer, ".run-pager").expect("run pager");
            let prev = id_rect(&renderer, "hit-run-prev").expect("run prev");
            let label = id_rect(&renderer, "hit-info-run-row").expect("run row");
            let next = id_rect(&renderer, "hit-run-next").expect("run next");
            assert!(label.inside(pager), "{dpi}");
            assert!(!prev.overlaps(label) && !label.overlaps(next), "{dpi}");
            let has_tag = renderer
                .doc()
                .query_selector("#hit-info-run-row > span")
                .unwrap()
                .is_some();
            match sync {
                RunSync::Waiting | RunSync::Done => assert!(has_tag, "{dpi}"),
                RunSync::Idle => assert!(!has_tag, "{dpi}"),
            }
        }
    }
}

#[test]
#[ignore = "writes images for review"]
fn write_sync_images() {
    let (width, height) = (
        crate::numeric::to_u32(LOGICAL_WIDTH),
        crate::numeric::to_u32(LOGICAL_HEIGHT),
    );
    let mut sheet = Sheet::new(width * 3 + 24, height);
    for (index, (_, game_state, sync)) in sync_frames().iter().enumerate() {
        let left = crate::numeric::to_u32(index) * (width + 12);
        let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        renderer.draw_main(
            game_state,
            &Frame {
                now: sync_now(),
                sync: *sync,
                ..frame()
            },
        );
        sheet.put(&renderer, left, 0, (0, 0, LOGICAL_WIDTH, LOGICAL_HEIGHT));
    }
    sheet.save("sync.png");
}
