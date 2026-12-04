use super::*;

#[test]
fn stage_table_never_leaves_its_card() {
    use super::super::main_panel::SPLIT_COLUMNS;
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
    let (card_x, card_y, card_width, card_height) = SPLITS_CARD;
    let (top, bottom) = (card_y + BODY_OFFSET_Y, card_y + BODY_OFFSET_Y + card_height);
    let used =
        26 + 18 + crate::numeric::to_i32(SPLIT_ROWS) * SPLIT_ROW_HEIGHT + 20 + 6 + SPLIT_ROW_HEIGHT;
    assert!(card_y + used <= card_y + card_height - 6);
    assert_eq!(STAGES_BUTTON.0 + STAGES_BUTTON.2, card_x + card_width - 12);
    assert_eq!(
        SPLIT_COLUMNS[4].0 + SPLIT_COLUMNS[4].1,
        card_x + card_width - 12
    );
    for dpi in [96, 120, 144, 192] {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        assert_stage_labels_fit(&renderer, dpi);
        for split_top in [0, 7, 999] {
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
            for pixel_y in renderer.device_pixels(top)..renderer.device_pixels(bottom) {
                for pixel_x in (0..renderer.device_pixels(card_x))
                    .chain(renderer.device_pixels(card_x + card_width)..renderer.width)
                {
                    assert_eq!(
                        pixel_at(&renderer, pixel_x, pixel_y),
                        BACKGROUND,
                        "margin {pixel_x},{pixel_y} at {dpi} top {split_top}"
                    );
                }
            }
            for pixel_y in
                renderer.device_pixels(bottom)..renderer.device_pixels(LOGICAL_HEIGHT - 30)
            {
                for pixel_x in 0..renderer.width {
                    assert_eq!(
                        pixel_at(&renderer, pixel_x, pixel_y),
                        BACKGROUND,
                        "below {pixel_x},{pixel_y} at {dpi} top {split_top}"
                    );
                }
            }
            let lit = mix(CARD, ACCENT, 0.18);
            let row_y = |index: i32| {
                renderer.device_pixels(
                    card_y + BODY_OFFSET_Y + 44 + index * SPLIT_ROW_HEIGHT + SPLIT_ROW_HEIGHT / 2,
                )
            };
            let lit_at = (0..crate::numeric::to_i32(SPLIT_ROWS)).find(|&index| {
                pixel_at(&renderer, renderer.device_pixels(MARGIN + 8), row_y(index)) == lit
            });
            let shown = split_top.min(30 - SPLIT_ROWS);
            let want = (shown..shown + SPLIT_ROWS)
                .contains(&20)
                .then(|| crate::numeric::to_i32(20 - shown));
            assert_eq!(lit_at, want, "lit row at {dpi} top {split_top}");
        }
    }
}

fn assert_stage_labels_fit(renderer: &Renderer, dpi: u32) {
    use super::super::format::compact;
    use super::super::main_panel::{COLUMN_WIDTH, SPLIT_COLUMNS, format_split};
    let does_fit = |font, text: &str, width: i32| {
        renderer.text_width(font, text) <= renderer.device_pixels(width)
    };
    for (_, width, _, head) in SPLIT_COLUMNS {
        assert!(does_fit(FONT_TINY, head, width), "{head} at {dpi}");
    }
    assert!(
        does_fit(FONT_BODY, &format_split(999 * 60 + 59), SPLIT_COLUMNS[1].1),
        "{dpi}"
    );
    assert!(
        does_fit(FONT_BODY, &compact(u64::MAX / 2), SPLIT_COLUMNS[2].1),
        "{dpi}"
    );
    assert!(
        does_fit(FONT_BODY, &compact(u64::MAX / 2), SPLIT_COLUMNS[3].1),
        "{dpi}"
    );
    assert!(
        does_fit(FONT_BODY, &compact(u64::from(u32::MAX)), SPLIT_COLUMNS[4].1),
        "{dpi}"
    );
    assert_eq!(SPLIT_COLUMNS[4].3, "MAX");
    let hint = "999 to 999 of 999 stages, scroll for the rest";
    assert!(does_fit(FONT_TINY, hint, CONTENT_WIDTH - 24), "{dpi}");
    for label in ["FIGHT DMG", "STAGE DMG", "BOSSES", "TIME"] {
        assert!(
            does_fit(
                FONT_LABEL,
                label,
                STAGES_BUTTON.0 - (MARGIN + 12 + 2 * COLUMN_WIDTH) - 4
            ),
            "{label} at {dpi}"
        );
    }
    assert!(
        does_fit(
            FONT_LABEL,
            "THIS RUN BY STAGE",
            STAGES_BUTTON.0 - MARGIN - 20
        ),
        "{dpi}"
    );
}

