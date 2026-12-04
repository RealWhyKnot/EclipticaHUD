use super::*;

#[test]
fn board_count_clears_column_labels() {
    use crate::relay::proto::MAX_MEMBERS;
    for dpi in DPIS {
        let renderer = Renderer::new(dpi, PARTY_WIDTH, PARTY_HEIGHT);
        let label_width =
            |font: usize, text: &str| renderer.unscale(renderer.text_width(font, text));
        let count = format!("{MAX_MEMBERS} of {MAX_MEMBERS} here sharing");
        let label = PARTY_DAMAGE.0 + PARTY_DAMAGE.1 - label_width(FONT_LABEL, "DEALT");
        for head in ["THIS FIGHT", "LAST FIGHT", "BOSS DAMAGE"] {
            let end = PARTY_CARD2.0
                + 12
                + label_width(FONT_LABEL, head)
                + 10
                + label_width(FONT_TINY, &count);
            assert!(
                end + 6 <= label,
                "{head} ends {end}, DEALT at {label}, {dpi}"
            );
        }
    }
}

#[test]
fn damage_column_uses_one_format_per_board() {
    for dpi in DPIS {
        let renderer = Renderer::new(dpi, PARTY_WIDTH, PARTY_HEIGHT);
        let fits = |value: u64| {
            renderer.text_width(FONT_BODY, &group_digits(value))
                <= renderer.device_pixels(PARTY_DAMAGE.1)
        };
        assert!(fits(9_999_999), "{dpi}");
        assert!(!fits(u64::MAX), "{dpi}");
        let fits_taken = |value: u64| {
            renderer.text_width(FONT_BODY, &group_digits(value))
                <= renderer.device_pixels(PARTY_TAKEN.1)
        };
        assert!(fits_taken(999_999), "{dpi}");
        let mixed = pane(vec![
            party_row("A", false, u64::MAX / 2, 0, None, 0),
            party_row("B", true, 1_234, 0, None, 0),
        ]);
        let only_big = pane(vec![
            party_row("A", false, 0, 0, None, 0),
            party_row("B", true, 1_234, 0, None, 0),
        ]);
        let mixed_renderer = draw(dpi, &mixed, false);
        let big_renderer = draw(dpi, &only_big, false);
        let row = |renderer: &Renderer| {
            let row_y = PARTY_ROW_TOP + PARTY_ROW_HEIGHT;
            block(
                renderer,
                renderer.device_pixels(PARTY_DAMAGE.0),
                renderer.device_pixels(row_y),
                renderer.device_pixels(PARTY_DAMAGE.0 + PARTY_DAMAGE.1),
                renderer.device_pixels(row_y + PARTY_ROW_HEIGHT),
            )
        };
        assert_ne!(row(&mixed_renderer), row(&big_renderer), "{dpi}");
    }
}

