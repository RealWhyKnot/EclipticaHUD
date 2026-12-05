use super::*;

#[test]
fn board_count_clears_column_labels() {
    use crate::relay::proto::MAX_MEMBERS;
    let base_rows = ranked(MAX_MEMBERS, Some(0)).rows;
    let variants = [
        Some(PartyFight {
            name: "Ha'kli".to_string(),
            secs: 83,
            is_live: true,
            is_down: false,
            ..PartyFight::default()
        }),
        Some(PartyFight {
            name: "Ha'kli".to_string(),
            secs: 83,
            is_live: false,
            is_down: true,
            ..PartyFight::default()
        }),
        None,
    ];
    for dpi in DPIS {
        for fight in &variants {
            let shown = PartyPane {
                present_count: MAX_MEMBERS,
                fight: fight.clone(),
                ..pane(base_rows.clone())
            };
            let renderer = draw(dpi, &shown, false);
            let board = query_rect(&renderer, ".party-board");
            let head_rect = query_rect(&renderer, ".party-board-head");
            assert!(board.contains(head_rect), "{dpi}");
            let left_group = query_rect(&renderer, ".party-board-head > div");
            let left_spans = query_rects(&renderer, ".party-board-head > div > span");
            let col_labels = query_rects(&renderer, ".party-board-head > span");
            assert_eq!(left_spans.len(), 2, "{dpi}");
            assert_eq!(col_labels.len(), 2, "{dpi}");
            assert!(
                left_spans[0].right() <= left_spans[1].left + 0.5,
                "head overlaps count at {dpi}"
            );
            assert!(
                left_group.right() <= col_labels[0].left + 0.5,
                "count overlaps dealt header at {dpi}"
            );
            assert!(
                col_labels[0].right() <= col_labels[1].left + 0.5,
                "dealt overlaps taken header at {dpi}"
            );
            assert!(board.contains_x(col_labels[1]), "{dpi}");
        }
    }
}

#[test]
fn damage_column_uses_one_format_per_board() {
    let mixed = pane(vec![
        party_row("A", false, u64::MAX / 2, 0, None, 0),
        party_row("B", true, 1_234, 0, None, 0),
    ]);
    let only_small = pane(vec![
        party_row("A", false, 0, 0, None, 0),
        party_row("B", true, 1_234, 0, None, 0),
    ]);
    for dpi in DPIS {
        let mixed_renderer = draw(dpi, &mixed, false);
        let small_renderer = draw(dpi, &only_small, false);
        let mixed_row =
            hit_rect_px(&mixed_renderer, PartyHit::Row(1).attr_name()).expect("mixed row 1");
        let small_row =
            hit_rect_px(&small_renderer, PartyHit::Row(1).attr_name()).expect("small row 1");
        assert_ne!(
            block_rect(&mixed_renderer, mixed_row),
            block_rect(&small_renderer, small_row),
            "{dpi}"
        );
        let board = query_rect(&mixed_renderer, ".party-board");
        for row_rect in query_rects(&mixed_renderer, ".party-row") {
            assert!(board.contains(row_rect), "{row_rect:?} at {dpi}");
        }
    }
}

