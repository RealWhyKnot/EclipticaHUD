use super::Renderer;
use super::format::{format_count, format_duration};
use super::layout::{CONTENT_WIDTH, MARGIN};
use super::theme::{AMBER, DIM, FONT_BOSS, FONT_LABEL, FONT_TINY, GOOD, TEXT};
use crate::game::state::GameState;
use windows_sys::Win32::Graphics::Gdi::{DT_LEFT, DT_RIGHT, DT_VCENTER};

pub(super) const ENEMY_LIMIT: usize = 999;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Shown {
    pub count: usize,
    pub is_clear: bool,
}

pub(super) fn enemies_shown(game_state: &GameState, now: u64) -> Option<Shown> {
    let count = game_state.enemies_left()?;
    Some(Shown {
        count,
        is_clear: count == 0 && game_state.is_clear_settled(now),
    })
}

pub(super) fn enemy_number(count: usize) -> String {
    if count > ENEMY_LIMIT {
        format!("{ENEMY_LIMIT}+")
    } else {
        count.to_string()
    }
}

pub(super) fn enemies_text(shown: Shown) -> String {
    if shown.is_clear {
        return "all clear".to_string();
    }
    let unit = if shown.count == 1 {
        "enemy left"
    } else {
        "enemies left"
    };
    format!("{} {unit}", enemy_number(shown.count))
}

pub(super) const PAD: i32 = 12;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Slot {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub font: usize,
    pub color: u32,
    pub flags: u32,
    pub text: String,
}

pub(super) struct ClearingIn {
    pub secs: u64,
    pub tokens: Option<(u32, u32)>,
    pub enemies: Option<Shown>,
}

fn tone(shown: Shown) -> u32 {
    if shown.is_clear {
        GOOD
    } else if shown.count == 0 {
        DIM
    } else {
        TEXT
    }
}

pub(super) fn clearing_slots(clearing: &ClearingIn) -> Vec<Slot> {
    let (left, width) = (MARGIN + PAD, CONTENT_WIDTH - 2 * PAD);
    let slot = |top, height, font, color, flags, text: String| Slot {
        left,
        top,
        width,
        height,
        font,
        color,
        flags,
        text,
    };
    let right = DT_RIGHT | DT_VCENTER;
    let mut out = vec![
        slot(114, 40, FONT_LABEL, DIM, DT_LEFT, "CLEARING".into()),
        slot(
            128,
            40,
            FONT_BOSS,
            AMBER,
            DT_LEFT,
            format_duration(clearing.secs),
        ),
    ];
    if let Some((got, total)) = clearing.tokens {
        let text = format!(
            "{got}/{}",
            format_count(crate::numeric::to_usize(total), "token", "tokens")
        );
        out.push(slot(128, 22, FONT_TINY, DIM, right, text));
    }
    if let Some(enemies) = clearing.enemies {
        out.push(slot(
            114,
            16,
            FONT_TINY,
            tone(enemies),
            right,
            enemies_text(enemies),
        ));
    }
    out
}

impl Renderer {
    pub(super) fn draw_clearing(&self, clearing: &ClearingIn) {
        for slot in clearing_slots(clearing) {
            self.text_in_bounds(
                (slot.left, slot.top, slot.width, slot.height),
                slot.font,
                slot.color,
                slot.flags,
                &slot.text,
            );
        }
    }
}
