use super::*;

#[test]
fn control_colours_meet_contrast_minimums() {
    for surface in [BACKGROUND, CARD, CARD_HIGHLIGHT] {
        assert!(contrast(EDGE, surface) >= 3.0, "{surface:06x}");
        assert!(contrast(INK_OFF, surface) < 3.0, "{surface:06x}");
    }
    assert!(contrast(TEXT, CONTROL_HOVER) >= 4.5);
    assert!(contrast(BACKGROUND, ACCENT) >= 4.5);
    assert!(contrast(BACKGROUND, mix(ACCENT, TEXT, 0.2)) >= 4.5);
}

#[test]
fn every_control_state_draws_differently() {
    let button = (20, 20, 56, 24);
    let mut seen = Vec::new();
    for control in [
        Control::Off,
        Control::Rest,
        Control::Hover,
        Control::Pressed,
        Control::On,
        Control::OnHover,
    ] {
        let renderer = Renderer::new(96, 100, 64);
        renderer.fill(0, 0, 100, 64, CARD);
        renderer.text_button(button, control, "Off");
        // SAFETY: GdiFlush takes no arguments and only waits for pending drawing.
        unsafe { GdiFlush() };
        let edge = pixel_at(&renderer, 20, 32);
        let fill = pixel_at(&renderer, 24, 24);
        match control {
            Control::Off => assert_eq!((edge, fill), (CARD, CARD)),
            Control::Rest => assert_eq!((edge, fill), (EDGE, CARD)),
            Control::Hover => assert_eq!((edge, fill), (EDGE, CONTROL_HOVER)),
            Control::Pressed | Control::On => assert_eq!(fill, ACCENT),
            Control::OnHover => assert_eq!(fill, mix(ACCENT, TEXT, 0.2)),
        }
        seen.push(block(&renderer, 20, 20, 76, 44));
    }
    assert_eq!(seen[3], seen[4]);
    for first in 0..seen.len() {
        for second in first + 1..seen.len() {
            if (first, second) != (3, 4) {
                assert_ne!(seen[first], seen[second], "{first} vs {second}");
            }
        }
    }
}

#[test]
fn empty_text_draws_nothing() {
    let renderer = Renderer::new(96, 40, 40);
    renderer.fill(0, 0, 40, 40, BACKGROUND);
    renderer.text_in_bounds((0, 0, 40, 40), FONT_BODY, TEXT, DT_LEFT, "");
    // SAFETY: GdiFlush takes no arguments and only waits for pending drawing.
    unsafe { GdiFlush() };
    assert!(
        block(&renderer, 0, 0, 40, 40)
            .iter()
            .all(|&color| color == BACKGROUND)
    );
}

#[test]
fn ordinals() {
    for (place, text) in [
        (1, "1st"),
        (2, "2nd"),
        (3, "3rd"),
        (4, "4th"),
        (11, "11th"),
        (12, "12th"),
        (13, "13th"),
        (21, "21st"),
        (22, "22nd"),
        (23, "23rd"),
        (32, "32nd"),
        (101, "101st"),
        (111, "111th"),
        (112, "112th"),
    ] {
        assert_eq!(ordinal(place), text);
    }
}

#[test]
fn board_keeps_you_in_view() {
    let index = |pane: &PartyPane| {
        pane.board()
            .iter()
            .map(|(slot, _)| *slot)
            .collect::<Vec<_>>()
    };
    assert_eq!(index(&ranked(5, Some(2))), [0, 1, 2, 3, 4]);
    assert_eq!(index(&ranked(32, Some(3))), (0..10).collect::<Vec<_>>());
    assert_eq!(index(&ranked(32, Some(9))), (0..10).collect::<Vec<_>>());
    let mut tail: Vec<usize> = (0..9).collect();
    tail.push(10);
    assert_eq!(index(&ranked(32, Some(10))), tail);
    tail[9] = 31;
    assert_eq!(index(&ranked(32, Some(31))), tail);
    assert_eq!(index(&ranked(32, None)), (0..10).collect::<Vec<_>>());
    assert!(ranked(32, Some(31)).board()[9].1.is_local_player);
}

#[test]
fn gap_line_names_the_nearest_rival() {
    let two = |first: (&str, bool, u64), second: (&str, bool, u64)| {
        pane(vec![
            party_row(first.0, first.1, first.2, 0, None, 0),
            party_row(second.0, second.1, second.2, 0, None, 0),
        ])
    };
    assert_eq!(
        two(("Alice", false, 1300), ("Me", true, 100))
            .gap_line()
            .as_deref(),
        Some("1.20K behind Alice")
    );
    assert_eq!(
        two(("Me", true, 300), ("Bob", false, 100))
            .gap_line()
            .as_deref(),
        Some("200 ahead of Bob")
    );
    assert_eq!(
        two(("Me", true, 300), ("Bob", false, 300))
            .gap_line()
            .as_deref(),
        Some("tied with Bob")
    );
    assert_eq!(
        two(("Alice", false, 300), ("Bob", false, 100)).gap_line(),
        None
    );
    assert_eq!(ranked(1, Some(0)).gap_line(), None);
}

