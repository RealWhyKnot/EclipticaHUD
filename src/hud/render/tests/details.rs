use super::*;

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
    let ink = |renderer: &Renderer, color: u32, top: i32, bottom: i32| {
        (top..bottom)
            .flat_map(|pixel_y| (0..LOGICAL_WIDTH).map(move |pixel_x| (pixel_x, pixel_y)))
            .filter(|&(pixel_x, pixel_y)| pixel_at(renderer, pixel_x, pixel_y) == color)
            .count()
    };
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    renderer.draw_main(&game_state, &page(0));
    assert_eq!(ink(&renderer, DANGER, 54, 78), 0);
    assert!(ink(&renderer, AMBER, 200, 240) > 0);
    renderer.draw_main(&game_state, &page(1));
    assert!(ink(&renderer, DANGER, 54, 78) > 0);
    assert!(ink(&renderer, DANGER, 128, 150) > 0);
}

#[test]
fn damage_graph_draws_fight_columns() {
    let (game_state, now) = fight_log(30, false);
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    renderer.draw_main(&game_state, &Frame { now, ..frame() });
    let (graph_x, graph_y, graph_width, graph_height) = GRAPH_BOUNDS;
    assert_eq!(graph_x + graph_width, LOGICAL_WIDTH - MARGIN - 12);
    assert!(graph_y - 2 > 228 && graph_y + graph_height + 2 < 288);
    let graph_y = graph_y + BODY_OFFSET_Y;
    let well = mix(CARD, BACKGROUND, 0.55);
    let column_x = graph_x + 28 * graph_width / 30;
    assert_eq!(pixel_at(&renderer, column_x + 2, graph_y), AMBER);
    assert_eq!(
        pixel_at(&renderer, column_x + 2, graph_y + graph_height - 1),
        mix(CARD, AMBER, 0.45)
    );
    assert_eq!(
        pixel_at(
            &renderer,
            graph_x + graph_width - 2,
            graph_y + graph_height - 1
        ),
        well
    );
    assert_eq!(
        pixel_at(&renderer, graph_x + 2, graph_y + graph_height - 1),
        well
    );
    assert_eq!(pixel_at(&renderer, graph_x - 3, graph_y + 10), CARD);
    assert_eq!(
        pixel_at(&renderer, graph_x + graph_width + 2, graph_y + 10),
        CARD
    );
    assert_eq!(pixel_at(&renderer, 20, 106), mix(CARD, DANGER, 0.08));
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
    let (graph_x, graph_y, graph_width, graph_height) = GRAPH_BOUNDS;
    let graph_y = graph_y + BODY_OFFSET_Y;
    for pixel_y in [graph_y - 4, graph_y + graph_height + 3] {
        for pixel_x in (graph_x..graph_x + graph_width).step_by(7) {
            assert_eq!(
                pixel_at(&renderer, pixel_x * 2, pixel_y * 2),
                CARD,
                "{pixel_x},{pixel_y}"
            );
        }
    }
    assert_eq!(pixel_at(&renderer, 20 * 2, 306 * 2), CARD);
}

#[test]
fn boss_card_marks_you_as_target() {
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let (game_state, now) = fight_log(10, true);
    assert!(game_state.is_targeting_me());
    renderer.draw_main(&game_state, &Frame { now, ..frame() });
    assert_eq!(pixel_at(&renderer, 20, 100), mix(CARD, DANGER, 0.16));
    assert!(
        text_width_of(&renderer, FONT_LABEL, "TARGETING YOU")
            + 20
            + text_width_of(&renderer, FONT_TINY, "phase 3")
            + 8
            <= LOGICAL_WIDTH - 2 * MARGIN - 24
    );
    let (other, now) = fight_log(10, false);
    assert!(!other.is_targeting_me());
    renderer.draw_main(&other, &Frame { now, ..frame() });
    assert_eq!(pixel_at(&renderer, 20, 100), mix(CARD, DANGER, 0.08));
    let away = Frame {
        now,
        environment: Environment::NotInWorld,
        ..frame()
    };
    renderer.draw_main(&game_state, &away);
    assert_eq!(pixel_at(&renderer, 20, 100), CARD);
}