#[test]
fn your_row_is_marked_and_toggle_shows_state() {
    for dpi in DPIS {
        let sample = pane(sample_party());
        let renderer = draw(dpi, &sample, false);
        let row_inset = renderer.device_pixels(6);
        let row0 = hit_rect_px(&renderer, PartyHit::Row(0).attr_name()).expect("row 0");
        let row1 = hit_rect_px(&renderer, PartyHit::Row(1).attr_name()).expect("row 1");
        assert_eq!(
            pixel_at(&renderer, row1.0 + row_inset, row1.1 + row1.3 / 2),
            CARD_HIGHLIGHT,
            "local row bg at {dpi}"
        );
        assert_eq!(
            pixel_at(&renderer, row0.0 + row_inset, row0.1 + row0.3 / 2),
            CARD,
            "other row bg at {dpi}"
        );
        let toggle_inset = renderer.device_pixels(4);
        let toggle_on = hit_rect_px(&renderer, PartyHit::Toggle.attr_name()).expect("toggle on");
        assert_eq!(
            pixel_at(
                &renderer,
                toggle_on.0 + toggle_inset,
                toggle_on.1 + toggle_on.3 / 2
            ),
            ACCENT,
            "toggle on at {dpi}"
        );
        let off = draw(dpi, &PartyPane::default(), false);
        let toggle_off = hit_rect_px(&off, PartyHit::Toggle.attr_name()).expect("toggle off");
        assert_eq!(
            pixel_at(
                &off,
                toggle_off.0 + toggle_inset,
                toggle_off.1 + toggle_off.3 / 2
            ),
            BACKGROUND,
            "toggle off at {dpi}"
        );
        let vr_renderer = draw(dpi, &sample, true);
        assert_eq!(
            hit_center_px(&vr_renderer, PartyHit::Toggle.attr_name()),
            None
        );
        assert_eq!(
            hit_center_px(&vr_renderer, PartyHit::Close.attr_name()),
            None
        );
        let lost = PartyPane {
            link: Link::Retrying,
            ..sample
        };
        let lost_renderer = draw(dpi, &lost, false);
        let lost_row0 =
            hit_rect_px(&lost_renderer, PartyHit::Row(0).attr_name()).expect("lost row 0");
        assert_ne!(
            block_rect(&renderer, row0),
            block_rect(&lost_renderer, lost_row0),
            "stale rows not dimmed at {dpi}"
        );
    }
}

#[test]
fn every_empty_state_says_something_different() {
    let base = |link: Link, is_ready: bool| PartyPane {
        is_enabled: true,
        is_ready,
        link,
        present_count: 3,
        fight: None,
        rows: Vec::new(),
        ..PartyPane::default()
    };
    let states = [
        PartyPane::default(),
        base(Link::Off, false),
        base(Link::Connecting, true),
        base(Link::Retrying, true),
        base(Link::Full, true),
        base(Link::Taken, true),
        base(Link::Connected, true),
    ];
    for dpi in DPIS {
        let shots: Vec<Vec<u32>> = states
            .iter()
            .map(|party_pane| {
                let renderer = draw(dpi, party_pane, false);
                assert_outside_cards_blank(&renderer, &format!("{party_pane:?} at {dpi}"));
                let top = renderer.device_pixels(40);
                block(&renderer, 0, top, renderer.width, renderer.height)
            })
            .collect();
        for first in 0..shots.len() {
            for second in first + 1..shots.len() {
                assert_ne!(
                    shots[first], shots[second],
                    "states {first} and {second} at {dpi}"
                );
            }
        }
    }
}

#[test]
fn off_explainer_fits_its_card() {
    for dpi in DPIS {
        let renderer = draw(dpi, &PartyPane::default(), false);
        let board = query_rect(&renderer, ".party-board");
        let paragraphs = query_rects(&renderer, ".party-off p");
        assert_eq!(paragraphs.len(), 3, "{dpi}");
        for para in &paragraphs {
            assert!(para.width > 0.0 && para.height > 0.0, "{para:?} at {dpi}");
            assert!(
                board.contains(*para),
                "paragraph {para:?} escaped board {board:?} at {dpi}"
            );
            assert!(
                para.bottom() <= board.bottom() - 2.0,
                "paragraph touches board bottom at {dpi}"
            );
        }
        let board_px = hit_rect_px(&renderer, PartyHit::Board.attr_name()).expect("board px");
        assert!(
            block_rect(&renderer, board_px).into_iter().any(is_ink),
            "off explainer drew no ink at {dpi}"
        );
    }
}