#[test]
fn status_words_follow_the_link() {
    let mut pane = PartyPane::default();
    assert_eq!(pane.status(), ("off", DIM));
    pane.is_enabled = true;
    assert_eq!(pane.status(), ("waiting for Ecliptica", DIM));
    pane.is_ready = true;
    for (link, word, color) in [
        (Link::Off, "connecting", AMBER),
        (Link::Connecting, "connecting", AMBER),
        (Link::Connected, "connected", GOOD),
        (Link::Retrying, "can't reach the server", DANGER),
        (Link::Full, "sharing is full", DANGER),
        (Link::Taken, "already sharing", DANGER),
    ] {
        pane.link = link;
        assert_eq!(pane.status(), (word, color));
    }
}

#[test]
fn party_layout_lines_up() {
    let (first_card_x, first_card_y, first_card_width, first_card_height) = PARTY_CARD1;
    let (second_card_x, second_card_y, second_card_width, second_card_height) = PARTY_CARD2;
    assert_eq!(
        (
            first_card_x,
            second_card_x,
            first_card_width,
            second_card_width
        ),
        (MARGIN, MARGIN, CONTENT_WIDTH, CONTENT_WIDTH)
    );
    assert_eq!(first_card_y + first_card_height + 8, second_card_y);
    let (older_x, older_y, older_width, older_height) = PARTY_OLDER;
    let (page_x, page_y, page_width, page_height) = PARTY_PAGE;
    let (newer_x, newer_y, newer_width, newer_height) = PARTY_NEWER;
    assert_eq!(second_card_y + second_card_height + 8, older_y);
    assert_eq!(older_y + older_height + MARGIN, PARTY_HEIGHT);
    assert_eq!(
        (page_y, newer_y, page_height, newer_height),
        (older_y, older_y, older_height, older_height)
    );
    assert_eq!(
        (older_x + older_width, page_x + page_width),
        (page_x, newer_x)
    );
    assert_eq!(older_x, PARTY_WIDTH - (newer_x + newer_width));
    assert_eq!(PARTY_MODE_HIT, (MARGIN, 386, 84, 20));
    assert!(PARTY_MODE_HIT.0 + PARTY_MODE_HIT.2 < older_x);
    assert_eq!(PARTY_COPY_HIT, (292, 386, 54, 20));
    assert!(newer_x + newer_width < PARTY_COPY_HIT.0);
    assert_eq!(PARTY_COPY_HIT.0 + PARTY_COPY_HIT.2, PARTY_WIDTH - MARGIN);
    assert_eq!(first_card_y, PARTY_CLOSE_HIT.1 + PARTY_CLOSE_HIT.3 + 8);
    let rows_end = PARTY_ROW_TOP + crate::numeric::to_i32(PARTY_ROWS) * PARTY_ROW_HEIGHT;
    assert!(
        rows_end <= second_card_y + second_card_height - 4,
        "{rows_end}"
    );
    let columns = [PARTY_RANK, PARTY_NAME, PARTY_BAR, PARTY_DAMAGE, PARTY_TAKEN];
    assert!(columns[0].0 >= second_card_x + 12);
    for pair in columns.windows(2) {
        assert!(pair[0].0 + pair[0].1 + 6 <= pair[1].0, "{pair:?}");
    }
    assert_eq!(
        PARTY_TAKEN.0 + PARTY_TAKEN.1,
        second_card_x + second_card_width - 12
    );
    let (toggle_x, toggle_y, toggle_width, toggle_height) = PARTY_TOGGLE;
    assert_eq!(toggle_x + toggle_width + 8, PARTY_CLOSE_BUTTON.0);
    assert_eq!(
        (toggle_y, toggle_height),
        (PARTY_CLOSE_BUTTON.1, PARTY_CLOSE_BUTTON.3)
    );
    assert_eq!(PARTY_CLOSE_HIT.0 + PARTY_CLOSE_HIT.2, PARTY_WIDTH);
    assert_eq!((PARTY_WIDTH, LOGICAL_WIDTH), (360, 360));
}

