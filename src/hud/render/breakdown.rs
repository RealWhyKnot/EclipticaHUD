use std::fmt::Write as _;

use super::engine::escape_html;
use super::format::{compact, group_digits};
use crate::game::run::Tally;
use crate::game::source::is_generic_attacker;

pub(super) fn format_strike_line(
    prefix: &str,
    strike: u64,
    non_strike: u64,
    is_compact: bool,
) -> String {
    let format_number = |value: u64| {
        if is_compact {
            compact(value)
        } else {
            group_digits(value)
        }
    };
    let total = strike.saturating_add(non_strike);
    if total > 0 {
        let percent = (u128::from(strike) * 100 + u128::from(total) / 2) / u128::from(total);
        format!(
            "{prefix}  {} strike ({percent}%) + {} other",
            format_number(strike),
            format_number(non_strike)
        )
    } else {
        format!(
            "{prefix}  {} strike + {} other",
            format_number(strike),
            format_number(non_strike)
        )
    }
}

pub(super) fn write_strike_breakdown_html(
    out: &mut String,
    hit_name: &str,
    prefix: &str,
    strike: u64,
    non_strike: u64,
    is_narrow: bool,
) {
    let full = format_strike_line(prefix, strike, non_strike, false);
    let char_limit = if is_narrow { 32 } else { 44 };
    let line = if full.chars().count() <= char_limit {
        full
    } else {
        format_strike_line(prefix, strike, non_strike, true)
    };
    let _ = write!(
        out,
        "<div id=\"hit-{hit_name}\" data-hit=\"{hit_name}\" class=\"strike-row\"><div class=\"strike-text\" style=\"white-space:pre;\">"
    );
    escape_html(&line, out);
    out.push_str("</div>");
    let total = strike.saturating_add(non_strike);
    if total > 0 {
        let pct = (crate::numeric::to_f32(strike) / crate::numeric::to_f32(total) * 100.0)
            .clamp(0.0, 100.0);
        let _ = write!(
            out,
            "<div class=\"strike-bar\"><div class=\"strike-bar-fill\" style=\"width:{pct:.1}%;\"></div></div>"
        );
    }
    out.push_str("</div>");
}

pub(super) fn write_attack_breakdown_html(
    out: &mut String,
    tallies: &[Tally],
    note: Option<&str>,
    empty: &str,
    max_rows: usize,
    is_narrow: bool,
) {
    out.push_str(
        "<div id=\"hit-info-top-attacks\" data-hit=\"info-top-attacks\" class=\"attack-section\"><div class=\"attack-head\"><span class=\"t-label ink-dim\">TOP ATTACKS</span>",
    );
    if let Some(note_text) = note {
        out.push_str("<span class=\"t-tiny ink-dim num\">");
        escape_html(note_text, out);
        out.push_str("</span>");
    }
    out.push_str("</div>");
    if tallies.is_empty() {
        out.push_str(
            "<div class=\"attack-list\" style=\"justify-content:center;align-items:center;\"><span class=\"t-body ink-dim\">",
        );
        escape_html(empty, out);
        out.push_str("</span></div></div>");
        return;
    }
    let mut attacks: Vec<&Tally> = tallies.iter().collect();
    attacks.sort_by_key(|tally| std::cmp::Reverse(tally.total));
    attacks.truncate(max_rows.max(1));
    let Some(first) = attacks.first() else {
        out.push_str("</div>");
        return;
    };
    let peak = crate::numeric::to_f32(first.total.max(1));
    let compact_limit = if is_narrow { 1_000_000 } else { 10_000_000 };
    let is_full = attacks.iter().all(|tally| tally.total < compact_limit);
    out.push_str("<div class=\"attack-list\">");
    for tally in &attacks {
        let pct = (crate::numeric::to_f32(tally.total) / peak * 100.0).clamp(0.0, 100.0);
        let number = if is_full {
            group_digits(tally.total)
        } else {
            compact(tally.total)
        };
        out.push_str(
            "<div class=\"attack-row\"><span class=\"attack-name\" style=\"white-space:pre;\">",
        );
        if is_generic_attacker(&tally.who) {
            escape_html(&tally.attack, out);
        } else {
            escape_html(&tally.who, out);
            out.push_str("  ");
            escape_html(&tally.attack, out);
        }
        let hits = tally.hits;
        let _ = write!(
            out,
            "</span><span class=\"attack-hits\">x{hits}</span><div class=\"attack-bar\"><div class=\"attack-bar-fill\" style=\"width:{pct:.1}%;\"></div></div><span class=\"attack-dmg\">{number}</span></div>"
        );
    }
    out.push_str("</div></div>");
}
