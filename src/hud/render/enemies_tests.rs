use super::enemies::*;
use super::tests::{frame, png};
use super::theme::{AMBER, DIM, FONT_BOSS, FONT_LABEL, FONT_TINY};
use super::*;
use crate::discord::Link;
use crate::game::state::GameState;
use crate::hud::flags::Flag;
use std::fmt::Write as _;
use windows_sys::Win32::Graphics::Gdi::{DT_LEFT, DT_RIGHT, DT_VCENTER};

const DPIS: [u32; 6] = [96, 120, 144, 168, 192, 240];
const SIZES: [(i32, i32); 3] = [(300, 480), (360, 640), (600, 700)];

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

#[derive(Clone, Copy, Debug)]
struct RectF {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl RectF {
    fn from_bounding(rect: pageframe_dom::BoundingRect) -> Self {
        let left = crate::numeric::to_f32(rect.x);
        let top = crate::numeric::to_f32(rect.y);
        let width = crate::numeric::to_f32(rect.width);
        let height = crate::numeric::to_f32(rect.height);
        Self {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    fn width(self) -> f32 {
        self.right - self.left
    }

    fn height(self) -> f32 {
        self.bottom - self.top
    }
}

fn rects_overlap(first: RectF, second: RectF) -> bool {
    first.left < second.right - 0.5
        && second.left < first.right - 0.5
        && first.top < second.bottom - 0.5
        && second.top < first.bottom - 0.5
}

fn clearing_dom_rects(renderer: &Renderer) -> (RectF, Vec<RectF>) {
    let doc = renderer.doc();
    let card_id = doc
        .query_selector(".boss-card")
        .unwrap()
        .expect("boss-card exists");
    let card = RectF::from_bounding(
        doc.get_client_bounding_rect(card_id)
            .expect("boss-card rect exists"),
    );
    let mut items = Vec::new();
    for selector in [".boss-sub-row > span", ".boss-clearing-row > span"] {
        for node_id in doc.query_selector_all(selector).unwrap() {
            let rect = RectF::from_bounding(
                doc.get_client_bounding_rect(node_id)
                    .expect("clearing item rect exists"),
            );
            items.push(rect);
        }
    }
    (card, items)
}

fn assert_clearing_layout_clean(renderer: &Renderer, context: &str) {
    let (card, items) = clearing_dom_rects(renderer);
    assert!(
        items.len() >= 4,
        "{context}: expected 4 clearing items, got {}",
        items.len()
    );
    for (index, item) in items.iter().enumerate() {
        assert!(
            item.width() > 0.0 && item.height() > 0.0,
            "{context}: item {index} has zero bounds {item:?}"
        );
        assert!(
            item.left >= card.left - 0.5
                && item.top >= card.top - 0.5
                && item.right <= card.right + 0.5
                && item.bottom <= card.bottom + 0.5,
            "{context}: item {index} {item:?} escapes boss-card {card:?}"
        );
    }
    for first in 0..items.len() {
        for second in (first + 1)..items.len() {
            assert!(
                !rects_overlap(items[first], items[second]),
                "{context}: items {first} ({:?}) and {second} ({:?}) overlap",
                items[first],
                items[second]
            );
        }
    }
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
    let base_frame = stage_frame();
    let states: Vec<(&str, GameState)> = CASES
        .iter()
        .map(|&(name, spawns, retire)| (name, stage_game_state(spawns, retire)))
        .collect();
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    for dpi in DPIS {
        renderer.resize(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        for (name, game_state) in &states {
            renderer.draw_main(game_state, &base_frame);
            assert_clearing_layout_clean(&renderer, &format!("dpi={dpi} case={name} 360x640"));
        }
    }
    for (width, height) in SIZES {
        for dpi in [96u32, 192] {
            renderer.resize(dpi, width, height);
            for (name, game_state) in &states {
                renderer.draw_main(game_state, &base_frame);
                assert_clearing_layout_clean(
                    &renderer,
                    &format!("dpi={dpi} size={width}x{height} case={name}"),
                );
            }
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
    let (width, height) = (
        renderer.width.cast_unsigned(),
        renderer.height.cast_unsigned(),
    );
    let pixels = renderer.bgra_bytes();
    let mut rgb = Vec::with_capacity(crate::numeric::to_usize(width * height * 3));
    for pixel in pixels.as_chunks::<4>().0 {
        rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
    }
    std::fs::write(path, png(width, height, &rgb)).unwrap();
}

#[test]
#[ignore = "writes images for review"]
fn write_enemy_counter_images() {
    let directory = output_directory();
    let mut boxes = String::new();
    let base_frame = stage_frame();
    for dpi in [96u32, 192] {
        let scale = format!("scale{:.1}", crate::numeric::to_f32(dpi) / 96.0);
        for (name, spawns, retire) in CASES {
            let game_state = stage_game_state(spawns, retire);
            let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
            renderer.draw_main(&game_state, &base_frame);
            save_png(&renderer, &directory.join(format!("A_{name}_{scale}.png")));
            let (_, items) = clearing_dom_rects(&renderer);
            if let Some(counter) = items.get(1) {
                let _ = writeln!(
                    boxes,
                    "A_{name}_{scale} {:.1} {:.1} {:.1} {:.1}",
                    counter.left, counter.top, counter.right, counter.bottom
                );
            }
        }
    }
    std::fs::write(directory.join("counter_boxes.txt"), boxes).unwrap();
}

#[test]
#[ignore = "prints numbers for review"]
fn print_enemy_layout_numbers() {
    let base_frame = stage_frame();
    let mut renderer = Renderer::new(96, LOGICAL_WIDTH, LOGICAL_HEIGHT);
    for dpi in DPIS {
        renderer.resize(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
        for (tag, spawns, retire) in CASES {
            let game_state = stage_game_state(spawns, retire);
            renderer.draw_main(&game_state, &base_frame);
            let (card, items) = clearing_dom_rects(&renderer);
            crate::console::say(format_args!(
                "dpi {dpi:3} {tag:7} card={card:?} items={items:?}"
            ));
        }
    }
}
