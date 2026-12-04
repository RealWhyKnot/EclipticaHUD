use super::format::{compact, group_digits};
use super::layout::*;
use super::party_panel::ordinal;
use super::tests::{Stress, frame, pane, party_row, sample_party, stress_party};
use super::theme::*;
use super::*;
use crate::game::state::GameState;
use crate::hud::flags::Flag;
use crate::relay::Link;
use windows_sys::Win32::Graphics::Gdi::*;

mod board;
mod states;

const DPIS: [u32; 4] = [96, 120, 144, 192];

fn pixel_at(renderer: &Renderer, pixel_x: i32, pixel_y: i32) -> u32 {
    let bytes =
        // SAFETY: `bits` points at the DIB section's width * height * 4 bytes, which live as long as the renderer.
        unsafe { std::slice::from_raw_parts(renderer.bits, crate::numeric::to_usize(renderer.width * renderer.height * 4)) };
    let index = crate::numeric::to_usize((pixel_y * renderer.width + pixel_x) * 4);
    rgb(
        u32::from(bytes[index + 2]),
        u32::from(bytes[index + 1]),
        u32::from(bytes[index]),
    )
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

fn draw(dpi: u32, pane: &PartyPane, is_vr: bool) -> Renderer {
    let mut renderer = Renderer::new(dpi, PARTY_WIDTH, PARTY_HEIGHT);
    renderer.draw_party(&PartyView {
        pane,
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
    let shown_pane = PartyPane {
        is_enabled: is_on,
        link,
        ..pane(sample_party())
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
    let (width, lines) = renderer.tip_lines(&tip, PARTY_WIDTH);
    assert!(width <= PARTY_WIDTH - 16, "{hit:?} at {dpi}");
    if !matches!(hit, PartyHit::Row(_)) {
        assert!(lines.len() <= 2, "{hit:?} at {dpi}");
    }
    for line in &lines {
        assert!(
            renderer.text_width(FONT_TINY, line) + renderer.device_pixels(TIP_INSET)
                <= renderer.device_pixels(width),
            "{line}"
        );
    }
}

fn is_ink(color: u32) -> bool {
    color != BACKGROUND && color != CARD && color != CARD_HIGHLIGHT
}

fn assert_outside_cards_blank(renderer: &Renderer, what: &str) {
    let scaled = |value: i32| renderer.device_pixels(value);
    let (_, first_card_y, _, first_card_height) = PARTY_CARD1;
    let (_, second_card_y, _, second_card_height) = PARTY_CARD2;
    for pixel_y in scaled(44)..renderer.height {
        for pixel_x in (0..scaled(MARGIN)).chain(scaled(PARTY_WIDTH - MARGIN)..renderer.width) {
            assert_eq!(
                pixel_at(renderer, pixel_x, pixel_y),
                BACKGROUND,
                "{what}: margin at {pixel_x},{pixel_y}"
            );
        }
    }
    for pixel_y in (scaled(first_card_y + first_card_height)..scaled(second_card_y))
        .chain(scaled(second_card_y + second_card_height)..scaled(PARTY_COPY_HIT.1))
        .chain(scaled(PARTY_COPY_HIT.1 + PARTY_COPY_HIT.3)..renderer.height)
    {
        for pixel_x in 0..renderer.width {
            assert_eq!(
                pixel_at(renderer, pixel_x, pixel_y),
                BACKGROUND,
                "{what}: between cards at {pixel_x},{pixel_y}"
            );
        }
    }
}
