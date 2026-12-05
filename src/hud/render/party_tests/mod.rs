use super::layout::*;
use super::party_panel::ordinal;
use super::tests::{Stress, frame, pane, party_row, sample_party, stress_party};
use super::theme::*;
use super::*;
use crate::game::state::GameState;
use crate::hud::flags::Flag;
use crate::relay::Link;

mod board;
mod states;

const DPIS: [u32; 4] = [96, 120, 144, 192];

#[derive(Clone, Copy, Debug)]
struct Rect {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

impl Rect {
    fn right(self) -> f32 {
        self.left + self.width
    }

    fn bottom(self) -> f32 {
        self.top + self.height
    }

    fn contains(self, inner: Self) -> bool {
        inner.left >= self.left - 0.5
            && inner.top >= self.top - 0.5
            && inner.right() <= self.right() + 0.5
            && inner.bottom() <= self.bottom() + 0.5
    }

    fn contains_x(self, inner: Self) -> bool {
        inner.left >= self.left - 0.5 && inner.right() <= self.right() + 0.5
    }

    fn overlaps(self, other: Self) -> bool {
        self.left < other.right() - 0.5
            && other.left < self.right() - 0.5
            && self.top < other.bottom() - 0.5
            && other.top < self.bottom() - 0.5
    }
}

fn pixel_at(renderer: &Renderer, pixel_x: i32, pixel_y: i32) -> u32 {
    renderer.pixel_at(pixel_x, pixel_y)
}

fn block(renderer: &Renderer, left: i32, top: i32, right: i32, bottom: i32) -> Vec<u32> {
    let mut out = Vec::new();
    for pixel_y in top..bottom {
        for pixel_x in left..right {
            out.push(pixel_at(renderer, pixel_x, pixel_y));
        }
    }
    out
}

fn block_rect(renderer: &Renderer, rect: (i32, i32, i32, i32)) -> Vec<u32> {
    let (left, top, width, height) = rect;
    block(renderer, left, top, left + width, top + height)
}

fn node_rect(renderer: &Renderer, node_id: pageframe_dom::NodeId) -> Option<Rect> {
    let rect = renderer.doc().get_client_bounding_rect(node_id)?;
    Some(Rect {
        left: crate::numeric::to_f32(rect.x),
        top: crate::numeric::to_f32(rect.y),
        width: crate::numeric::to_f32(rect.width),
        height: crate::numeric::to_f32(rect.height),
    })
}

fn rect_of_id(renderer: &Renderer, element_id: &str) -> Rect {
    let (left, top, width, height) = renderer
        .element_rect_logical(element_id)
        .unwrap_or_else(|| panic!("missing element #{element_id}"));
    Rect {
        left,
        top,
        width,
        height,
    }
}

fn hit_rect_px(renderer: &Renderer, hit_attr: &str) -> Option<(i32, i32, i32, i32)> {
    renderer.element_rect_px(&format!("hit-{hit_attr}"))
}

fn hit_center_px(renderer: &Renderer, hit_attr: &str) -> Option<(i32, i32)> {
    let (left, top, width, height) = hit_rect_px(renderer, hit_attr)?;
    if width <= 0 || height <= 0 {
        return None;
    }
    Some((left + width / 2, top + height / 2))
}

fn hit_rect_logical(renderer: &Renderer, hit_attr: &str) -> Rect {
    rect_of_id(renderer, &format!("hit-{hit_attr}"))
}

fn query_node(renderer: &Renderer, selector: &str) -> pageframe_dom::NodeId {
    renderer
        .doc()
        .query_selector(selector)
        .unwrap_or_else(|err| panic!("invalid selector {selector}: {err:?}"))
        .unwrap_or_else(|| panic!("no match for {selector}"))
}

fn query_nodes(renderer: &Renderer, selector: &str) -> Vec<pageframe_dom::NodeId> {
    renderer
        .doc()
        .query_selector_all(selector)
        .unwrap_or_else(|err| panic!("invalid selector {selector}: {err:?}"))
        .into_iter()
        .collect()
}

fn query_rect(renderer: &Renderer, selector: &str) -> Rect {
    let node_id = query_node(renderer, selector);
    node_rect(renderer, node_id).unwrap_or_else(|| panic!("no rect for {selector}"))
}

fn query_rects(renderer: &Renderer, selector: &str) -> Vec<Rect> {
    query_nodes(renderer, selector)
        .into_iter()
        .filter_map(|node_id| node_rect(renderer, node_id))
        .collect()
}

fn child_rects(renderer: &Renderer, parent_id: pageframe_dom::NodeId) -> Vec<Rect> {
    let Some(node) = renderer.doc().get_node(parent_id) else {
        return Vec::new();
    };
    node.children
        .iter()
        .filter_map(|&child_id| node_rect(renderer, child_id))
        .collect()
}

fn viewport_rect(renderer: &Renderer) -> Rect {
    Rect {
        left: 0.0,
        top: 0.0,
        width: crate::numeric::to_f32(renderer.logical_width()),
        height: crate::numeric::to_f32(renderer.logical_height()),
    }
}

fn draw(dpi: u32, party_pane: &PartyPane, is_vr: bool) -> Renderer {
    let mut renderer = Renderer::new(dpi, PARTY_WIDTH, PARTY_HEIGHT);
    renderer.draw_party(&PartyView {
        pane: party_pane,
        hover: None,
        pressed: None,
        tip: None,
        is_vr,
        is_copied: false,
    });
    renderer
}

fn luminance(color: u32) -> f64 {
    let channel = |value: u32| {
        let linear = f64::from(value) / 255.0;
        if linear <= 0.03928 {
            linear / 12.92
        } else {
            ((linear + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(color & 0xff)
        + 0.7152 * channel((color >> 8) & 0xff)
        + 0.0722 * channel((color >> 16) & 0xff)
}

fn contrast(first: u32, second: u32) -> f64 {
    let (first, second) = (luminance(first), luminance(second));
    (first.max(second) + 0.05) / (first.min(second) + 0.05)
}

fn ranked(count: usize, you: Option<usize>) -> PartyPane {
    pane(
        (0..count)
            .map(|index| {
                party_row(
                    &format!("P{index}"),
                    Some(index) == you,
                    1000 - crate::numeric::to_u64(index),
                    10 * crate::numeric::to_u64(index),
                    None,
                    0,
                )
            })
            .collect(),
    )
}

fn tip_inside(dpi: u32, hit: PartyHit, is_on: bool, link: Link) {
    let mut rows = sample_party();
    rows[0].boss_strike = 400_000;
    let shown_pane = PartyPane {
        is_enabled: is_on,
        link,
        pages: 1,
        ..pane(rows)
    };
    let tip = shown_pane.tip(hit);
    assert!(!tip.is_empty(), "{tip}");
    assert!(!tip.contains(['\u{2014}', '\u{2013}']), "{tip}");
    if !matches!(hit, PartyHit::Row(_)) {
        assert!(tip.chars().count() <= 70, "{tip}");
    }
    let mut renderer = Renderer::new(dpi, PARTY_WIDTH, PARTY_HEIGHT);
    renderer.draw_party(&PartyView {
        pane: &shown_pane,
        hover: Some(hit),
        pressed: None,
        tip: Some(hit),
        is_vr: false,
        is_copied: false,
    });
    if !is_on && matches!(hit, PartyHit::Row(_)) {
        return;
    }
    let tip_node = renderer
        .doc()
        .get_element_by_id("hud-tip-box")
        .unwrap_or_else(|| panic!("missing #hud-tip-box for {hit:?} at {dpi}"));
    let tip_rect = node_rect(&renderer, tip_node)
        .unwrap_or_else(|| panic!("missing rect for #hud-tip-box ({hit:?}) at {dpi}"));
    let viewport = viewport_rect(&renderer);
    assert!(
        tip_rect.width > 0.0 && tip_rect.height > 0.0,
        "empty tooltip rect {tip_rect:?} for {hit:?} at {dpi}"
    );
    assert!(
        viewport.contains(tip_rect),
        "tooltip {tip_rect:?} outside viewport {viewport:?} for {hit:?} at {dpi}"
    );
    assert!(
        tip_rect.width <= crate::numeric::to_f32(PARTY_WIDTH - 16) + 0.5,
        "tooltip too wide ({}) for {hit:?} at {dpi}",
        tip_rect.width
    );
}

fn is_ink(color: u32) -> bool {
    color != BACKGROUND && color != CARD && color != CARD_HIGHLIGHT
}

fn assert_outside_cards_blank(renderer: &Renderer, what: &str) {
    let summary = query_rect(renderer, ".party-summary");
    let board = query_rect(renderer, ".party-board");
    let footer = query_rect(renderer, ".party-footer");
    let viewport = viewport_rect(renderer);
    assert!(viewport.contains(summary), "{what}: summary {summary:?}");
    assert!(viewport.contains(board), "{what}: board {board:?}");
    assert!(viewport.contains(footer), "{what}: footer {footer:?}");
    assert!(
        summary.bottom() <= board.top + 0.5,
        "{what}: summary overlaps board"
    );
    assert!(
        board.bottom() <= footer.top + 0.5,
        "{what}: board overlaps footer"
    );
    let border_inset = renderer.device_pixels(2);
    let grip_left = renderer.width - renderer.device_pixels(14);
    let grip_top = renderer.height - renderer.device_pixels(14);
    let left_margin = renderer.device_pixels(MARGIN - 1).max(border_inset);
    let right_start = renderer.device_pixels(PARTY_WIDTH - MARGIN + 1);
    let right_end = (renderer.width - border_inset).max(right_start);
    let body_top = renderer.device_pixels(40);
    let body_bottom = (renderer.height - border_inset).max(body_top);
    for pixel_y in body_top..body_bottom {
        for pixel_x in (border_inset..left_margin).chain(right_start..right_end) {
            if pixel_x >= grip_left && pixel_y >= grip_top {
                continue;
            }
            assert_eq!(
                pixel_at(renderer, pixel_x, pixel_y),
                BACKGROUND,
                "{what}: margin at {pixel_x},{pixel_y}"
            );
        }
    }
}