#[test]
fn settings_rows_fit_their_labels() {
    let game_state = GameState::default();
    for dpi in DPIS {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        renderer.draw_main(
            &game_state,
            &Frame {
                flags: frame()
                    .flags
                    .with(Flag::SettingsOpen, true)
                    .with(Flag::Sound, true)
                    .with(Flag::Discord, false),
                hover: None,
                view_run: None,
                view_group: None,
                scale: 2.0,
                alpha: 100,
                window: 30,
                music_cache_bytes: 999_900_000,
                ..frame()
            },
        );
        let viewport = viewport_rect(&renderer);
        let card = query_rect(&renderer, ".settings-card");
        assert!(viewport.contains(card), "card {card:?} at {dpi}");
        let row_nodes = query_nodes(&renderer, ".setting-row");
        assert_eq!(row_nodes.len(), 13, "{dpi}");
        let mut prev_bottom = card.top;
        for row_node in row_nodes {
            let row_rect = node_rect(&renderer, row_node).expect("setting row rect");
            assert!(card.contains(row_rect), "row {row_rect:?} at {dpi}");
            assert!(row_rect.top >= prev_bottom - 0.5, "row overlap at {dpi}");
            prev_bottom = row_rect.bottom();
            let label_id = renderer
                .doc()
                .query_selector_in(row_node, ".setting-label")
                .expect("valid selector")
                .expect("setting label exists");
            let controls_id = renderer
                .doc()
                .query_selector_in(row_node, ".setting-controls")
                .expect("valid selector")
                .expect("setting controls exist");
            let label = node_rect(&renderer, label_id).expect("label rect");
            let controls = node_rect(&renderer, controls_id).expect("controls rect");
            assert!(
                row_rect.contains(label) && row_rect.contains(controls),
                "{dpi}"
            );
            assert!(
                label.right() <= controls.left + 0.5,
                "label {label:?} overlaps controls {controls:?} at {dpi}"
            );
        }
        let inset = renderer.device_pixels(4);
        let sound_px = hit_rect_px(&renderer, Hit::Sound.attr_name()).expect("sound toggle");
        assert_eq!(
            pixel_at(&renderer, sound_px.0 + inset, sound_px.1 + sound_px.3 / 2),
            ACCENT,
            "sound on at {dpi}"
        );
        let discord_px = hit_rect_px(&renderer, Hit::Discord.attr_name()).expect("discord toggle");
        assert_eq!(
            pixel_at(
                &renderer,
                discord_px.0 + inset,
                discord_px.1 + discord_px.3 / 2
            ),
            CARD_HIGHLIGHT,
            "discord off at {dpi}"
        );
    }
}

#[test]
fn titlebar_buttons_are_evenly_spaced_and_outlined() {
    let game_state = GameState::default();
    let hits = [Hit::Party, Hit::Settings, Hit::Pin, Hit::Log, Hit::Close];
    for dpi in DPIS {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        renderer.draw_main(
            &game_state,
            &Frame {
                hover: None,
                view_run: None,
                view_group: None,
                ..frame()
            },
        );
        let titlebar = query_rect(&renderer, ".titlebar");
        let rects: Vec<Rect> = hits
            .iter()
            .map(|hit| hit_rect_logical(&renderer, hit.attr_name()))
            .collect();
        for rect in &rects {
            assert!(titlebar.contains(*rect), "{rect:?} at {dpi}");
            assert!(rect.width > 0.0 && rect.height > 0.0, "{rect:?} at {dpi}");
        }
        let first_gap = rects[1].left - rects[0].right();
        assert!(first_gap >= 2.0, "gap {first_gap} at {dpi}");
        for pair in rects.windows(2) {
            assert!(!pair[0].overlaps(pair[1]), "{dpi}");
            let gap = pair[1].left - pair[0].right();
            assert!(
                (gap - first_gap).abs() <= 1.0,
                "gap {gap} vs {first_gap} at {dpi}"
            );
        }
        for hit in hits {
            let (center_x, center_y) = hit_center_px(&renderer, hit.attr_name())
                .unwrap_or_else(|| panic!("missing center for {hit:?} at {dpi}"));
            assert_eq!(renderer.hit_test(center_x, center_y), Some(hit), "{dpi}");
        }
    }
}