#[test]
fn update_prompt_covers_panel_below_status() {
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let (game_state, now) = fight_log(10, false);
    let tag = "v2026.10.29.0".to_string();
    renderer.draw_main(
        &game_state,
        &Frame {
            now,
            ..prompt_frame(Badge::Ready(tag.clone()))
        },
    );
    let (top, height) = PROMPT_AREA;
    assert!(top > 57 && top < 67);
    assert!(top + height < LOGICAL_HEIGHT - 26);
    assert_eq!(pixel_at(&renderer, 20, 100), BACKGROUND);
    assert_eq!(pixel_at(&renderer, 20, 500), BACKGROUND);
    assert_eq!(pixel_at(&renderer, 100, 55), GOOD);
    let (now_x, now_y, now_width, now_height) = UPDATE_NOW_HIT;
    let (later_x, later_y, later_width, later_height) = UPDATE_LATER_HIT;
    assert_eq!(
        pixel_at(&renderer, now_x + 6, now_y + now_height / 2),
        mix(BACKGROUND, GOOD, 0.25)
    );
    assert_eq!(
        pixel_at(&renderer, later_x + 6, later_y + later_height / 2),
        BACKGROUND
    );
    assert_eq!(
        pixel_at(&renderer, later_x, later_y + later_height / 2),
        EDGE
    );
    assert_eq!(
        now_x - MARGIN,
        LOGICAL_WIDTH - MARGIN - (later_x + later_width)
    );
    assert!(now_x + now_width < later_x && now_y == later_y && now_height == later_height);
    assert_eq!(pixel_at(&renderer, 180, PROMPT_TOP - 4), BACKGROUND);
    assert!(text_width_of(&renderer, FONT_BIG, "Update available") <= CONTENT_WIDTH - 24);
    let (skip_x, skip_y, skip_width, _) = UPDATE_SKIP_HIT;
    assert!(text_width_of(&renderer, FONT_TINY, "Skip this version") <= skip_width);
    assert_eq!(skip_x + skip_width / 2, LOGICAL_WIDTH / 2);
    assert!(skip_y >= now_y + now_height + 4);
    let hovered = Frame {
        now,
        hover: Some(Hit::UpdateNow),
        ..prompt_frame(Badge::Ready(tag.clone()))
    };
    renderer.draw_main(&game_state, &hovered);
    assert_eq!(
        pixel_at(&renderer, now_x + 6, now_y + now_height / 2),
        mix(BACKGROUND, GOOD, 0.4)
    );
    renderer.draw_main(
        &game_state,
        &Frame {
            now,
            ..prompt_frame(Badge::Installing(tag.clone()))
        },
    );
    assert_eq!(
        pixel_at(&renderer, now_x + 6, now_y + now_height / 2),
        BACKGROUND
    );
    renderer.draw_main(
        &game_state,
        &Frame {
            now,
            ..prompt_frame(Badge::Failed(tag))
        },
    );
    assert_eq!(
        pixel_at(&renderer, now_x + 6, now_y + now_height / 2),
        mix(BACKGROUND, GOOD, 0.25)
    );
    renderer.draw_main(&game_state, &Frame { now, ..frame() });
    assert_eq!(pixel_at(&renderer, 20, 100), mix(CARD, DANGER, 0.08));
}

#[test]
fn update_prompt_clips_long_versions() {
    let tag = format!("v{}", "9".repeat(400));
    let (game_state, now) = fight_log(10, false);
    for dpi in [96, 192] {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        let factor = dpi.cast_signed() / 96;
        let frame = Frame {
            now,
            ..prompt_frame(Badge::Ready(tag.clone()))
        };
        renderer.draw_main(&game_state, &frame);
        for pixel_y in PROMPT_TOP..UPDATE_NOW_HIT.1 {
            for pixel_x in [
                0,
                MARGIN + 11,
                LOGICAL_WIDTH - MARGIN - 12,
                LOGICAL_WIDTH - 1,
            ] {
                assert_eq!(
                    pixel_at(&renderer, pixel_x * factor, pixel_y * factor),
                    BACKGROUND,
                    "{pixel_x},{pixel_y} at {dpi}"
                );
            }
        }
    }
}