#[test]
fn long_boss_names_stay_in_the_title_slot() {
    for dpi in [96, 120, 144, 192] {
        let draw = |boss: &str| {
            let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
            let (game_state, now) = boss_fight(boss);
            renderer.draw_main(&game_state, &Frame { now, ..frame() });
            let image = pixels(&renderer);
            (renderer, image)
        };
        let (renderer, short) = draw("Kakarot");
        let (slot_left, slot_right) = (
            renderer.device_pixels(MARGIN),
            renderer.device_pixels(MARGIN + 226),
        );
        let (slot_top, slot_bottom) = (
            renderer.device_pixels(88),
            renderer.device_pixels(88) + renderer.device_pixels(40),
        );
        let width = renderer.width;
        for boss in LONG_BOSSES {
            let id = boss.repeat(8);
            assert!(
                crate::game::names::boss_name(&id).chars().count() > 100,
                "{dpi} {boss}"
            );
            let (_, long) = draw(&id);
            let at =
                |pixel_x: i32, pixel_y: i32| crate::numeric::to_usize(pixel_y * width + pixel_x);
            for pixel_y in 0..renderer.height {
                for pixel_x in 0..width {
                    let is_inside = (slot_left..slot_right).contains(&pixel_x)
                        && (slot_top..slot_bottom).contains(&pixel_y);
                    assert!(
                        is_inside || short[at(pixel_x, pixel_y)] == long[at(pixel_x, pixel_y)],
                        "{dpi} {boss} drew outside the title at {pixel_x},{pixel_y}"
                    );
                }
            }
            let tail = (slot_right - renderer.device_pixels(24)..slot_right).any(|pixel_x| {
                (slot_top..slot_bottom)
                    .any(|pixel_y| short[at(pixel_x, pixel_y)] != long[at(pixel_x, pixel_y)])
            });
            assert!(tail, "{dpi} {boss} left the end of the title slot empty");
        }
    }
}

#[test]
fn long_boss_names_stay_in_the_log_body() {
    let draw = |boss: &str| {
        let mut renderer = Renderer::new(96, LOG_WIDTH, LOG_HEIGHT);
        let (game_state, _) = boss_fight(boss);
        renderer.draw_log(timeline::live(&game_state), &log_view(Filter::All));
        let image = pixels(&renderer);
        (renderer, image)
    };
    let (renderer, short) = draw("Kakarot");
    let (body_x, body_y, body_width, body_height) = LOG_BODY;
    for boss in LONG_BOSSES {
        let (_, long) = draw(&boss.repeat(8));
        assert_ne!(short, long, "{boss}");
        for pixel_y in 0..renderer.height {
            for pixel_x in 0..renderer.width {
                let is_inside = (body_x..body_x + body_width).contains(&pixel_x)
                    && (body_y..body_y + body_height).contains(&pixel_y);
                let index = crate::numeric::to_usize(pixel_y * renderer.width + pixel_x);
                assert!(
                    is_inside || short[index] == long[index],
                    "{boss} at {pixel_x},{pixel_y}"
                );
            }
        }
    }
}

#[test]
fn missed_pages_show_no_damage_numbers() {
    use super::super::main_panel::{COLUMN_WIDTH, MISSED, MISSED_FROM};
    let game_state = caught_up();
    let run = &game_state.runs[0];
    assert!(run.page(0).unwrap().is_missed);
    assert!(!run.page(1).unwrap().is_missed);
    let splits = game_state.run_splits(0, u64::MAX);
    assert_eq!(splits.len(), 2);
    assert!(splits[0].is_missed);
    assert!(!splits[1].is_missed);
    for dpi in [96, 120, 144, 192] {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        assert!(
            text_width_of(&renderer, FONT_BODY, MISSED_FROM)
                <= renderer.device_pixels(CONTENT_WIDTH - 24),
            "{dpi}"
        );
        assert!(
            text_width_of(&renderer, FONT_TINY, MISSED) <= renderer.device_pixels(GRAPH_BOUNDS.2),
            "{dpi}"
        );
        for frame in missed_frames(&game_state) {
            renderer.draw_main(&game_state, &frame);
            for pixel_y in renderer.device_pixels(BODY_OFFSET_Y + 110)
                ..renderer.height - renderer.device_pixels(40)
            {
                for pixel_x in (0..renderer.device_pixels(MARGIN))
                    .chain(renderer.device_pixels(MARGIN + CONTENT_WIDTH)..renderer.width)
                {
                    assert_eq!(
                        pixel_at(&renderer, pixel_x, pixel_y),
                        BACKGROUND,
                        "margin {pixel_x},{pixel_y} at {dpi}"
                    );
                }
            }
        }
    }
    let [page, _] = missed_frames(&game_state);
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    renderer.draw_main(&game_state, &page);
    let amber = (BODY_OFFSET_Y + 190..BODY_OFFSET_Y + 236)
        .flat_map(|pixel_y| {
            (MARGIN..MARGIN + COLUMN_WIDTH * 2).map(move |pixel_x| (pixel_x, pixel_y))
        })
        .filter(|&(pixel_x, pixel_y)| pixel_at(&renderer, pixel_x, pixel_y) == AMBER)
        .count();
    assert_eq!(amber, 0);
}