#[test]
fn party_hit_regions() {
    for dpi in DPIS {
        let renderer = Renderer::new(dpi, PARTY_WIDTH, PARTY_HEIGHT);
        let at = |left: i32, top: i32, is_vr: bool| {
            let pointer = if is_vr {
                Pointer::Laser
            } else {
                Pointer::Mouse
            };
            renderer.party_hit_test(
                renderer.device_pixels(left),
                renderer.device_pixels(top),
                pointer,
                PartyHitOptions::default(),
            )
        };
        assert_eq!(at(PARTY_WIDTH - 1, 0, false), Some(PartyHit::Close));
        assert_eq!(at(324, 35, false), Some(PartyHit::Close));
        assert_eq!(at(322, 20, false), None);
        let (toggle_x, toggle_y, toggle_width, toggle_height) = PARTY_TOGGLE;
        assert_eq!(at(toggle_x, toggle_y, false), Some(PartyHit::Toggle));
        assert_eq!(
            at(
                toggle_x + toggle_width - 1,
                toggle_y + toggle_height - 1,
                false
            ),
            Some(PartyHit::Toggle)
        );
        assert_eq!(at(toggle_x - 1, toggle_y, false), None);
        assert_eq!(at(300, 50, false), Some(PartyHit::Status));
        assert_eq!(at(100, 90, false), Some(PartyHit::Rank));
        assert_eq!(at(100, 200, false), Some(PartyHit::Board));
        assert_eq!(at(4, 4, false), None);
        assert_eq!(at(100, 20, false), None);
        assert_eq!(at(100, 120, false), None);
        assert_eq!(at(100, PARTY_HEIGHT - 4, false), None);
        assert_eq!(at(PARTY_WIDTH - 1, 0, true), None);
        assert_eq!(at(toggle_x + 4, toggle_y + 4, true), None);
        assert_eq!(at(100, 200, true), Some(PartyHit::Board));
        let full = PartyHitOptions {
            has_pager: true,
            has_mode: true,
            has_copy: true,
            row_count: 3,
        };
        assert_eq!(
            renderer.party_hit_test(
                renderer.device_pixels(PARTY_MODE_HIT.0 + 4),
                renderer.device_pixels(PARTY_MODE_HIT.1 + 4),
                Pointer::Mouse,
                full,
            ),
            Some(PartyHit::Mode)
        );
        assert_eq!(
            renderer.party_hit_test(
                renderer.device_pixels(PARTY_COPY_HIT.0 + 4),
                renderer.device_pixels(PARTY_COPY_HIT.1 + 4),
                Pointer::Mouse,
                full,
            ),
            Some(PartyHit::Copy)
        );
        assert_eq!(
            renderer.party_hit_test(
                renderer.device_pixels(100),
                renderer.device_pixels(PARTY_ROW_TOP + 4),
                Pointer::Mouse,
                full,
            ),
            Some(PartyHit::Row(0))
        );
        assert_eq!(
            renderer.party_hit_test(
                renderer.device_pixels(100),
                renderer.device_pixels(PARTY_ROW_TOP + 4 * PARTY_ROW_HEIGHT + 4),
                Pointer::Mouse,
                full,
            ),
            Some(PartyHit::Board)
        );
    }
}

#[test]
fn party_hit_clickability_and_tips() {
    assert!(
        PartyHit::Close.is_clickable()
            && PartyHit::Toggle.is_clickable()
            && PartyHit::Mode.is_clickable()
            && PartyHit::Copy.is_clickable()
    );
    for hit in [
        PartyHit::Status,
        PartyHit::Rank,
        PartyHit::Board,
        PartyHit::Row(0),
    ] {
        assert!(!hit.is_clickable());
    }
    for is_on in [false, true] {
        for hit in [
            PartyHit::Close,
            PartyHit::Toggle,
            PartyHit::Mode,
            PartyHit::Copy,
            PartyHit::Status,
            PartyHit::Rank,
            PartyHit::Board,
        ] {
            let tip = hit.tip(is_on);
            assert!(!tip.is_empty() && tip.chars().count() <= 70, "{tip}");
            assert!(!tip.contains(['\u{2014}', '\u{2013}']), "{tip}");
        }
    }
}

#[test]
fn party_tooltips_fit_the_window() {
    for dpi in DPIS {
        for is_on in [false, true] {
            for hit in [
                PartyHit::Close,
                PartyHit::Toggle,
                PartyHit::Mode,
                PartyHit::Copy,
                PartyHit::Status,
                PartyHit::Rank,
                PartyHit::Board,
                PartyHit::Row(0),
            ] {
                for link in [Link::Connected, Link::Retrying, Link::Full, Link::Taken] {
                    tip_inside(dpi, hit, is_on, link);
                }
            }
        }
    }
}

