use super::*;

fn has_selector(renderer: &Renderer, selector: &str) -> bool {
    renderer.doc().query_selector(selector).unwrap().is_some()
}

#[test]
fn past_run_tags_and_no_boss_page() {
    let feed = |game_state: &mut GameState, time: &str, message: &str| {
        game_state.feed(&format!("2026.09.15 {time} Debug      -  {message}"));
    };
    let mut game_state = GameState::default();
    feed(
        &mut game_state,
        "01:09:15",
        "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Thaumaturge",
    );
    feed(&mut game_state, "01:10:00", "Dealing 1688 STRIKE damage");
    feed(&mut game_state, "01:22:49", "[Behaviour] OnLeftRoom");
    feed(
        &mut game_state,
        "01:30:00",
        "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Thaumaturge",
    );
    feed(
        &mut game_state,
        "01:32:00",
        "ECLIPTICA - now fighting boss: DarkMouth(Clone) on phase: 0",
    );
    feed(
        &mut game_state,
        "01:34:00",
        "Boss DarkMouth dead, personal damage dealt: ",
    );
    feed(&mut game_state, "01:34:00", "STRIKE DMG: 900");
    feed(&mut game_state, "01:34:00", "NON-STRIKE DMG: 0");
    feed(&mut game_state, "01:34:00", "ECLIPTICA - now in lobby");
    let page = |run: usize| Frame {
        pages: 3,
        view_page: run,
        view_run: Some(run),
        view_group: game_state.runs[run].groups().len().checked_sub(1),
        group_pages: game_state.runs[run].groups().len(),
        flags: frame().flags.with(Flag::RunSelected, true),
        ..frame()
    };
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let viewport = viewport_rect(&renderer);
    renderer.draw_main(&game_state, &page(0));
    assert!(!has_selector(&renderer, "#hit-info-run-row.ink-danger"));
    assert!(has_selector(&renderer, "#hit-info-dealt-0 .ink-amber"));
    assert!(
        selector_rect(&renderer, ".boss-result-row")
            .unwrap()
            .inside(viewport)
    );

    renderer.draw_main(&game_state, &page(1));
    assert!(
        selector_rect(&renderer, "#hit-info-run-row")
            .unwrap()
            .inside(viewport)
    );
    assert!(
        selector_rect(&renderer, ".boss-card")
            .unwrap()
            .inside(viewport)
    );
}

#[test]
fn damage_graph_draws_fight_columns() {
    let (game_state, now) = fight_log(30, false);
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let viewport = viewport_rect(&renderer);
    renderer.draw_main(&game_state, &Frame { now, ..frame() });
    let dealt_card = selector_rect(&renderer, ".dealt-card").expect("dealt card");
    let graph = id_rect(&renderer, "hit-info-dealt-graph").expect("dealt graph");
    assert!(graph.inside(dealt_card));
    assert!(graph.inside(viewport));
    let bars = renderer
        .doc()
        .query_selector_all("#hit-info-dealt-graph .graph-bar.tone-amber")
        .unwrap();
    assert!(!bars.is_empty(), "expected dealt graph bars");
    for bar_id in bars {
        let bar_rect = RectF::from_bounding(
            renderer
                .doc()
                .get_client_bounding_rect(bar_id)
                .expect("bar rect"),
        );
        assert!(bar_rect.height() > 0.0);
        assert!(bar_rect.inside(graph), "{bar_rect:?} vs {graph:?}");
    }
    assert!(
        renderer
            .doc()
            .query_selector(".boss-card.tone-boss")
            .unwrap()
            .is_some()
    );
}