#[test]
fn rank_line_keeps_its_descenders() {
    let shown = ranked(32, Some(31));
    for dpi in DPIS {
        let renderer = draw(dpi, &shown, false);
        let summary = query_rect(&renderer, ".party-summary");
        let rank = hit_rect_logical(&renderer, PartyHit::Rank.attr_name());
        assert!(summary.contains(rank), "rank {rank:?} at {dpi}");
        let body = query_rect(&renderer, "#hit-party-rank .t-body");
        let tiny = query_rect(&renderer, "#hit-party-rank .t-tiny");
        assert!(rank.contains(body) && rank.contains(tiny), "{dpi}");
        assert!(body.height >= 16.0, "body height {} at {dpi}", body.height);
        assert!(body.bottom() <= tiny.top + 0.5, "{dpi}");
    }
}

#[test]
fn empty_board_messages_fit_and_name_the_fight() {
    let base = |link: Link, is_ready: bool| PartyPane {
        is_enabled: true,
        is_ready,
        link,
        present_count: 3,
        fight: None,
        rows: Vec::new(),
        ..PartyPane::default()
    };
    let states = [
        base(Link::Off, false),
        base(Link::Connecting, true),
        base(Link::Off, true),
        base(Link::Retrying, true),
        base(Link::Full, true),
        base(Link::Taken, true),
        base(Link::Connected, true),
    ];
    for dpi in DPIS {
        for party_pane in &states {
            let message = party_pane.board_empty().expect("empty board message");
            assert!(message.chars().next().is_some());
            let renderer = draw(dpi, party_pane, false);
            let board = query_rect(&renderer, ".party-board");
            let msg_rect = query_rect(&renderer, ".party-board .t-body");
            assert!(
                msg_rect.width > 0.0 && msg_rect.height > 0.0,
                "{message} at {dpi}"
            );
            assert!(board.contains(msg_rect), "{message}: {msg_rect:?} at {dpi}");
        }
    }
    let fight = |is_live: bool| PartyFight {
        name: "Ha'kli".to_string(),
        secs: 83,
        is_live,
        is_down: !is_live,
        ..PartyFight::default()
    };
    let mut party_pane = base(Link::Connected, true);
    assert_eq!(party_pane.board_head(), "BOSS DAMAGE");
    party_pane.fight = Some(fight(true));
    assert_eq!(party_pane.board_head(), "THIS FIGHT");
    party_pane.fight = Some(fight(false));
    assert_eq!(party_pane.board_head(), "LAST FIGHT");
    party_pane.rows = sample_party();
    assert_eq!(party_pane.board_empty(), None);
}

#[test]
fn page_label_fits_five_digit_counts() {
    let mut rows = sample_party();
    rows[0].boss_strike = 400_000;
    let shown = PartyPane {
        pages: 99_998,
        page: 0,
        ..pane(rows)
    };
    assert_eq!(shown.page_label(), "99999/99999");
    for dpi in DPIS {
        let renderer = draw(dpi, &shown, false);
        let footer = query_rect(&renderer, ".party-footer");
        let mode = hit_rect_logical(&renderer, PartyHit::Mode.attr_name());
        let older = hit_rect_logical(&renderer, PartyHit::Older.attr_name());
        let label = query_rect(&renderer, ".party-footer .num");
        let newer = hit_rect_logical(&renderer, PartyHit::Newer.attr_name());
        let copy = hit_rect_logical(&renderer, PartyHit::Copy.attr_name());
        let parts = [mode, older, label, newer, copy];
        for part in parts {
            assert!(footer.contains(part), "{part:?} at {dpi}");
        }
        for pair in parts.windows(2) {
            assert!(
                pair[0].right() <= pair[1].left + 0.5,
                "footer overlap {:?} vs {:?} at {dpi}",
                pair[0],
                pair[1]
            );
        }
    }
}

