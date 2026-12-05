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
    let accent_hover = rgb(0x9d, 0x85, 0xfc);
    let states = [
        (false, None, None, BACKGROUND),
        (false, Some(PartyHit::Toggle), None, CONTROL_HOVER),
        (
            false,
            Some(PartyHit::Toggle),
            Some(PartyHit::Toggle),
            ACCENT,
        ),
        (true, None, None, ACCENT),
        (true, Some(PartyHit::Toggle), None, accent_hover),
    ];
    let mut seen = Vec::new();
    for (is_enabled, hover, pressed, expected_fill) in states {
        let shown = PartyPane {
            is_enabled,
            ..PartyPane::default()
        };
        let mut renderer = Renderer::new(96, PARTY_WIDTH, PARTY_HEIGHT);
        renderer.draw_party(&PartyView {
            pane: &shown,
            hover,
            pressed,
            tip: None,
            is_vr: false,
            is_copied: false,
        });
        let rect = hit_rect_px(&renderer, PartyHit::Toggle.attr_name())
            .expect("party toggle button exists");
        let fill = pixel_at(&renderer, rect.0 + 4, rect.1 + rect.3 / 2);
        assert_eq!(
            fill, expected_fill,
            "toggle fill for ({is_enabled}, {hover:?}, {pressed:?})"
        );
        seen.push(block_rect(&renderer, rect));
    }
    for first in 0..seen.len() {
        for second in first + 1..seen.len() {
            assert_ne!(seen[first], seen[second], "{first} vs {second}");
        }
    }
    let disabled_pane = PartyPane {
        pages: 1,
        page: 0,
        ..pane(sample_party())
    };
    let enabled_pane = PartyPane {
        pages: 1,
        page: 1,
        ..pane(sample_party())
    };
    let disabled_renderer = draw(96, &disabled_pane, false);
    let enabled_renderer = draw(96, &enabled_pane, false);
    let off_rect = hit_rect_px(&disabled_renderer, PartyHit::Newer.attr_name())
        .expect("newer button in disabled state");
    let rest_rect = hit_rect_px(&enabled_renderer, PartyHit::Newer.attr_name())
        .expect("newer button in rest state");
    assert_ne!(
        block_rect(&disabled_renderer, off_rect),
        block_rect(&enabled_renderer, rest_rect)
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
    let index = |party_pane: &PartyPane| {
        party_pane
            .board()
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
    let mut party_pane = PartyPane::default();
    assert_eq!(party_pane.status(), ("off", DIM));
    party_pane.is_enabled = true;
    assert_eq!(party_pane.status(), ("waiting for Ecliptica", DIM));
    party_pane.is_ready = true;
    for (link, word, color) in [
        (Link::Off, "connecting", AMBER),
        (Link::Connecting, "connecting", AMBER),
        (Link::Connected, "connected", GOOD),
        (Link::Retrying, "can't reach the server", DANGER),
        (Link::Full, "sharing is full", DANGER),
        (Link::Taken, "already sharing", DANGER),
    ] {
        party_pane.link = link;
        assert_eq!(party_pane.status(), (word, color));
    }
}

#[test]
fn party_layout_lines_up() {
    let mut shown = ranked(12, Some(1));
    shown.rows[0].boss_strike = 500;
    shown.pages = 2;
    shown.page = 1;
    for dpi in DPIS {
        let renderer = draw(dpi, &shown, false);
        let titlebar = query_rect(&renderer, ".titlebar");
        let summary = query_rect(&renderer, ".party-summary");
        let board = query_rect(&renderer, ".party-board");
        let footer = query_rect(&renderer, ".party-footer");
        assert!((summary.left - board.left).abs() <= 0.5, "{dpi}");
        assert!((summary.width - board.width).abs() <= 0.5, "{dpi}");
        assert!(titlebar.bottom() <= summary.top + 0.5, "{dpi}");
        assert!(summary.bottom() <= board.top + 0.5, "{dpi}");
        assert!(board.bottom() <= footer.top + 0.5, "{dpi}");

        let toggle = hit_rect_logical(&renderer, PartyHit::Toggle.attr_name());
        let close = hit_rect_logical(&renderer, PartyHit::Close.attr_name());
        assert!(
            titlebar.contains(toggle) && titlebar.contains(close),
            "{dpi}"
        );
        assert!(toggle.right() <= close.left + 0.5, "{dpi}");

        let mode = hit_rect_logical(&renderer, PartyHit::Mode.attr_name());
        let older = hit_rect_logical(&renderer, PartyHit::Older.attr_name());
        let newer = hit_rect_logical(&renderer, PartyHit::Newer.attr_name());
        let copy = hit_rect_logical(&renderer, PartyHit::Copy.attr_name());
        for control in [mode, older, newer, copy] {
            assert!(footer.contains(control), "{control:?} at {dpi}");
        }
        assert!(mode.right() <= older.left + 0.5, "{dpi}");
        assert!(older.right() <= newer.left + 0.5, "{dpi}");
        assert!(newer.right() <= copy.left + 0.5, "{dpi}");

        let rows = query_rects(&renderer, ".party-row");
        assert_eq!(rows.len(), PARTY_ROWS, "{dpi}");
        for pair in rows.windows(2) {
            assert!(pair[0].bottom() <= pair[1].top + 0.5, "{dpi}");
        }
        for row_rect in rows {
            assert!(board.contains(row_rect), "{row_rect:?} at {dpi}");
        }
    }
}

#[test]
fn party_hit_regions() {
    let mut rows = sample_party();
    rows[0].boss_strike = 400_000;
    let shown = PartyPane {
        pages: 2,
        page: 1,
        ..pane(rows)
    };
    let full = PartyHitOptions {
        has_pager: true,
        has_mode: true,
        has_copy: true,
        row_count: 3,
    };
    for dpi in DPIS {
        let renderer = draw(dpi, &shown, false);
        for hit in [
            PartyHit::Close,
            PartyHit::Toggle,
            PartyHit::Status,
            PartyHit::Rank,
            PartyHit::Mode,
            PartyHit::Older,
            PartyHit::Newer,
            PartyHit::Copy,
            PartyHit::Row(0),
            PartyHit::Row(1),
            PartyHit::Row(2),
        ] {
            let (center_x, center_y) = hit_center_px(&renderer, hit.attr_name())
                .unwrap_or_else(|| panic!("missing hit center for {hit:?} at {dpi}"));
            assert_eq!(
                renderer.party_hit_test(center_x, center_y, Pointer::Mouse, full),
                Some(hit),
                "mouse {hit:?} at {dpi}"
            );
            let laser_hit = renderer.party_hit_test(center_x, center_y, Pointer::Laser, full);
            if hit.is_clickable() {
                assert_eq!(laser_hit, None, "laser should hide {hit:?} at {dpi}");
            } else {
                assert_eq!(laser_hit, Some(hit), "laser {hit:?} at {dpi}");
            }
        }
        let (fourth_x, fourth_y) =
            hit_center_px(&renderer, PartyHit::Row(3).attr_name()).expect("fourth row exists");
        assert_eq!(
            renderer.party_hit_test(fourth_x, fourth_y, Pointer::Mouse, full),
            Some(PartyHit::Board),
            "row beyond row_count falls back to Board at {dpi}"
        );
        let vr_renderer = draw(dpi, &shown, true);
        for desktop_hit in [
            PartyHit::Close,
            PartyHit::Toggle,
            PartyHit::Mode,
            PartyHit::Copy,
        ] {
            assert_eq!(
                hit_center_px(&vr_renderer, desktop_hit.attr_name()),
                None,
                "VR should hide {desktop_hit:?} at {dpi}"
            );
        }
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
                PartyHit::Rank,
                PartyHit::Board,
                PartyHit::Row(0),
            ] {
                tip_inside(dpi, hit, is_on, Link::Connected);
            }
            for link in [Link::Connected, Link::Retrying, Link::Full, Link::Taken] {
                tip_inside(dpi, PartyHit::Status, is_on, link);
            }
        }
    }
}