#[test]
fn your_row_is_marked_and_toggle_shows_state() {
    for dpi in DPIS {
        let sample = pane(sample_party());
        let renderer = draw(dpi, &sample, false);
        let at = |left: i32, top: i32| {
            pixel_at(
                &renderer,
                renderer.device_pixels(left),
                renderer.device_pixels(top),
            )
        };
        let you_y = PARTY_ROW_TOP + PARTY_ROW_HEIGHT;
        assert_eq!(
            at(PARTY_CARD2.0 + 8, you_y + PARTY_ROW_HEIGHT / 2),
            CARD_HIGHLIGHT
        );
        assert_eq!(
            at(PARTY_CARD2.0 + 8, PARTY_ROW_TOP + PARTY_ROW_HEIGHT / 2),
            CARD
        );
        let name_ink = block(
            &renderer,
            renderer.device_pixels(PARTY_NAME.0),
            renderer.device_pixels(you_y),
            renderer.device_pixels(PARTY_NAME.0 + PARTY_NAME.1),
            renderer.device_pixels(you_y + PARTY_ROW_HEIGHT),
        );
        assert!(name_ink.contains(&ACCENT), "{dpi}");
        let bar_y = you_y + PARTY_ROW_HEIGHT / 2 - 1;
        assert_eq!(at(PARTY_BAR.0 + 4, bar_y), ACCENT);
        assert_eq!(
            at(PARTY_BAR.0 + 4, PARTY_ROW_TOP + PARTY_ROW_HEIGHT / 2 - 1),
            EDGE
        );
        let (toggle_x, toggle_y, _, toggle_height) = PARTY_TOGGLE;
        assert_eq!(
            at(toggle_x + 4, toggle_y + toggle_height / 2),
            ACCENT,
            "on at {dpi}"
        );
        let off = draw(dpi, &PartyPane::default(), false);
        let at_off =
            |left: i32, top: i32| pixel_at(&off, off.device_pixels(left), off.device_pixels(top));
        assert_eq!(
            at_off(toggle_x, toggle_y + toggle_height / 2),
            EDGE,
            "off edge at {dpi}"
        );
        assert_eq!(
            at_off(toggle_x + 4, toggle_y + toggle_height / 2),
            BACKGROUND,
            "off fill at {dpi}"
        );
        let (button_x, button_y, button_width, button_height) = PARTY_CLOSE_BUTTON;
        assert_eq!(at_off(button_x, button_y + button_height / 2), EDGE);
        let vr = draw(dpi, &sample, true);
        let scaled = |value: i32| vr.device_pixels(value);
        assert!(
            block(
                &vr,
                scaled(toggle_x - 90),
                scaled(toggle_y),
                scaled(button_x + button_width),
                scaled(button_y + button_height)
            )
            .iter()
            .all(|&color| color == BACKGROUND)
        );
        let lost = PartyPane {
            link: Link::Retrying,
            ..sample
        };
        let lost_renderer = draw(dpi, &lost, false);
        let other = |renderer: &Renderer| {
            block(
                renderer,
                renderer.device_pixels(PARTY_DAMAGE.0),
                renderer.device_pixels(PARTY_ROW_TOP),
                renderer.device_pixels(PARTY_DAMAGE.0 + PARTY_DAMAGE.1),
                renderer.device_pixels(PARTY_ROW_TOP + PARTY_ROW_HEIGHT),
            )
        };
        assert_ne!(
            other(&renderer),
            other(&lost_renderer),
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
            .map(|pane| {
                let renderer = draw(dpi, pane, false);
                let scaled = |value: i32| renderer.device_pixels(value);
                assert_outside_cards_blank(&renderer, &format!("{pane:?} at {dpi}"));
                block(&renderer, 0, scaled(44), renderer.width, renderer.height)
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
        let scaled = |value: i32| renderer.device_pixels(value);
        let (card_x, card_y, card_width, card_height) = PARTY_CARD2;
        let bottom = block(
            &renderer,
            scaled(card_x + 12),
            scaled(card_y + card_height - 10),
            scaled(card_x + card_width - 12),
            scaled(card_y + card_height),
        );
        assert!(
            bottom.iter().all(|&color| color == CARD),
            "text reaches the card bottom at {dpi}"
        );
        let body = block(
            &renderer,
            scaled(card_x + 12),
            scaled(card_y + 30),
            scaled(card_x + card_width - 12),
            scaled(card_y + card_height - 10),
        );
        assert!(body.iter().any(|&color| is_ink(color)), "{dpi}");
    }
}

fn assert_settings_labels_fit(renderer: &Renderer, dpi: u32) {
    let label_width = renderer.device_pixels(SCALE_DOWN_HIT.0 - MARGIN - 20);
    for label in [
        "SIZE",
        "OPACITY",
        "STAT WINDOW",
        "AGGRO SOUND",
        "SOUND VOLUME",
        "OLD MUSIC",
        "MUSIC VOLUME",
        "MUSIC CACHE",
        "VR OVERLAY",
        "DISCORD STATUS",
        "SHARE FIGHT DATA",
        "LEADERBOARD",
        "BOARD KILLS",
    ] {
        assert!(
            renderer.text_width(FONT_LABEL, label) <= label_width,
            "{label} at {dpi}"
        );
    }
    for value in ["200%", "100%", "30 s"] {
        assert!(
            renderer.text_width(FONT_BOSS, value) <= renderer.device_pixels(SETTING_VALUE.1),
            "{value} at {dpi}"
        );
    }
    assert!(
        renderer.text_width(FONT_BOSS, "100%") <= renderer.device_pixels(VOLUME_VALUE.1),
        "volume 100% at {dpi}"
    );
    for word in ["On", "Off"] {
        assert!(
            renderer.text_width(FONT_LABEL, word) + renderer.device_pixels(16)
                <= renderer.device_pixels(SOUND_HIT.2)
        );
    }
    assert!(
        renderer.text_width(FONT_BODY, "999.9 MB") <= renderer.device_pixels(MUSIC_CACHE_SIZE.2),
        "cache size at {dpi}"
    );
    assert!(
        renderer.text_width(FONT_LABEL, "Clear") + renderer.device_pixels(12)
            <= renderer.device_pixels(MUSIC_CACHE_CLEAR_HIT.2),
        "clear button at {dpi}"
    );
    for word in ["Left", "Right"] {
        assert!(
            renderer.text_width(FONT_LABEL, word) + renderer.device_pixels(12)
                <= renderer.device_pixels(VR_HAND_HIT.2),
            "{word} at {dpi}"
        );
    }
    for word in ["Back", "Inside", "Old"] {
        assert!(
            renderer.text_width(FONT_LABEL, word) + renderer.device_pixels(12)
                <= renderer.device_pixels(VR_PLACE_HIT.2),
            "{word} at {dpi}"
        );
    }
}

#[test]
fn settings_rows_fit_their_labels() {
    let game_state = GameState::default();
    for dpi in DPIS {
        let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        assert_settings_labels_fit(&renderer, dpi);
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
                ..frame()
            },
        );
        let at = |left: i32, top: i32| {
            pixel_at(
                &renderer,
                renderer.device_pixels(left),
                renderer.device_pixels(top),
            )
        };
        let (sound_x, sound_y, _, sound_height) = Hit::Sound.bounds();
        assert_eq!(
            at(sound_x + 4, sound_y + sound_height / 2),
            ACCENT,
            "sound on at {dpi}"
        );
        let (discord_x, discord_y, _, discord_height) = Hit::Discord.bounds();
        assert_eq!(
            at(discord_x, discord_y + discord_height / 2),
            EDGE,
            "discord off at {dpi}"
        );
        assert_eq!(
            at(discord_x + 4, discord_y + discord_height / 2),
            CARD_HIGHLIGHT,
            "discord off at {dpi}"
        );
        let (card_x, card_y, card_width, card_height) = SETTINGS_CARD;
        assert_eq!(
            at(
                card_x + card_width / 2,
                card_y + BODY_OFFSET_Y + card_height - 2
            ),
            CARD_HIGHLIGHT
        );
        assert_eq!(
            BOARD_DELETE_HIT.1 + BOARD_DELETE_HIT.3 + 16,
            card_y + card_height
        );
        assert_eq!(SCALE_DOWN_HIT.1 - card_y, 16);
    }
}

#[test]
fn titlebar_buttons_are_evenly_spaced_and_outlined() {
    let game_state = GameState::default();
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
        let at = |left: i32, top: i32| {
            pixel_at(
                &renderer,
                renderer.device_pixels(left),
                renderer.device_pixels(top),
            )
        };
        let buttons = [
            PARTY_BUTTON,
            SETTINGS_BUTTON,
            PIN_BUTTON,
            LOG_BUTTON,
            CLOSE_BUTTON,
        ];
        for (button_x, button_y, _, button_height) in buttons {
            assert_eq!(
                at(button_x, button_y + button_height / 2),
                EDGE,
                "{button_x} at {dpi}"
            );
        }
        for pair in buttons.windows(2) {
            assert_eq!(pair[0].0 + pair[0].2 + 8, pair[1].0);
        }
    }
    let renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    let (party_x, party_y, party_width, party_height) = PARTY_HIT;
    assert_eq!(renderer.hit_test(party_x, party_y), Some(Hit::Party));
    assert_eq!(
        renderer.hit_test(party_x + party_width - 1, party_y + party_height - 1),
        Some(Hit::Party)
    );
}