#[test]
fn usage_question_fits_at_every_dpi() {
    let game_state = GameState::default();
    for dpi in DPIS {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        renderer.draw_main(
            &game_state,
            &Frame {
                flags: frame().flags.with(Flag::UsageAsk, true),
                hover: None,
                view_run: None,
                view_group: None,
                ..frame()
            },
        );
        let viewport = viewport_rect(&renderer);
        let card = query_rect(&renderer, ".prompt-card");
        let yes = hit_rect_logical(&renderer, Hit::UsageYes.attr_name());
        let no = hit_rect_logical(&renderer, Hit::UsageNo.attr_name());
        assert!(viewport.contains(card), "card {card:?} at {dpi}");
        assert!(card.contains(yes) && card.contains(no), "{dpi}");
        assert!(yes.right() <= no.left + 0.5, "buttons overlap at {dpi}");
        let (yes_x, yes_y) = hit_center_px(&renderer, Hit::UsageYes.attr_name()).expect("yes");
        let (no_x, no_y) = hit_center_px(&renderer, Hit::UsageNo.attr_name()).expect("no");
        assert_eq!(
            renderer.hit_test(yes_x, yes_y),
            Some(Hit::UsageYes),
            "{dpi}"
        );
        assert_eq!(renderer.hit_test(no_x, no_y), Some(Hit::UsageNo), "{dpi}");
    }
}

#[test]
fn dead_tag_leaves_room_for_the_name() {
    let mut rows = sample_party();
    rows[0].life = 3;
    rows[1].life = 2;
    let shown = pane(rows);
    for dpi in DPIS {
        let renderer = draw(dpi, &shown, false);
        let row_nodes = query_nodes(&renderer, ".party-row");
        for row_index in [0, 1] {
            let row_node = row_nodes[row_index];
            let name_cell_id = renderer
                .doc()
                .query_selector_in(row_node, ".party-name-cell")
                .expect("valid selector")
                .expect("name cell");
            let badge_id = renderer
                .doc()
                .query_selector_in(name_cell_id, ".party-badge")
                .expect("valid selector")
                .expect("dead badge");
            let name_id = renderer
                .doc()
                .query_selector_in(name_cell_id, ".ellipsis")
                .expect("valid selector")
                .expect("name span");
            let cell = node_rect(&renderer, name_cell_id).expect("cell rect");
            let badge = node_rect(&renderer, badge_id).expect("badge rect");
            let name = node_rect(&renderer, name_id).expect("name rect");
            assert!(cell.contains(badge) && cell.contains(name), "{dpi}");
            assert!(badge.right() <= name.left + 0.5, "{dpi}");
            assert!(name.width >= 40.0, "name width {} at {dpi}", name.width);
        }
    }
}

#[test]
fn party_resize_taller_shows_more_than_ten_rows() {
    let shown = ranked(24, Some(0));
    let view = PartyView {
        pane: &shown,
        hover: None,
        pressed: None,
        tip: None,
        is_vr: false,
        is_copied: false,
    };
    for dpi in DPIS {
        let mut renderer = Renderer::new(dpi, PARTY_WIDTH, PARTY_HEIGHT);
        renderer.draw_party(&view);
        assert_eq!(
            query_rects(&renderer, ".party-row").len(),
            PARTY_ROWS,
            "{dpi}"
        );
        renderer.resize(dpi, PARTY_WIDTH, 640);
        renderer.draw_party(&view);
        let board = query_rect(&renderer, ".party-board");
        let tall_rows = query_rects(&renderer, ".party-row");
        assert!(
            tall_rows.len() > PARTY_ROWS,
            "expected >{PARTY_ROWS} rows at 360x640, got {} ({dpi})",
            tall_rows.len()
        );
        for row_rect in &tall_rows {
            assert!(row_rect.width > 0.0 && row_rect.height > 0.0, "{dpi}");
            assert!(board.contains_x(*row_rect), "{row_rect:?} at {dpi}");
        }
        for pair in tall_rows.windows(2) {
            assert!(pair[0].bottom() <= pair[1].top + 0.5, "{dpi}");
        }
        let visible_inside = tall_rows
            .iter()
            .filter(|row_rect| board.contains(**row_rect))
            .count();
        assert!(
            visible_inside > PARTY_ROWS,
            "only {visible_inside} rows visible inside board at {dpi}"
        );
    }
}