fn assert_row_columns_clean(renderer: &Renderer, what: &str) -> Vec<Vec<Rect>> {
    let board = query_rect(renderer, ".party-board");
    let row_nodes = query_nodes(renderer, ".party-row");
    assert_eq!(row_nodes.len(), PARTY_ROWS, "{what}");
    let mut columns = Vec::with_capacity(row_nodes.len());
    for row_node in row_nodes {
        let row_rect = node_rect(renderer, row_node).expect("party row has rect");
        assert!(board.contains(row_rect), "{what}: row {row_rect:?}");
        let cells = child_rects(renderer, row_node);
        assert_eq!(cells.len(), 5, "{what}: expected 5 cells");
        for cell in &cells {
            assert!(
                row_rect.contains(*cell),
                "{what}: cell {cell:?} in {row_rect:?}"
            );
        }
        for pair in cells.windows(2) {
            assert!(
                !pair[0].overlaps(pair[1]) && pair[0].right() <= pair[1].left + 0.5,
                "{what}: overlapping cells {:?} vs {:?}",
                pair[0],
                pair[1]
            );
        }
        columns.push(cells);
    }
    columns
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
        let short_cols = assert_row_columns_clean(&short_renderer, &format!("short at {dpi}"));
        let names_cols = assert_row_columns_clean(&names_renderer, &format!("names at {dpi}"));
        let huge_cols = assert_row_columns_clean(&huge_renderer, &format!("huge at {dpi}"));
        for (short_row, names_row) in short_cols.iter().zip(&names_cols) {
            for col in 2..5 {
                assert!(
                    (short_row[col].left - names_row[col].left).abs() <= 0.5
                        && (short_row[col].width - names_row[col].width).abs() <= 0.5,
                    "long names shifted column {col} at {dpi}"
                );
            }
        }
        assert_eq!(huge_cols.len(), PARTY_ROWS);
        let short_row0 =
            hit_rect_px(&short_renderer, PartyHit::Row(0).attr_name()).expect("short row 0");
        let huge_row0 =
            hit_rect_px(&huge_renderer, PartyHit::Row(0).attr_name()).expect("huge row 0");
        assert_ne!(
            block_rect(&short_renderer, short_row0),
            block_rect(&huge_renderer, huge_row0),
            "huge numbers not drawn differently at {dpi}"
        );
        for (renderer, what) in [
            (&short_renderer, "short"),
            (&names_renderer, "names"),
            (&huge_renderer, "huge"),
        ] {
            assert_outside_cards_blank(renderer, &format!("{what} at {dpi}"));
            let summary = query_rect(renderer, ".party-summary");
            let rank = hit_rect_logical(renderer, PartyHit::Rank.attr_name());
            assert!(summary.contains(rank), "{what}: rank {rank:?} at {dpi}");
        }
    }
}