#[test]
fn rank_line_keeps_its_descenders() {
    let inked = |renderer: &Renderer| -> Vec<Vec<u32>> {
        (0..renderer.height)
            .map(|row_y| block(renderer, 0, row_y, renderer.width, row_y + 1))
            .filter(|row| row.iter().any(|&color| color != BACKGROUND))
            .collect()
    };
    let mut has_old_clips = false;
    for dpi in DPIS {
        let renderer = Renderer::new(dpi, 200, 60);
        let of = "of 32 sharing";
        let middle_left = DT_LEFT | DT_VCENTER;
        let shot = |height: i32| {
            renderer.fill(0, 0, 200, 60, BACKGROUND);
            renderer.text_in_bounds(
                (0, 30 - height / 2, 200, height),
                FONT_BODY,
                TEXT,
                middle_left,
                of,
            );
            inked(&renderer)
        };
        let free = shot(60);
        assert_ne!(free.len(), 0);
        assert_eq!(shot(18), free, "{dpi}");
        has_old_clips |= shot(16) != free;
    }
    assert!(has_old_clips);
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
    let (_, _, card_width, _) = PARTY_CARD2;
    for dpi in DPIS {
        let renderer = Renderer::new(dpi, PARTY_WIDTH, PARTY_HEIGHT);
        for pane in &states {
            let message = pane.board_empty().unwrap();
            assert!(
                renderer.text_width(FONT_BODY, message) <= renderer.device_pixels(card_width - 24),
                "{message} at {dpi}"
            );
        }
    }
    let fight = |is_live: bool| PartyFight {
        name: "Ha'kli".to_string(),
        secs: 83,
        is_live,
        is_down: !is_live,
        ..PartyFight::default()
    };
    let mut pane = base(Link::Connected, true);
    assert_eq!(pane.board_head(), "BOSS DAMAGE");
    pane.fight = Some(fight(true));
    assert_eq!(pane.board_head(), "THIS FIGHT");
    pane.fight = Some(fight(false));
    assert_eq!(pane.board_head(), "LAST FIGHT");
    pane.rows = sample_party();
    assert_eq!(pane.board_empty(), None);
}