#[test]
fn party_window_stress_never_leaves_its_columns() {
    for dpi in DPIS {
        let short = pane(stress_party(Stress::Short));
        let names = pane(stress_party(Stress::Names));
        let huge = pane(stress_party(Stress::Huge));
        let short_renderer = draw(dpi, &short, false);
        let names_renderer = draw(dpi, &names, false);
        let huge_renderer = draw(dpi, &huge, false);
        let scaled = |value: i32| short_renderer.device_pixels(value);
        let (rows_top, rows_bottom) = (
            scaled(PARTY_ROW_TOP),
            scaled(PARTY_ROW_TOP + crate::numeric::to_i32(PARTY_ROWS) * PARTY_ROW_HEIGHT),
        );
        let columns = |renderer: &Renderer| {
            [PARTY_BAR, PARTY_DAMAGE, PARTY_TAKEN]
                .iter()
                .map(|&(left, width)| {
                    block(
                        renderer,
                        scaled(left),
                        rows_top,
                        scaled(left + width),
                        rows_bottom,
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            columns(&short_renderer),
            columns(&names_renderer),
            "long names moved columns at {dpi}"
        );
        for column in [1, 2] {
            assert_ne!(
                columns(&short_renderer)[column],
                columns(&huge_renderer)[column],
                "huge numbers not drawn in column {column} at {dpi}"
            );
        }
        let gaps = [
            (PARTY_RANK.0 + PARTY_RANK.1, PARTY_NAME.0, "rank"),
            (PARTY_NAME.0 + PARTY_NAME.1, PARTY_BAR.0, "name"),
            (PARTY_BAR.0 + PARTY_BAR.1, PARTY_DAMAGE.0, "bar"),
            (PARTY_DAMAGE.0 + PARTY_DAMAGE.1, PARTY_TAKEN.0, "dealt"),
            (PARTY_TAKEN.0 + PARTY_TAKEN.1, PARTY_WIDTH - MARGIN, "taken"),
        ];
        for (renderer, what) in [
            (&short_renderer, "short"),
            (&names_renderer, "names"),
            (&huge_renderer, "huge"),
        ] {
            for row_y in rows_top..rows_bottom {
                for &(start, end, gap_name) in &gaps {
                    for left in scaled(start)..scaled(end) {
                        let color = pixel_at(renderer, left, row_y);
                        assert!(
                            !is_ink(color),
                            "{what} {gap_name} ink {color:06x} at {left},{row_y} ({dpi})"
                        );
                    }
                }
            }
            assert_outside_cards_blank(renderer, &format!("{what} at {dpi}"));
        }
        for row in huge.board() {
            let dealt = row.1.damage;
            assert!(
                short_renderer.text_width(FONT_BODY, &compact(dealt)) <= scaled(PARTY_DAMAGE.1),
                "{dealt} at {dpi}"
            );
            let taken = row.1.taken;
            assert!(
                short_renderer.text_width(FONT_BODY, &compact(taken)) <= scaled(PARTY_TAKEN.1),
                "{taken} taken at {dpi}"
            );
        }
        let (card_x, _, card_width, _) = PARTY_CARD1;
        let rank = ordinal(32);
        let of = "of 32 sharing";
        let need = short_renderer.unscale(short_renderer.text_width(FONT_BIG, &rank))
            + 10
            + short_renderer.unscale(short_renderer.text_width(FONT_BODY, of));
        assert!(need <= card_width - 24, "{need} at {dpi}");
        assert!(card_x + 12 + need <= PARTY_WIDTH - MARGIN - 12);
    }
}

#[test]
fn boss_mode_and_class_spec_tags_stay_inside_name_column() {
    use crate::relay::proto::FLAG_SPECTATING;
    let mut rows = sample_party();
    rows[0].class_id = 1;
    rows[0].boss_strike = 400_000;
    rows[0].boss_non_strike = 100_000;
    rows[1].class_id = 4;
    rows[1].boss_strike = 700_000;
    rows[1].boss_non_strike = 50_000;
    rows[2].flags = FLAG_SPECTATING;
    let mut shown = pane(rows);
    shown.mode = DamageMode::Boss;
    assert!(shown.is_boss_mode());
    assert_eq!(shown.ordered_rows()[0].name, "Me (Alt)");
    assert_eq!(shown.local_player_index(), Some(0));
    for dpi in DPIS {
        let renderer = draw(dpi, &shown, false);
        let scaled = |value: i32| renderer.device_pixels(value);
        let rows_top = scaled(PARTY_ROW_TOP);
        let rows_bottom =
            scaled(PARTY_ROW_TOP + crate::numeric::to_i32(PARTY_ROWS) * PARTY_ROW_HEIGHT);
        for row_y in rows_top..rows_bottom {
            for left in scaled(PARTY_NAME.0 + PARTY_NAME.1)..scaled(PARTY_BAR.0) {
                assert!(
                    !is_ink(pixel_at(&renderer, left, row_y)),
                    "tag leaked past name column at {left},{row_y} ({dpi})"
                );
            }
        }
    }
}