#[test]
fn boss_mode_and_class_spec_tags_stay_inside_name_column() {
    use crate::relay::proto::FLAG_SPECTATING;
    let mut rows = sample_party();
    rows[0].class_id = 1;
    rows[0].boss_strike = 400_000;
    rows[0].boss_non_strike = 100_000;
    rows[0].life = 2;
    rows[1].class_id = 4;
    rows[1].boss_strike = 700_000;
    rows[1].boss_non_strike = 50_000;
    rows[2].flags = FLAG_SPECTATING;
    rows[2].life = 3;
    let mut shown = pane(rows);
    shown.mode = DamageMode::Boss;
    assert!(shown.is_boss_mode());
    assert_eq!(shown.ordered_rows()[0].name, "Me (Alt)");
    assert_eq!(shown.local_player_index(), Some(0));
    for dpi in DPIS {
        let renderer = draw(dpi, &shown, false);
        let row_nodes = query_nodes(&renderer, ".party-row");
        assert!(!row_nodes.is_empty(), "{dpi}");
        for row_node in row_nodes {
            let row_rect = node_rect(&renderer, row_node).expect("row rect");
            let cells = child_rects(&renderer, row_node);
            assert_eq!(cells.len(), 5, "{dpi}");
            let name_cell = cells[1];
            let bar_track = cells[2];
            assert!(row_rect.contains(name_cell), "{dpi}");
            assert!(name_cell.right() <= bar_track.left + 0.5, "{dpi}");
            let badges = renderer
                .doc()
                .query_selector_all_in(row_node, ".party-badge")
                .expect("valid badge selector");
            for badge_id in badges {
                let badge_rect = node_rect(&renderer, badge_id).expect("badge rect");
                assert!(
                    name_cell.contains(badge_rect),
                    "badge {badge_rect:?} escaped name cell {name_cell:?} at {dpi}"
                );
            }
        }
    }
}