#[test]
fn page_label_fits_five_digit_counts() {
    for dpi in DPIS {
        let renderer = Renderer::new(dpi, PARTY_WIDTH, PARTY_HEIGHT);
        let need = renderer.unscale(renderer.text_width(FONT_TINY, "99999/99999"));
        assert!(need + 4 <= PARTY_PAGE.2, "{dpi}: {need}");
    }
}

#[test]
fn usage_question_fits_at_every_dpi() {
    for dpi in [96, 120, 144, 192] {
        let renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        let label_width =
            |font: usize, text: &str| renderer.unscale(renderer.text_width(font, text));
        let room = CONTENT_WIDTH - 24;
        for line in ASK_LINES {
            crate::console::say(format_args!(
                "{dpi} body {} of {room}: {line}",
                label_width(FONT_BODY, line)
            ));
            assert!(label_width(FONT_BODY, line) <= room, "{dpi}: {line}");
        }
        let title = label_width(FONT_BIG, "Share fight data?");
        let note = label_width(FONT_TINY, "You can change this in settings");
        let no = label_width(FONT_BODY, "No thanks");
        let yes = label_width(FONT_BODY, "Share");
        crate::console::say(format_args!(
            "{dpi} title {title} note {note} no {no} of {} yes {yes}",
            USAGE_NO_HIT.2
        ));
        assert!(title <= room && note <= room, "{dpi}");
        assert!(
            no + 16 <= USAGE_NO_HIT.2 && yes + 16 <= USAGE_YES_HIT.2,
            "{dpi}"
        );
    }
    let bottom = USAGE_YES_HIT.1 + USAGE_YES_HIT.3 + 10 + 20;
    assert!(bottom <= PROMPT_AREA.0 + PROMPT_AREA.1, "{bottom}");
    assert!(ASK_TOP >= PROMPT_AREA.0, "{ASK_TOP}");
    assert!(USAGE_YES_HIT.0 + USAGE_YES_HIT.2 < USAGE_NO_HIT.0);
}

#[test]
fn dead_tag_leaves_room_for_the_name() {
    for dpi in DPIS {
        let renderer = Renderer::new(dpi, PARTY_WIDTH, PARTY_HEIGHT);
        let tag = renderer.text_width(FONT_LABEL, "DEAD") + renderer.device_pixels(12);
        let room = renderer.device_pixels(PARTY_NAME.1) - tag - renderer.device_pixels(6);
        assert!(room >= renderer.device_pixels(55), "{dpi}");
    }
}
