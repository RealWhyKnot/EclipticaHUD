use std::fmt::Write as _;

use super::engine::escape_html;
use super::format::{format_count, format_duration};
use crate::game::state::GameState;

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

pub(super) struct ClearingIn {
    pub secs: u64,
    pub tokens: Option<(u32, u32)>,
    pub enemies: Option<Shown>,
}

fn tone_class(shown: Shown) -> &'static str {
    if shown.is_clear {
        "ink-good"
    } else if shown.count == 0 {
        "ink-dim"
    } else {
        "ink-text"
    }
}

pub(super) fn write_clearing_html(out: &mut String, clearing: &ClearingIn) {
    out.push_str("<div class=\"boss-sub-row\"><span class=\"t-label ink-dim\">CLEARING</span>");
    if let Some(enemies) = clearing.enemies {
        let color_class = tone_class(enemies);
        let text = enemies_text(enemies);
        let _ = write!(out, "<span class=\"t-tiny {color_class} num\">");
        escape_html(&text, out);
        out.push_str("</span>");
    }
    out.push_str("</div><div class=\"boss-clearing-row\">");
    let duration = format_duration(clearing.secs);
    let _ = write!(
        out,
        "<span class=\"t-boss ink-amber num\">{duration}</span>"
    );
    if let Some((got, total)) = clearing.tokens {
        let total_text = format_count(crate::numeric::to_usize(total), "token", "tokens");
        let _ = write!(
            out,
            "<span class=\"t-tiny ink-dim num\">{got}/{total_text}</span>"
        );
    }
    out.push_str("</div>");
}

#[cfg(test)]
pub(super) const PAD: i32 = 12;

#[cfg(test)]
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

#[cfg(test)]
fn tone(shown: Shown) -> u32 {
    use super::theme::{DIM, GOOD, TEXT};
    if shown.is_clear {
        GOOD
    } else if shown.count == 0 {
        DIM
    } else {
        TEXT
    }
}

#[cfg(test)]
pub(super) fn clearing_slots(clearing: &ClearingIn) -> Vec<Slot> {
    use super::layout::{CONTENT_WIDTH, MARGIN};
    use super::theme::{AMBER, DIM, FONT_BOSS, FONT_LABEL, FONT_TINY};
    use windows_sys::Win32::Graphics::Gdi::{DT_LEFT, DT_RIGHT, DT_VCENTER};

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
