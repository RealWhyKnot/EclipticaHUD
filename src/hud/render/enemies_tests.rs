use super::enemies::*;
use super::tests::{frame, pixel_at, png};
use super::theme::{AMBER, DIM, FONT_BOSS, FONT_LABEL};
use super::*;
use crate::discord::Link;
use crate::game::state::GameState;
use crate::hud::flags::Flag;
use std::fmt::Write as _;
use windows_sys::Win32::Foundation::SIZE;
use windows_sys::Win32::Graphics::Gdi::{DT_LEFT, GdiFlush};

const DPIS: [u32; 6] = [48, 72, 96, 120, 144, 192];
const CARD_TOP: i32 = 82;
const CARD_BOTTOM: i32 = 178;

fn line(seconds: u64, message: &str) -> String {
    format!(
        "2026.10.22 {:02}:{:02}:{:02} Debug      -  {message}",
        16 + seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

fn timestamp(seconds: u64) -> u64 {
    crate::game::event::split_line(&line(seconds, "x"))
        .unwrap()
        .timestamp
}

const CASES: [(&str, usize, Option<u64>); 4] = [
    ("0", 1, Some(296)),
    ("3", 3, None),
    ("999plus", 1000, None),
    ("clear", 1, Some(250)),
];

fn stage_game_state(spawns: usize, retire: Option<u64>) -> GameState {
    let mut game_state = GameState::default();
    let mut feed = |seconds: u64, message: &str| {
        game_state.feed(&line(seconds, message));
    };
    feed(0, "User Authenticated: Me (Alt) (usr_1)");
    feed(0, "[Behaviour] Joining wrld_1:1~hidden(usr_1)~region(use)");
    feed(
        1,
        "ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.2 as class: Blade",
    );
    feed(
        60,
        "ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.2",
    );
    feed(120, "Boss Kakarot dead, personal damage dealt: ");
    feed(125, "ECLIPTICA - now in intermission");
    for id in 0..20 {
        feed(126, &format!("Retiring Enemy POOL ID{id}"));
    }
    for _ in 0..3 {
        feed(129, "spawn token, False, 0");
    }
    feed(
        130,
        "ECLIPTICA - now in stage: Stage_CopiedCity on phase: 0.8 as class: Blade",
    );
    for slot in 0..spawns {
        feed(
            140 + crate::numeric::to_u64(slot) / 10,
            &format!("Initializing Enemy POOL ID{slot} as ENEMY ID 1"),
        );
    }
    if let Some(seconds) = retire {
        feed(seconds, "Retiring Enemy POOL ID0");
    }
    for seconds in 260..300 {
        feed(seconds, "Dealing 420 STRIKE damage");
    }
    game_state
}

fn stage_frame() -> Frame {
    Frame {
        now: timestamp(300),
        view_run: Some(0),
        view_group: None,
        group_pages: 2,
        flags: frame().flags.with(Flag::Discord, true),
        discord: Link::Connected,
        vr: crate::vr::VrStatus::On,
        ..frame()
    }
}

fn text_size(renderer: &Renderer, font: usize, text: &str) -> (i32, i32) {
    let buf: Vec<u16> = text.encode_utf16().collect();
    let mut size = SIZE { cx: 0, cy: 0 };
    // SAFETY: the DC and font belong to the live renderer, and the pointer and length describe `buf`.
    unsafe {
        SelectObject(renderer.device_context, renderer.fonts[font].cast());
        GetTextExtentPoint32W(
            renderer.device_context,
            buf.as_ptr(),
            crate::numeric::to_i32(buf.len()),
            &raw mut size,
        );
    }
    (size.cx, size.cy)
}

#[derive(Clone, Copy, Debug)]
struct Box2 {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

fn ink(renderer: &Renderer, slot: &Slot) -> (Box2, i32) {
    let (text_width, text_height) = text_size(renderer, slot.font, &slot.text);
    let (left, right) = (
        renderer.device_pixels(slot.left),
        renderer.device_pixels(slot.left + slot.width),
    );
    let (ink_left, ink_right) = if slot.flags & DT_RIGHT != 0 {
        (right - text_width, right)
    } else {
        (left, left + text_width)
    };
    let top = renderer.device_pixels(slot.top);
    let ink_top = if slot.flags & DT_VCENTER != 0 {
        top + (renderer.device_pixels(slot.height) - text_height) / 2
    } else {
        top
    };
    (
        Box2 {
            left: ink_left,
            top: ink_top,
            right: ink_right,
            bottom: ink_top + text_height,
        },
        right - left - text_width,
    )
}

fn gap(first: Box2, second: Box2) -> i32 {
    let gap_x = (second.left - first.right).max(first.left - second.right);
    let gap_y = (second.top - first.bottom).max(first.top - second.bottom);
    gap_x.max(gap_y)
}

const SHOWN: [Shown; 8] = [
    Shown {
        count: 0,
        is_clear: false,
    },
    Shown {
        count: 0,
        is_clear: true,
    },
    Shown {
        count: 1,
        is_clear: false,
    },
    Shown {
        count: 3,
        is_clear: false,
    },
    Shown {
        count: 20,
        is_clear: false,
    },
    Shown {
        count: 999,
        is_clear: false,
    },
    Shown {
        count: 1000,
        is_clear: false,
    },
    Shown {
        count: usize::MAX,
        is_clear: false,
    },
];

fn inputs() -> Vec<ClearingIn> {
    let mut cases = Vec::new();
    for secs in [0, 59, 3_599, 359_999, u64::from(u32::MAX)] {
        for tokens in [None, Some((0, 1)), Some((2, 3)), Some((999, 999))] {
            for enemies in SHOWN {
                cases.push(ClearingIn {
                    secs,
                    tokens,
                    enemies: Some(enemies),
                });
            }
        }
    }
    cases
}

struct Worst {
    edge: i32,
    pair: i32,
    slack: i32,
}

fn measure(renderer: &Renderer, clearing: &ClearingIn) -> Worst {
    let slots = clearing_slots(clearing);
    let (card_left, card_top, card_right, card_bottom) = (
        renderer.device_pixels(MARGIN),
        renderer.device_pixels(CARD_TOP),
        renderer.device_pixels(MARGIN + CONTENT_WIDTH),
        renderer.device_pixels(CARD_BOTTOM),
    );
    let pager_bottom = renderer.device_pixels(FIGHT_PREVIOUS_HIT.1 + FIGHT_PREVIOUS_HIT.3);
    let mut boxes = Vec::new();
    let mut worst = Worst {
        edge: i32::MAX,
        pair: i32::MAX,
        slack: i32::MAX,
    };
    for slot in &slots {
        let (bounds, slack) = ink(renderer, slot);
        worst.slack = worst.slack.min(slack);
        worst.edge = worst
            .edge
            .min(bounds.left - card_left)
            .min(card_right - bounds.right)
            .min(bounds.top - card_top)
            .min(card_bottom - bounds.bottom)
            .min(bounds.top - pager_bottom);
        boxes.push(bounds);
    }
    for first in 0..boxes.len() {
        for second in (first + 1).max(2)..boxes.len() {
            worst.pair = worst.pair.min(gap(boxes[first], boxes[second]));
        }
    }
    worst
}

#[test]
fn enemy_count_caps_at_999_plus() {
    assert_eq!(enemy_number(0), "0");
    assert_eq!(enemy_number(999), "999");
    assert_eq!(enemy_number(1000), "999+");
    assert_eq!(enemy_number(usize::MAX), "999+");
}

#[test]
fn enemy_count_reads_naturally() {
    let text_of = |count, is_clear| enemies_text(Shown { count, is_clear });
    assert_eq!(text_of(0, false), "0 enemies left");
    assert_eq!(text_of(1, false), "1 enemy left");
    assert_eq!(text_of(3, false), "3 enemies left");
    assert_eq!(text_of(1000, false), "999+ enemies left");
    assert_eq!(text_of(0, true), "all clear");
}

#[test]
fn enemy_counter_never_clips_or_overlaps() {
    for dpi in DPIS {
        let renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        let min_gap = renderer.device_pixels(2).max(1);
        for clearing in inputs() {
            let worst = measure(&renderer, &clearing);
            let context = format!(
                "dpi {dpi} secs {} {:?} {:?}",
                clearing.secs, clearing.tokens, clearing.enemies
            );
            assert!(
                worst.slack >= 0,
                "{context}: text wider than its slot by {}",
                -worst.slack
            );
            assert!(
                worst.edge >= 0,
                "{context}: {} px past the card edge",
                -worst.edge
            );
            assert!(
                worst.pair >= min_gap,
                "{context}: items {} px apart",
                worst.pair
            );
        }
    }
}

#[test]
fn enemy_counter_does_not_move_anything_else() {
    for clearing in inputs() {
        let base = clearing_slots(&ClearingIn {
            secs: clearing.secs,
            tokens: clearing.tokens,
            enemies: None,
        });
        let with = clearing_slots(&clearing);
        assert_eq!(with.len(), base.len() + 1);
        assert_eq!(with[..base.len()], base[..]);
    }
}

#[test]
fn without_enemies_the_card_matches_the_old_layout() {
    let clearing = ClearingIn {
        secs: 75,
        tokens: Some((1, 3)),
        enemies: None,
    };
    let got: Vec<_> = clearing_slots(&clearing)
        .into_iter()
        .map(|slot| {
            (
                slot.left,
                slot.top,
                slot.width,
                slot.height,
                slot.font,
                slot.color,
                slot.flags,
                slot.text,
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            (
                MARGIN + 12,
                114,
                CONTENT_WIDTH - 24,
                40,
                FONT_LABEL,
                DIM,
                DT_LEFT,
                "CLEARING".to_string()
            ),
            (
                MARGIN + 12,
                128,
                CONTENT_WIDTH - 24,
                40,
                FONT_BOSS,
                AMBER,
                DT_LEFT,
                "1m 15s".to_string()
            ),
            (
                MARGIN + 12,
                128,
                CONTENT_WIDTH - 24,
                22,
                FONT_TINY,
                DIM,
                DT_RIGHT | DT_VCENTER,
                "1/3 tokens".to_string()
            ),
        ]
    );
}

#[test]
fn enemy_counter_hides_outside_clearing() {
    let clearing = ClearingIn {
        secs: 10,
        tokens: None,
        enemies: None,
    };
    assert_eq!(clearing_slots(&clearing).len(), 2);
}

#[test]
fn live_state_reaches_the_card() {
    let at = timestamp(300);
    let shown = |case: usize| {
        let (_, spawns, retire) = CASES[case];
        enemies_shown(&stage_game_state(spawns, retire), at)
    };
    assert_eq!(
        shown(0),
        Some(Shown {
            count: 0,
            is_clear: false
        })
    );
    assert_eq!(
        shown(1),
        Some(Shown {
            count: 3,
            is_clear: false
        })
    );
    assert_eq!(shown(2).map(|result| result.count), Some(1000));
    assert_eq!(
        shown(3),
        Some(Shown {
            count: 0,
            is_clear: true
        })
    );
}

fn output_directory() -> std::path::PathBuf {
    let directory = std::env::var("EHUD_ENEMIES_OUT").map_or_else(
        |_| std::env::temp_dir().join("ehud-enemies").join("final"),
        std::path::PathBuf::from,
    );
    std::fs::create_dir_all(&directory).unwrap();
    directory
}

fn save_png(renderer: &Renderer, path: &std::path::Path) {
    // SAFETY: GdiFlush takes no arguments and only waits for pending drawing.
    unsafe { GdiFlush() };
    let (width, height) = (
        renderer.width.cast_unsigned(),
        renderer.height.cast_unsigned(),
    );
    let mut rgb = Vec::with_capacity(crate::numeric::to_usize(width * height * 3));
    for row in 0..height.cast_signed() {
        for column in 0..width.cast_signed() {
            let color = pixel_at(renderer, column, row);
            rgb.extend_from_slice(&[
                crate::numeric::to_u8(color & 0xff),
                crate::numeric::to_u8((color >> 8) & 0xff),
                crate::numeric::to_u8((color >> 16) & 0xff),
            ]);
        }
    }
    std::fs::write(path, png(width, height, &rgb)).unwrap();
}

#[test]
#[ignore = "writes images for review"]
fn write_enemy_counter_images() {
    let directory = output_directory();
    let mut boxes = String::new();
    for dpi in [48u32, 192] {
        let scale = format!("scale{:.1}", crate::numeric::to_f32(dpi) / 96.0);
        for (name, spawns, retire) in CASES {
            let game_state = stage_game_state(spawns, retire);
            let frame = stage_frame();
            let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
            renderer.draw_main(&game_state, &frame);
            save_png(&renderer, &directory.join(format!("A_{name}_{scale}.png")));
            let clearing = ClearingIn {
                secs: game_state.stage_secs(frame.now),
                tokens: game_state.tokens_shown(),
                enemies: enemies_shown(&game_state, frame.now),
            };
            let slots = clearing_slots(&clearing);
            let (bounds, _) = ink(&renderer, slots.last().unwrap());
            let offset_y = renderer.device_pixels(BODY_OFFSET_Y);
            let _ = writeln!(
                boxes,
                "A_{name}_{scale} {} {} {} {}",
                bounds.left,
                bounds.top + offset_y,
                bounds.right,
                bounds.bottom + offset_y
            );
        }
    }
    std::fs::write(directory.join("counter_boxes.txt"), boxes).unwrap();
}

#[test]
#[ignore = "prints numbers for review"]
fn print_enemy_layout_numbers() {
    let probe = |count: usize, is_clear: bool, secs: u64, tokens: Option<(u32, u32)>| ClearingIn {
        secs,
        tokens,
        enemies: Some(Shown { count, is_clear }),
    };
    for dpi in DPIS {
        let renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        for (tag, clearing) in [
            ("0", probe(0, false, 75, Some((1, 3)))),
            ("3", probe(3, false, 75, Some((1, 3)))),
            ("999+", probe(1000, false, 75, Some((1, 3)))),
            ("clear", probe(0, true, 75, Some((1, 3)))),
            (
                "worst",
                probe(usize::MAX, false, u64::from(u32::MAX), Some((999, 999))),
            ),
        ] {
            let worst = measure(&renderer, &clearing);
            let items: Vec<String> = clearing_slots(&clearing)
                .iter()
                .map(|slot| {
                    let (bounds, _) = ink(&renderer, slot);
                    format!(
                        "'{}' x{}..{} y{}..{}",
                        slot.text, bounds.left, bounds.right, bounds.top, bounds.bottom
                    )
                })
                .collect();
            crate::console::say(format_args!(
                "dpi {dpi:3} {tag:5} edge {:3}px pair {:3}px slack {:4}px | {}",
                worst.edge,
                worst.pair,
                worst.slack,
                items.join(" ; ")
            ));
        }
    }
}
