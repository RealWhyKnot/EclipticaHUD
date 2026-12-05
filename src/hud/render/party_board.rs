use super::css_hex;
use super::engine::escape_html;
use super::format::{compact, group_digits};
use super::frame::DamageMode;
use super::hit::PartyHit;
use super::party_panel::dead_look;
use super::theme::{AMBER, CARD, CARD_HIGHLIGHT, DANGER, DIM, EDGE, TEXT, mix};
use crate::game::names::class_short;
use crate::game::state::Life;
use crate::relay::party::PartyRow;
use crate::relay::proto::FLAG_SPECTATING;
use std::fmt::Write as _;

const DASH: &str = "-";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NumberFormat {
    Full,
    Compact,
}

#[derive(Clone, Copy)]
pub(super) struct BoardLook {
    pub(super) leader: u64,
    pub(super) damage_format: NumberFormat,
    pub(super) taken_format: NumberFormat,
    pub(super) is_stale: bool,
    pub(super) is_narrow: bool,
    pub(super) mode: DamageMode,
}

pub(super) fn append_party_row(
    out: &mut String,
    row: &PartyRow,
    slot: usize,
    index: usize,
    look: BoardLook,
) {
    let base = if row.is_local_player {
        CARD_HIGHLIGHT
    } else {
        CARD
    };
    let dead = dead_look(Life::from_wire(row.life));
    let attr = PartyHit::Row(slot).attr_name();
    let row_class = match dead {
        Some((tone, _)) if tone == DANGER => "party-row is-out",
        Some(_) => "party-row is-down",
        None if row.is_local_player => "party-row is-me",
        None => "party-row",
    };
    let row_style = if let Some((tone, _)) = dead
        && row.is_local_player
    {
        format!(" style=\"background:{};\"", css_hex(mix(base, tone, 0.22)))
    } else {
        String::new()
    };

    let rank = index + 1;
    let _ = write!(
        out,
        "<div id=\"hit-{attr}\" data-hit=\"{attr}\" class=\"{row_class}\"{row_style}><span class=\"t-tiny ink-dim num\" style=\"text-align:right;\">{rank}</span>"
    );

    append_row_name(out, row, dead, base, look);
    append_row_numbers(out, row, look);
    out.push_str("</div>");
}

fn append_row_name(
    out: &mut String,
    row: &PartyRow,
    dead: Option<(u32, &str)>,
    base: u32,
    look: BoardLook,
) {
    out.push_str("<div class=\"party-name-cell\">");
    if let Some((tone, _)) = dead {
        if tone == DANGER {
            let fill = css_hex(mix(base, DANGER, 0.7));
            let _ = write!(
                out,
                "<span class=\"party-badge\" style=\"background:{fill};color:var(--text);\">DEAD</span>"
            );
        } else {
            out.push_str(
                "<span class=\"party-badge\" style=\"border:1px solid var(--amber);color:var(--amber);\">DEAD</span>",
            );
        }
    }

    let name_class = if row.is_local_player {
        "ink-accent"
    } else if look.is_stale {
        "ink-dim"
    } else {
        "ink-text"
    };
    let _ = write!(
        out,
        "<span class=\"ellipsis {name_class}\" style=\"flex:1;\">"
    );
    escape_html(&row.name, out);
    out.push_str("</span>");

    let show_secondary_badge = !(look.is_narrow && dead.is_some());
    if show_secondary_badge {
        if row.flags & FLAG_SPECTATING != 0 {
            let fill = css_hex(mix(base, AMBER, 0.18));
            let ink = css_hex(mix(AMBER, DIM, 0.15));
            let _ = write!(
                out,
                "<span class=\"party-badge\" style=\"background:{fill};color:{ink};\">SPEC</span>"
            );
        } else if let Some(short) = class_short(row.class_id) {
            let fill = css_hex(mix(base, EDGE, 0.16));
            let _ = write!(
                out,
                "<span class=\"party-badge\" style=\"background:{fill};color:var(--dim);\">{short}</span>"
            );
        }
    }
    out.push_str("</div>");
}

fn append_row_numbers(out: &mut String, row: &PartyRow, look: BoardLook) {
    let (shown_damage, is_missing_boss) = match look.mode {
        DamageMode::Total => (row.damage, false),
        DamageMode::Boss => {
            let boss = row.boss_strike.saturating_add(row.boss_non_strike);
            (boss, boss == 0)
        }
    };
    let fraction = if is_missing_boss {
        0.0
    } else {
        (crate::numeric::to_f32(shown_damage) / crate::numeric::to_f32(look.leader.max(1)))
            .clamp(0.0, 1.0)
    };
    let bar_pct = fraction * 100.0;

    out.push_str("<div class=\"party-bar-track\">");
    if bar_pct > 0.0 {
        if row.is_local_player {
            let _ = write!(
                out,
                "<div class=\"party-bar-fill is-me\" style=\"width:{bar_pct:.1}%;\"></div>"
            );
        } else if look.is_stale {
            let stale_fill = css_hex(mix(EDGE, CARD, 0.5));
            let _ = write!(
                out,
                "<div class=\"party-bar-fill\" style=\"width:{bar_pct:.1}%;background:{stale_fill};\"></div>"
            );
        } else {
            let _ = write!(
                out,
                "<div class=\"party-bar-fill\" style=\"width:{bar_pct:.1}%;\"></div>"
            );
        }
    }
    out.push_str("</div>");

    let is_dimmed = look.is_stale && !row.is_local_player;
    let (damage_text, damage_class) = if is_missing_boss {
        (DASH.to_string(), "ink-dim")
    } else {
        let formatted = match look.damage_format {
            NumberFormat::Full => group_digits(shown_damage),
            NumberFormat::Compact => compact(shown_damage),
        };
        let ink_class = if is_dimmed { "ink-dim" } else { "ink-text" };
        (formatted, ink_class)
    };
    let _ = write!(
        out,
        "<span class=\"num {damage_class}\" style=\"text-align:right;\">{damage_text}</span>"
    );

    let taken_text = match look.taken_format {
        NumberFormat::Full => group_digits(row.taken),
        NumberFormat::Compact => compact(row.taken),
    };
    if is_dimmed {
        let _ = write!(
            out,
            "<span class=\"num ink-dim\" style=\"text-align:right;\">{taken_text}</span>"
        );
    } else {
        let taken_color = css_hex(mix(TEXT, DANGER, 0.6));
        let _ = write!(
            out,
            "<span class=\"num\" style=\"text-align:right;color:{taken_color};\">{taken_text}</span>"
        );
    }
}