#[test]
fn update_prompt_hit_regions() {
    let renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    for (bounds, hit) in [
        (UPDATE_NOW_HIT, Hit::UpdateNow),
        (UPDATE_LATER_HIT, Hit::UpdateLater),
        (UPDATE_SKIP_HIT, Hit::UpdateSkip),
    ] {
        let (left, top, width, height) = bounds;
        let is_this_hit = |found| found == hit;
        assert_eq!(renderer.hit_test_where(left, top, is_this_hit), Some(hit));
        assert_eq!(
            renderer.hit_test_where(left + width - 1, top + height - 1, is_this_hit),
            Some(hit)
        );
        assert_eq!(
            renderer.hit_test_where(left + width, top + height, is_this_hit),
            None
        );
        assert!(top >= PROMPT_AREA.0 && top + height <= PROMPT_AREA.0 + PROMPT_AREA.1);
    }
}

#[test]
fn log_tabs_fit_their_labels() {
    for dpi in [96, 120, 144, 192] {
        let renderer = Renderer::new(dpi, LOG_WIDTH, LOG_HEIGHT);
        for (_, label, _, width) in LOG_TABS {
            let label_width = text_width_of(&renderer, FONT_LABEL, label);
            assert!(
                label_width + renderer.device_pixels(14) <= renderer.device_pixels(width),
                "{label} {label_width} vs {} at {dpi}",
                renderer.device_pixels(width)
            );
        }
        for status in ["999 events", "nothing logged yet"] {
            assert!(
                text_width_of(&renderer, FONT_TINY, status) <= renderer.device_pixels(LOG_COUNT.2),
                "{status} at {dpi}"
            );
        }
    }
    let renderer = Renderer::new(96, LOG_WIDTH, LOG_HEIGHT);
    for (_, label, _, width) in LOG_TABS {
        assert_eq!(
            width - text_width_of(&renderer, FONT_LABEL, label),
            14,
            "{label}"
        );
    }
    assert!(LOG_TABS[0].2 >= LOG_COUNT.0 + LOG_COUNT.2 + 2);
    let (_, _, last_x, last_width) = LOG_TABS[LOG_TABS.len() - 1];
    assert_eq!(last_x + last_width, LOG_CLOSE_HIT.0 - 8);
    for pair in LOG_TABS.windows(2) {
        assert_eq!(pair[0].2 + pair[0].3 + 4, pair[1].2);
    }
    let last = LOG_TABS[LOG_TABS.len() - 1];
    assert!(last.2 + last.3 + 4 <= LOG_CLOSE_HIT.0);
    assert!(LOG_TABS.iter().all(|tab| tab.2 % 2 == 0 && tab.3 % 2 == 0));
}