#[test]
fn damage_graph_fits_any_fight_length() {
    let (game_state, now) = fight_log(9000, false);
    let run = game_state.live_run().unwrap();
    let group = run
        .group(0)
        .unwrap()
        .graph(now, super::super::graph::GRAPH_COLUMNS);
    assert!(group.columns.len() <= super::super::graph::GRAPH_COLUMNS);
    let mut renderer = Renderer::new(192, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    renderer.draw_main(&game_state, &Frame { now, ..frame() });
    let dealt_card = selector_rect(&renderer, ".dealt-card").expect("dealt card");
    let graph = id_rect(&renderer, "hit-info-dealt-graph").expect("dealt graph");
    assert!(graph.inside(dealt_card));
    let bars = renderer
        .doc()
        .query_selector_all("#hit-info-dealt-graph .graph-bar")
        .unwrap();
    assert!(!bars.is_empty());
    for bar_id in bars {
        let bar_rect = RectF::from_bounding(
            renderer
                .doc()
                .get_client_bounding_rect(bar_id)
                .expect("bar rect"),
        );
        assert!(bar_rect.inside(graph), "{bar_rect:?} vs {graph:?}");
    }
}

#[test]
fn boss_card_marks_you_as_target() {
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let (game_state, now) = fight_log(10, true);
    assert!(game_state.is_targeting_me());
    renderer.draw_main(&game_state, &Frame { now, ..frame() });
    let aggro_card = selector_rect(&renderer, ".boss-card.tone-aggro").expect("aggro card");
    let label = selector_rect(&renderer, ".boss-sub-row .ink-danger").expect("targeting you label");
    assert!(label.inside(aggro_card));

    let (other, now) = fight_log(10, false);
    assert!(!other.is_targeting_me());
    renderer.draw_main(&other, &Frame { now, ..frame() });
    assert!(!has_selector(&renderer, ".boss-card.tone-aggro"));
    assert!(has_selector(&renderer, ".boss-card.tone-boss"));

    let away = Frame {
        now,
        environment: Environment::NotInWorld,
        ..frame()
    };
    renderer.draw_main(&game_state, &away);
    assert!(!has_selector(&renderer, ".boss-card.tone-aggro"));
    assert!(!has_selector(&renderer, ".boss-card.tone-boss"));
}

#[test]
fn update_prompt_covers_panel_below_status() {
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let viewport = viewport_rect(&renderer);
    let (game_state, now) = fight_log(10, false);
    let tag = "v2026.10.29.0".to_string();
    renderer.draw_main(
        &game_state,
        &Frame {
            now,
            ..prompt_frame(Badge::Ready(tag.clone()))
        },
    );
    let titlebar = selector_rect(&renderer, ".titlebar").expect("titlebar");
    let overlay = selector_rect(&renderer, ".prompt-overlay").expect("prompt overlay");
    assert!(overlay.inside(viewport));
    assert!(overlay.top >= titlebar.bottom - 0.5);

    let now_rect = id_rect(&renderer, "hit-update-now").expect("update now");
    let later_rect = id_rect(&renderer, "hit-update-later").expect("update later");
    let skip_rect = id_rect(&renderer, "hit-update-skip").expect("update skip");
    for rect in [now_rect, later_rect, skip_rect] {
        assert!(rect.inside(overlay), "{rect:?} vs {overlay:?}");
    }
    assert!(now_rect.right <= later_rect.left + 0.5);
    assert!(!now_rect.overlaps(later_rect));
    assert!(skip_rect.top >= now_rect.bottom - 0.5);

    let hovered = Frame {
        now,
        hover: Some(Hit::UpdateNow),
        ..prompt_frame(Badge::Ready(tag.clone()))
    };
    renderer.draw_main(&game_state, &hovered);
    assert!(
        renderer
            .doc()
            .query_selector("#hit-update-now.ctrl-hover")
            .unwrap()
            .is_some()
    );

    renderer.draw_main(
        &game_state,
        &Frame {
            now,
            ..prompt_frame(Badge::Installing(tag.clone()))
        },
    );
    assert!(renderer.doc().get_element_by_id("hit-update-now").is_none());
    assert!(id_rect(&renderer, "hit-update-later").is_some());

    renderer.draw_main(
        &game_state,
        &Frame {
            now,
            ..prompt_frame(Badge::Failed(tag))
        },
    );
    assert!(id_rect(&renderer, "hit-update-now").is_some());
    assert!(
        renderer
            .doc()
            .query_selector(".prompt-card .ink-danger")
            .unwrap()
            .is_some()
    );

    renderer.draw_main(&game_state, &Frame { now, ..frame() });
    assert!(
        renderer
            .doc()
            .query_selector(".prompt-overlay")
            .unwrap()
            .is_none()
    );
}

#[test]
fn update_prompt_clips_long_versions() {
    let tag = format!("v{}", "9".repeat(400));
    let (game_state, now) = fight_log(10, false);
    for dpi in [96u32, 192] {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        let viewport = viewport_rect(&renderer);
        let test_frame = Frame {
            now,
            ..prompt_frame(Badge::Ready(tag.clone()))
        };
        renderer.draw_main(&game_state, &test_frame);
        let card = selector_rect(&renderer, ".prompt-card").expect("prompt card");
        assert!(card.inside(viewport), "{dpi}: {card:?}");
        for child_id in renderer
            .doc()
            .query_selector_all(".prompt-card > div")
            .unwrap()
        {
            let rect = RectF::from_bounding(
                renderer
                    .doc()
                    .get_client_bounding_rect(child_id)
                    .expect("prompt child"),
            );
            assert!(
                rect.left >= viewport.left - 0.5 && rect.right <= viewport.right + 0.5,
                "{dpi}: child {rect:?} overflows {viewport:?}"
            );
        }
    }
}

#[test]
fn update_prompt_hit_regions() {
    let (game_state, now) = fight_log(10, false);
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    renderer.draw_main(
        &game_state,
        &Frame {
            now,
            ..prompt_frame(Badge::Ready("v2026.10.29.0".to_string()))
        },
    );
    let overlay = selector_rect(&renderer, ".prompt-overlay").expect("prompt overlay");
    for hit in [Hit::UpdateNow, Hit::UpdateLater, Hit::UpdateSkip] {
        let rect = id_rect(&renderer, &format!("hit-{}", hit.attr_name())).expect("prompt hit");
        assert!(rect.inside(overlay), "{hit:?}: {rect:?}");
        let (center_x, center_y) = renderer
            .hit_center_px(hit.attr_name())
            .expect("prompt center");
        assert_eq!(
            renderer.hit_test_where(center_x, center_y, |found| found == hit),
            Some(hit),
            "{hit:?}"
        );
    }
}

#[test]
fn log_tabs_fit_their_labels() {
    let game_state = GameState::default();
    let view = log_view(Filter::All);
    for dpi in [96u32, 120, 144, 192] {
        let mut renderer = Renderer::new(dpi, LOG_WIDTH, LOG_HEIGHT);
        renderer.draw_log(timeline::live(&game_state), &view);
        let viewport = viewport_rect(&renderer);
        let bar = selector_rect(&renderer, ".log-titlebar").expect("log titlebar");
        assert!(bar.inside(viewport), "{dpi}");
        let ids = [
            "hit-log-title",
            "hit-log-count",
            "hit-log-tab-all",
            "hit-log-tab-damage",
            "hit-log-tab-targets",
            "hit-log-close",
        ];
        let rects: Vec<RectF> = ids
            .iter()
            .map(|element_id| id_rect(&renderer, element_id).expect("log bar item"))
            .collect();
        for (element_id, rect) in ids.iter().zip(&rects) {
            assert!(
                rect.width() > 0.0 && rect.height() > 0.0,
                "{dpi} {element_id}"
            );
            assert!(rect.inside(bar), "{dpi} {element_id}: {rect:?} vs {bar:?}");
        }
        for pair in rects.windows(2) {
            assert!(!pair[0].overlaps(pair[1]), "{dpi}: {pair:?}");
            assert!(pair[0].right <= pair[1].left + 0.5, "{dpi}: {pair:?}");
        }
    }
}

#[test]
fn tooltips_that_fit_keep_one_line() {
    let (game_state, now) = fight_log(15, false);
    for dpi in [96u32, 192] {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        let viewport = viewport_rect(&renderer);
        for hit in [
            Hit::Close,
            Hit::Party,
            Hit::Info(Info::TopAttacks),
            Hit::Info(Info::RunRow),
        ] {
            renderer.draw_main(
                &game_state,
                &Frame {
                    now,
                    tip: Some(hit),
                    ..frame()
                },
            );
            let tip_box = id_rect(&renderer, "hud-tip-box").expect("tip box");
            assert!(
                tip_box.width() > 0.0 && tip_box.height() > 0.0,
                "{dpi} {hit:?}"
            );
            assert!(
                tip_box.width() <= crate::numeric::to_f32(LOGICAL_WIDTH - 16) + 0.5,
                "{dpi} {hit:?}: {tip_box:?}"
            );
            assert!(
                tip_box.inside(viewport),
                "{dpi} {hit:?}: {tip_box:?} vs {viewport:?}"
            );
        }
    }
}

#[test]
fn compact_numbers() {
    use super::super::format::compact;
    for (value, text) in [
        (0, "0"),
        (999, "999"),
        (1000, "1.00K"),
        (1049, "1.05K"),
        (12_345, "12.3K"),
        (999_499, "999K"),
        (999_500, "1.00M"),
        (12_345_678, "12.3M"),
        (123_456_789_012, "123B"),
        (MAX_DAMAGE, "1.10T"),
        (1_000_000_000_000_000, "1.00Qa"),
        (u64::MAX, "18.4Qi"),
    ] {
        assert_eq!(compact(value), text, "{value}");
    }
    let mut value = 1u64;
    while let Some(next) = value.checked_mul(3) {
        for sample in [value, value - 1, value + value / 2] {
            let text = compact(sample);
            assert!(text.len() <= 6, "{sample} {text}");
            let unit = text.trim_start_matches(|character: char| {
                character.is_ascii_digit() || character == '.'
            });
            let power = match unit {
                "" => 0,
                suffix => {
                    crate::numeric::to_i32(
                        super::super::format::UNITS
                            .iter()
                            .position(|candidate| *candidate == suffix)
                            .unwrap(),
                    ) + 1
                }
            };
            let number: f64 = text[..text.len() - unit.len()].parse().unwrap();
            let back = number * 1000f64.powi(power);
            assert!(
                ((back - crate::numeric::to_f64(sample)) / crate::numeric::to_f64(sample.max(1)))
                    .abs()
                    < 0.006,
                "{sample} {text}"
            );
        }
        value = next;
    }
}

#[test]
fn png_writer_matches_known_crc() {
    assert_eq!(crc32(b"IEND"), 0xae42_6082);
    let image = png(1, 1, &[255, 0, 0]);
    assert_eq!(&image[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&image[image.len() - 12..], b"\0\0\0\0IEND\xaeB`\x82");
}

#[test]
#[ignore = "writes images for review"]
fn write_tooltip_wrap_images() {
    let cases = [
        (96u32, Hit::Party),
        (192, Hit::Party),
        (96, Hit::Info(Info::TopAttacks)),
        (96, Hit::Info(Info::RunRow)),
    ];
    let game_state = GameState::default();
    let gap = 16u32;
    let total_height: u32 = cases
        .iter()
        .map(|&(dpi, _)| crate::numeric::to_u32(LOGICAL_HEIGHT) * (dpi / 96) + gap)
        .sum();
    let mut sheet = Sheet::new(
        gap * 2 + crate::numeric::to_u32(LOGICAL_WIDTH) * 2,
        gap + total_height,
    );
    let mut sheet_y = gap;
    for (dpi, hit) in cases {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        renderer.draw_main(
            &game_state,
            &Frame {
                flags: main_frame()
                    .flags
                    .with(Flag::SettingsOpen, hit == Hit::Party),
                hover: Some(hit),
                tip: Some(hit),
                ..main_frame()
            },
        );
        sheet.put(
            &renderer,
            gap,
            sheet_y,
            (0, 0, LOGICAL_WIDTH, LOGICAL_HEIGHT),
        );
        sheet_y += crate::numeric::to_u32(LOGICAL_HEIGHT) * (dpi / 96) + gap;
    }
    sheet.save("tooltip_wrap.png");
}

#[test]
fn counts_use_the_singular_for_one() {
    use super::super::format::format_count;
    assert_eq!(format_count(0, "boss", "bosses"), "0 bosses");
    assert_eq!(format_count(1, "boss", "bosses"), "1 boss");
    assert_eq!(format_count(2, "token", "tokens"), "2 tokens");
}

#[test]
fn kind_tag_leaves_room_for_the_title() {
    for dpi in [96u32, 120, 144, 192] {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        for name in ["Jacked O' Lantern", "Bringer's Desert", "Melgor Johnson"] {
            let (game_state, now) = boss_fight(name);
            renderer.draw_main(&game_state, &Frame { now, ..frame() });
            let head = selector_rect(&renderer, ".boss-head").expect("boss head");
            let pill = selector_rect(&renderer, ".boss-pill").expect("boss pill");
            let title = selector_rect(&renderer, ".boss-name").expect("boss name");
            assert!(pill.inside(head) && title.inside(head), "{dpi} {name}");
            assert!(!pill.overlaps(title), "{dpi} {name}");
            if let Some(pager) = selector_rect(&renderer, ".fight-pager") {
                assert!(!title.overlaps(pager), "{dpi} {name}");
            }
        }
    }
}

#[test]
fn page_strip_stays_inside_the_card() {
    use super::super::main_panel::{STRIP_MIN, STRIP_WIDTH, strip_layout};
    for count in 1..120 {
        for current in 0..count {
            let (shown, slot_width) = strip_layout(count, current);
            let slots = crate::numeric::to_i32(shown.len());
            assert!(
                shown.contains(&current) && shown.end <= count,
                "{count} {current}"
            );
            assert!(
                slot_width >= STRIP_MIN && slots * slot_width + (slots - 1) * 4 <= STRIP_WIDTH,
                "{count} {current}"
            );
        }
    }
    let game_state = caught_up();
    let [page_frame, _] = missed_frames(&game_state);
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    renderer.draw_main(&game_state, &page_frame);
    let card = selector_rect(&renderer, ".boss-card").expect("boss card");
    let strip = id_rect(&renderer, "hit-info-pages").expect("page strip");
    assert!(strip.inside(card));
    for pill_id in renderer.doc().query_selector_all(".strip-pill").unwrap() {
        let rect = RectF::from_bounding(
            renderer
                .doc()
                .get_client_bounding_rect(pill_id)
                .expect("strip pill"),
        );
        assert!(rect.inside(strip), "{rect:?} vs {strip:?}");
    }
}