#[test]
#[ignore = "writes images for review"]
fn write_missed_page_images() {
    let tag = std::env::var("EHUD_PICK").unwrap_or_else(|_| "after".into());
    let game_state = caught_up();
    let label_height: i32 = 28;
    let (width, height) = (
        crate::numeric::to_u32(LOGICAL_WIDTH),
        crate::numeric::to_u32(LOGICAL_HEIGHT),
    );
    let mut sheet = Sheet::new(width * 2 + 12, height + label_height.cast_unsigned());
    for (index, frame) in missed_frames(&game_state).iter().enumerate() {
        let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        renderer.draw_main(&game_state, frame);
        sheet.put(
            &renderer,
            crate::numeric::to_u32(index) * (width + 12),
            label_height.cast_unsigned(),
            (0, 0, LOGICAL_WIDTH, LOGICAL_HEIGHT),
        );
    }
    for (index, caption) in [
        format!("{tag}: missed boss page"),
        format!("{tag}: stage table"),
    ]
    .iter()
    .enumerate()
    {
        let renderer = Renderer::new(96, LOGICAL_WIDTH, label_height);
        renderer.fill(0, 0, LOGICAL_WIDTH, label_height, BACKGROUND);
        renderer.text(
            (8, 4, LOGICAL_WIDTH - 16),
            FONT_BOSS,
            TEXT,
            DT_LEFT,
            caption,
        );
        sheet.put(
            &renderer,
            crate::numeric::to_u32(index) * (width + 12),
            0,
            (0, 0, LOGICAL_WIDTH, label_height),
        );
    }
    sheet.save(&format!("missed_{tag}.png"));
    let directory = debug_sheets_directory();
    std::fs::write(
        directory.join(format!("missed_{tag}.rgb")),
        [
            &sheet.width.to_le_bytes()[..],
            &sheet.height.to_le_bytes(),
            &sheet.rgb,
        ]
        .concat(),
    )
    .unwrap();
}

#[test]
fn sync_tag_shows_in_the_run_line() {
    use super::super::main_panel::{SYNCED, SYNCING};
    for dpi in [96, 120, 144, 192] {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        let pager = renderer.device_pixels(LOGICAL_WIDTH - 88);
        for tag in [SYNCING, SYNCED] {
            let label = format!("RUN 99/99   stage 99   {tag}");
            assert!(
                text_width_of(&renderer, FONT_LABEL, &label) <= pager,
                "{dpi} {label}"
            );
        }
        for (_, game_state, sync) in sync_frames() {
            renderer.draw_main(
                &game_state,
                &Frame {
                    now: sync_now(),
                    sync,
                    ..frame()
                },
            );
            let count = |color: u32| {
                (renderer.device_pixels(54)..renderer.device_pixels(78))
                    .flat_map(|pixel_y| (0..renderer.width).map(move |pixel_x| (pixel_x, pixel_y)))
                    .filter(|&(pixel_x, pixel_y)| pixel_at(&renderer, pixel_x, pixel_y) == color)
                    .count()
            };
            let (accent, good) = (count(ACCENT), count(GOOD));
            match sync {
                RunSync::Waiting => assert!(accent > 0 && good == 0, "{dpi}"),
                RunSync::Done => assert!(good > 0 && accent == 0, "{dpi}"),
                RunSync::Idle => assert!(good == 0 && accent == 0, "{dpi}"),
            }
            for pixel_y in renderer.device_pixels(54)..renderer.device_pixels(78) {
                for pixel_x in (renderer.device_pixels(LOGICAL_WIDTH - 44)..renderer.width)
                    .chain(0..renderer.device_pixels(44))
                {
                    let color = pixel_at(&renderer, pixel_x, pixel_y);
                    assert!(
                        color != ACCENT && color != GOOD,
                        "{dpi} {pixel_x},{pixel_y}"
                    );
                }
            }
        }
    }
}

#[test]
#[ignore = "writes images for review"]
fn write_sync_images() {
    let label_height: i32 = 28;
    let (width, height) = (
        crate::numeric::to_u32(LOGICAL_WIDTH),
        crate::numeric::to_u32(LOGICAL_HEIGHT),
    );
    let mut sheet = Sheet::new(width * 3 + 24, height + label_height.cast_unsigned());
    for (index, (caption, game_state, sync)) in sync_frames().iter().enumerate() {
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
        sheet.put(
            &renderer,
            left,
            label_height.cast_unsigned(),
            (0, 0, LOGICAL_WIDTH, LOGICAL_HEIGHT),
        );
        let renderer = Renderer::new(96, LOGICAL_WIDTH, label_height);
        renderer.fill(0, 0, LOGICAL_WIDTH, label_height, BACKGROUND);
        renderer.text(
            (8, 4, LOGICAL_WIDTH - 16),
            FONT_BOSS,
            TEXT,
            DT_LEFT,
            caption,
        );
        sheet.put(&renderer, left, 0, (0, 0, LOGICAL_WIDTH, label_height));
    }
    sheet.save("sync.png");
}
