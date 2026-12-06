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