#[test]
fn tooltips_that_fit_keep_one_line() {
    for dpi in [96, 192] {
        let renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        for tip in [
            "Close the HUD (Esc)",
            "Make the HUD smaller",
            "Download the new version and restart the HUD",
        ] {
            let (width, lines) = tip_fits(&renderer, tip, LOGICAL_WIDTH);
            assert_eq!(lines, 1, "{tip} at {dpi}");
            assert_eq!(
                width,
                (crate::numeric::to_i32(tip.chars().count()) * 6 + 20).min(LOGICAL_WIDTH - 16)
            );
        }
        for tip in [
            "Incoming damage right now against the worst 10 seconds this fight",
            "Run number, start time, stage and deaths; LOST means a boss survived",
        ] {
            tip_fits(&renderer, tip, LOGICAL_WIDTH);
            tip_fits(&renderer, tip, LOG_WIDTH);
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

fn label_image(dpi: i32, height: i32, name: &str) -> Renderer {
    let label = Renderer::new(dpi.cast_unsigned(), LOGICAL_WIDTH, height);
    label.fill_rounded(0, 0, LOGICAL_WIDTH, height, 0, BACKGROUND);
    label.text_in_bounds(
        (4, 0, LOGICAL_WIDTH - 8, height),
        FONT_LABEL,
        TEXT,
        DT_VCENTER,
        name,
    );
    // SAFETY: GdiFlush takes no arguments and only waits for pending drawing.
    unsafe { GdiFlush() };
    label
}

#[test]
#[ignore = "writes images for review"]
fn write_tooltip_wrap_images() {
    let context = TooltipContext {
        flags: Flags::default()
            .with(Flag::Live, false)
            .with(Flag::Topmost, false)
            .with(Flag::Sound, false)
            .with(Flag::LogOpen, false)
            .with(Flag::Discord, false)
            .with(Flag::Usage, false)
            .with(Flag::UsageFailing, false)
            .with(Flag::Board, false)
            .with(Flag::PartyOpen, false)
            .with(Flag::Stages, false),

        board_status: 0,
        board_delete: 0,
        music_track: None,
        music_cache_bytes: 0,
    };
    let cases = [
        (96, Hit::Party),
        (192, Hit::Party),
        (96, Hit::Info(Info::TopAttacks)),
        (96, Hit::Info(Info::RunRow)),
    ];
    let game_state = GameState::default();
    let (gap, label_height) = (16u32, 20);
    let bands: Vec<(i32, i32)> = cases
        .iter()
        .map(|&(_, hit)| {
            let near = hit.bounds();
            let top = (near.1 - 8).max(0);
            (
                top,
                (near.1 + near.3 + 6 + 40 + 8).min(LOGICAL_HEIGHT) - top,
            )
        })
        .collect();
    let height: u32 = cases
        .iter()
        .zip(&bands)
        .map(|(&(dpi, _), &(_, height))| ((label_height + height) * dpi / 96).cast_unsigned() + gap)
        .sum();
    let mut sheet = Sheet::new(
        gap * 3 + crate::numeric::to_u32(LOGICAL_WIDTH) * 4,
        gap + height,
    );
    let mut sheet_y = gap;
    for (&(dpi, hit), &(top, height)) in cases.iter().zip(&bands) {
        let factor = dpi / 96;
        let near = hit.bounds();
        let text = hit.tip(context);
        for (column, name) in ["A  before: one line", "B  after: wraps to fit"]
            .iter()
            .enumerate()
        {
            let left = gap
                + crate::numeric::to_u32(column) * (LOGICAL_WIDTH * factor).cast_unsigned()
                + crate::numeric::to_u32(column) * gap;
            let label = label_image(dpi, label_height, name);
            sheet.put(&label, left, sheet_y, (0, 0, LOGICAL_WIDTH, label_height));
            let mut renderer = Renderer::new(dpi.cast_unsigned(), LOGICAL_WIDTH, LOGICAL_HEIGHT);
            renderer.draw_main(
                &game_state,
                &Frame {
                    flags: main_frame()
                        .flags
                        .with(Flag::SettingsOpen, hit == Hit::Party),
                    hover: Some(hit),
                    tip: None,
                    ..main_frame()
                },
            );
            if column == 0 {
                let width =
                    (crate::numeric::to_i32(text.chars().count()) * 6 + 20).min(LOGICAL_WIDTH - 16);
                let tip_x = near.0.clamp(8, LOGICAL_WIDTH - 8 - width);
                let tip_y = near.1 + near.3 + 6;
                renderer.fill_rounded(tip_x, tip_y, width, 24, 6, ACCENT);
                renderer.fill_rounded(tip_x + 1, tip_y + 1, width - 2, 22, 5, CARD_HIGHLIGHT);
                renderer.text_in_bounds(
                    (tip_x, tip_y, width, 24),
                    FONT_TINY,
                    TEXT,
                    DT_CENTER | DT_VCENTER,
                    &text,
                );
            } else {
                renderer.tooltip(near, &text, LOGICAL_WIDTH, LOGICAL_HEIGHT);
            }
            // SAFETY: GdiFlush takes no arguments and only waits for pending drawing.
            unsafe { GdiFlush() };
            sheet.put(
                &renderer,
                left,
                sheet_y + (label_height * factor).cast_unsigned(),
                (0, top, LOGICAL_WIDTH, height),
            );
        }
        sheet_y += ((label_height + height) * factor).cast_unsigned() + gap;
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
    for dpi in [96, 120, 144, 192] {
        let renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        for tag in ["STAGE 12", "BOSS 12"] {
            let text_x =
                (MARGIN + 10 + renderer.unscale(renderer.text_width(FONT_LABEL, tag)) + 12 + 8)
                    .max(MARGIN + 60);
            let room = renderer.device_pixels(MARGIN + 226 - text_x);
            for name in ["Jacked O' Lantern", "Bringer's Desert", "Melgor Johnson"] {
                assert!(
                    renderer.text_width(FONT_BOSS, name) <= room,
                    "{dpi} {tag} {name}"
                );
            }
        }
    }
}

#[test]
fn page_strip_stays_inside_the_card() {
    use super::super::main_panel::{STRIP_MIN, STRIP_WIDTH, strip_layout};
    for dpi in [96, 120, 144, 192] {
        let renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        assert!(
            renderer.unscale(renderer.text_width(FONT_TINY, "B99")) + 4 <= STRIP_MIN,
            "{dpi}"
        );
    }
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
}
