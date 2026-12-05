use super::css_hex;
use super::engine::escape_html;
use super::format::compact;
use super::frame::{DamageMode, PartyPane, PartyView};
use super::hit::PartyHit;
use super::icons::{ICON_CLOSE, ICON_NEXT, ICON_PREV};
use super::layout::PARTY_ROW_HEIGHT;
#[cfg(test)]
use super::layout::PARTY_ROWS;
use super::party_board::{BoardLook, NumberFormat, append_party_row};
use super::theme::{AMBER, DANGER, DIM, GOOD, mix};
use crate::game::event::{format_clock, format_date};
use crate::game::state::Life;
use crate::hud::summary::format_row_tooltip;
use crate::relay::Link;
use crate::relay::party::PartyRow;
use std::borrow::Cow;
use std::fmt::Write as _;

pub(crate) type BoardRow<'row> = (usize, &'row PartyRow);

const OFF_LINES: [&str; 3] = [
    "While a boss fight is on, the HUD sends the server how much damage you've dealt and taken, at most once a second.",
    "Players in this instance who turn sharing on see those numbers beside your VRChat name, and you see theirs. Late joiners also see your run's stages and bosses but don't keep them.",
    "The server keeps all of it in memory only and drops yours when your run ends or you disconnect.",
];

pub(super) fn dead_look(life: Life) -> Option<(u32, &'static str)> {
    match life {
        Life::Down => Some((AMBER, "DEAD \u{b7} CAN REVIVE")),
        Life::Out => Some((DANGER, "DEAD \u{b7} NO REVIVE")),
        Life::Alive | Life::OneLeft => None,
    }
}

pub(super) fn ordinal(number: usize) -> String {
    let suffix = match (number % 10, number % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{number}{suffix}")
}

fn clock(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

pub(super) fn visible_rows(logical_height: i32) -> usize {
    crate::numeric::to_usize(((logical_height - 184) / (PARTY_ROW_HEIGHT + 1)).clamp(4, 32))
}

impl PartyPane {
    pub(crate) fn board_head(&self) -> &'static str {
        if self.saved.is_some() {
            return "SAVED FIGHT";
        }
        match &self.fight {
            Some(fight) if fight.is_live => "THIS FIGHT",
            Some(_) => "LAST FIGHT",
            None => "BOSS DAMAGE",
        }
    }

    pub(crate) fn board_empty(&self) -> Option<&'static str> {
        if !self.rows.is_empty() {
            return None;
        }
        Some(match (self.is_ready, self.link) {
            (false, _) => "Nothing to show outside Ecliptica",
            (true, Link::Retrying) => "Can't reach the server. The HUD keeps trying.",
            (true, Link::Full) => "Sharing is full here. The HUD keeps trying.",
            (true, Link::Taken) => "Another HUD is sharing as you. Trying again soon.",
            (true, Link::Off | Link::Connecting) => "Connecting to the server",
            (true, Link::Connected) => "Damage shows up here once a boss fight starts",
        })
    }

    pub(crate) fn saved_when(&self) -> Option<String> {
        self.saved.map(|at| {
            let clock_text = format_clock(at);
            let short_clock = clock_text.get(..5).unwrap_or(&clock_text);
            format!("{}, {short_clock}", format_date(at))
        })
    }

    pub(crate) fn page_label(&self) -> String {
        let total = self.pages + 1;
        format!("{}/{}", total - self.page.min(self.pages), total)
    }

    #[cfg(test)]
    pub(crate) fn tip(&self, hit: PartyHit) -> Cow<'static, str> {
        self.tip_for(hit, PARTY_ROWS)
    }

    pub(crate) fn tip_for(&self, hit: PartyHit, max_rows: usize) -> Cow<'static, str> {
        match (hit, self.is_enabled, self.is_ready, self.link) {
            (PartyHit::Status, true, true, Link::Full) => {
                Cow::Borrowed("Too many players are sharing in this instance right now")
            }
            (PartyHit::Status, true, true, Link::Taken) => Cow::Borrowed(
                "Your VRChat account is sharing here from another HUD; close that one",
            ),
            (PartyHit::Mode, _, _, _) if self.is_boss_mode() => {
                Cow::Borrowed("Showing boss-only damage; click for total fight damage")
            }
            (PartyHit::Mode, _, _, _) => {
                Cow::Borrowed("Showing total fight damage; click for boss-only damage")
            }
            (PartyHit::Row(slot), _, _, _) => {
                let total_damage: u64 = self.rows.iter().map(|row| row.damage).sum();
                match self.board_for(max_rows).into_iter().nth(slot) {
                    Some((_, row)) => {
                        Cow::Owned(format_row_tooltip(row, total_damage, self.is_boss_mode()))
                    }
                    None => Cow::Borrowed(PartyHit::Board.tip(self.is_enabled)),
                }
            }
            _ => Cow::Borrowed(hit.tip(self.is_enabled)),
        }
    }

    pub(crate) fn status(&self) -> (&'static str, u32) {
        match (self.is_enabled, self.is_ready, self.link) {
            (false, _, _) => ("off", DIM),
            (true, false, _) => ("waiting for Ecliptica", DIM),
            (true, true, Link::Connected) => ("connected", GOOD),
            (true, true, Link::Off | Link::Connecting) => ("connecting", AMBER),
            (true, true, Link::Retrying) => ("can't reach the server", DANGER),
            (true, true, Link::Full) => ("sharing is full", DANGER),
            (true, true, Link::Taken) => ("already sharing", DANGER),
        }
    }

    pub(crate) fn board_for(&self, max_rows: usize) -> Vec<BoardRow<'_>> {
        let limit = max_rows.max(1);
        let ordered = self.ordered_rows();
        let mut out: Vec<BoardRow<'_>> = ordered.iter().copied().enumerate().take(limit).collect();
        if let Some(index) = ordered
            .iter()
            .position(|row| row.is_local_player)
            .filter(|&index| index >= limit)
        {
            out.truncate(limit - 1);
            out.push((index, ordered[index]));
        }
        out
    }

    #[cfg(test)]
    pub(crate) fn board(&self) -> Vec<BoardRow<'_>> {
        self.board_for(PARTY_ROWS)
    }

    pub(super) fn gap_line(&self) -> Option<String> {
        let ordered = self.ordered_rows();
        let index = ordered.iter().position(|row| row.is_local_player)?;
        let me = ordered[index];
        let (other, ahead) = match index {
            0 => (ordered.get(1).copied()?, true),
            _ => (ordered[index - 1], false),
        };
        let metric = |row: &PartyRow| {
            if self.is_boss_mode() {
                row.boss_strike.saturating_add(row.boss_non_strike)
            } else {
                row.damage
            }
        };
        let gap = metric(me).abs_diff(metric(other));
        Some(match (gap, ahead) {
            (0, _) => format!("tied with {}", other.name),
            (_, true) => format!("{} ahead of {}", compact(gap), other.name),
            (_, false) => format!("{} behind {}", compact(gap), other.name),
        })
    }

    fn fight_title(&self) -> String {
        match &self.fight {
            Some(fight) if fight.is_live => {
                format!("{}   {}", fight.name.to_uppercase(), clock(fight.secs))
            }
            Some(fight) if fight.is_down => {
                format!("{} DOWN   {}", fight.name.to_uppercase(), clock(fight.secs))
            }
            Some(fight) => format!("{}   {}", fight.name.to_uppercase(), clock(fight.secs)),
            None => String::new(),
        }
    }
}

fn status_dot_class(color: u32) -> &'static str {
    if color == GOOD {
        "dot-good"
    } else if color == AMBER {
        "dot-amber"
    } else if color == DANGER {
        "dot-danger"
    } else {
        "dot-dim"
    }
}

pub(super) fn render_party_html(
    view: &PartyView<'_>,
    logical_width: i32,
    logical_height: i32,
) -> String {
    let mut out = String::with_capacity(4096);
    out.push_str("<div class=\"hud-shell\">");
    append_titlebar(&mut out, view);
    out.push_str("<div class=\"hud-body\">");
    append_summary_card(&mut out, view.pane);
    append_board_card(&mut out, view.pane, logical_width, logical_height);
    out.push_str("</div>");
    append_footer(&mut out, view);
    out.push_str(
        "<div class=\"resize-grip desktop-only\" aria-hidden=\"true\"><svg viewBox=\"0 0 10 10\" width=\"10\" height=\"10\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.2\" stroke-linecap=\"round\"><path d=\"M9 4L4 9M9 7.5L7.5 9\"/></svg></div></div>",
    );
    out
}

fn append_titlebar(out: &mut String, view: &PartyView<'_>) {
    let toggle_class = view
        .control(PartyHit::Toggle, view.pane.is_enabled)
        .class_name();
    let close_class = view.control(PartyHit::Close, false).class_name();
    let word = if view.pane.is_enabled { "On" } else { "Off" };
    let _ = write!(
        out,
        "<div class=\"titlebar\"><div class=\"titlebar-title\">SHARED DAMAGE</div><div class=\"titlebar-actions desktop-only\"><span class=\"t-tiny ink-dim\">sharing</span><div id=\"hit-party-toggle\" data-hit=\"party-toggle\" class=\"btn btn-md {toggle_class}\" style=\"min-width:56px;\" aria-label=\"Toggle damage sharing\">{word}</div><div id=\"hit-party-close\" data-hit=\"party-close\" class=\"btn btn-icon {close_class}\" aria-label=\"Close shared damage\">{ICON_CLOSE}</div></div></div>"
    );
}

fn append_summary_card(out: &mut String, pane: &PartyPane) {
    out.push_str("<div class=\"card party-summary\" style=\"padding:6px var(--card-pad-x);gap:2px;\"><div class=\"party-summary-head\"><div class=\"t-label ink-dim ellipsis\">");
    let title = pane.fight_title();
    escape_html(&title, out);
    out.push_str(
        "</div><div id=\"hit-party-status\" data-hit=\"party-status\" class=\"status-pill t-tiny ink-dim\" style=\"flex-shrink:0;\">",
    );
    if let Some(when) = pane.saved_when() {
        escape_html(&when, out);
    } else {
        let (word, color) = pane.status();
        let dot_class = status_dot_class(color);
        let _ = write!(
            out,
            "<span class=\"dot {dot_class}\"></span><span>{word}</span>"
        );
    }
    out.push_str("</div></div>");

    match (
        pane.is_enabled || pane.saved.is_some(),
        pane.local_player_index(),
    ) {
        (true, Some(place)) => {
            let rank = ordinal(place + 1);
            let sharing_of = format!("of {} sharing", pane.rows.len());
            let gap = pane
                .gap_line()
                .unwrap_or_else(|| "no one else here has sent damage yet".to_string());
            let _ = write!(
                out,
                "<div id=\"hit-party-rank\" data-hit=\"party-rank\" class=\"party-rank-row\" style=\"min-height:34px;\"><div class=\"t-hero ink-text\">{rank}</div><div style=\"display:flex;flex-direction:column;min-width:0;flex:1;\"><div class=\"t-body ink-text ellipsis\">{sharing_of}</div><div class=\"t-tiny ink-dim ellipsis\">"
            );
            escape_html(&gap, out);
            out.push_str("</div></div></div>");
        }
        (is_active, _) => {
            let (head, sub) = if is_active {
                if pane.is_ready {
                    (
                        "Waiting for a boss fight",
                        "Your place shows here once you deal boss damage",
                    )
                } else {
                    ("Not in Ecliptica", "Sharing starts when you join the world")
                }
            } else {
                (
                    "Sharing is off",
                    "Turn it on above to compare boss damage with others here",
                )
            };
            let _ = write!(
                out,
                "<div id=\"hit-party-rank\" data-hit=\"party-rank\" style=\"display:flex;flex-direction:column;justify-content:center;min-height:34px;\"><div class=\"t-body ink-text ellipsis\">{head}</div><div class=\"t-tiny ink-dim ellipsis\">{sub}</div></div>"
            );
        }
    }
    out.push_str("</div>");
}

fn append_board_card(out: &mut String, pane: &PartyPane, logical_width: i32, logical_height: i32) {
    out.push_str(
        "<div id=\"hit-party-board\" data-hit=\"party-board\" class=\"card party-board\" style=\"padding:6px 6px;gap:2px;\">",
    );
    if !pane.is_enabled && pane.saved.is_none() {
        out.push_str(
            "<div class=\"t-label ink-dim\" style=\"padding:0 6px;\">WHAT GETS SHARED</div><div class=\"party-off\" style=\"padding:4px 6px 0 6px;\">",
        );
        for line in OFF_LINES {
            out.push_str("<p>");
            escape_html(line, out);
            out.push_str("</p>");
        }
        out.push_str("</div></div>");
        return;
    }

    if let Some(message) = pane.board_empty() {
        let head = pane.board_head();
        let _ = write!(
            out,
            "<div class=\"t-label ink-dim\" style=\"padding:0 6px;\">{head}</div><div class=\"t-body ink-dim\" style=\"flex:1;display:flex;align-items:center;justify-content:center;text-align:center;padding:0 12px;\">"
        );
        escape_html(message, out);
        out.push_str("</div></div>");
        return;
    }

    let total = pane.rows.len();
    let count = if pane.present_count >= total {
        format!("{total} of {} here sharing", pane.present_count)
    } else {
        format!("{total} sharing")
    };
    let is_boss = pane.is_boss_mode();
    let head = pane.board_head();
    let damage_head = if is_boss { "BOSS" } else { "DEALT" };
    let taken_head_color = css_hex(mix(DIM, DANGER, 0.5));
    let _ = write!(
        out,
        "<div class=\"party-board-head\"><div style=\"grid-column:1 / 4;display:flex;align-items:center;gap:8px;min-width:0;\"><span class=\"t-label ink-dim\" style=\"flex-shrink:0;\">{head}</span><span class=\"t-tiny ink-dim ellipsis\">{count}</span></div><span class=\"t-label ink-dim\" style=\"text-align:right;\">{damage_head}</span><span class=\"t-label\" style=\"text-align:right;color:{taken_head_color};\">TAKEN</span></div>"
    );

    let max_rows = visible_rows(logical_height);
    let board = pane.board_for(max_rows);
    let look = compute_board_look(pane, &board, logical_width);

    out.push_str("<div class=\"party-rows\">");
    for (slot, (index, row)) in board.into_iter().enumerate() {
        append_party_row(out, row, slot, index, look);
    }
    out.push_str("</div></div>");
}

fn compute_board_look(pane: &PartyPane, board: &[BoardRow<'_>], logical_width: i32) -> BoardLook {
    let is_boss = pane.is_boss_mode();
    let metric = |row: &PartyRow| {
        if is_boss {
            row.boss_strike.saturating_add(row.boss_non_strike)
        } else {
            row.damage
        }
    };
    let leader = board.first().map_or(1, |(_, row)| metric(row).max(1));
    let (max_full_damage, max_full_taken) = if logical_width <= 340 {
        (999_999_u64, 99_999_u64)
    } else if logical_width >= 540 {
        (99_999_999_u64, 9_999_999_u64)
    } else {
        (9_999_999_u64, 999_999_u64)
    };
    let damage_format = if board.iter().all(|(_, row)| metric(row) <= max_full_damage) {
        NumberFormat::Full
    } else {
        NumberFormat::Compact
    };
    let taken_format = if board.iter().all(|(_, row)| row.taken <= max_full_taken) {
        NumberFormat::Full
    } else {
        NumberFormat::Compact
    };
    BoardLook {
        leader,
        damage_format,
        taken_format,
        is_stale: pane.link != Link::Connected && pane.saved.is_none(),
        is_narrow: logical_width <= 340,
        mode: if is_boss {
            DamageMode::Boss
        } else {
            DamageMode::Total
        },
    }
}

fn append_footer(out: &mut String, view: &PartyView<'_>) {
    let pane = view.pane;
    out.push_str("<div class=\"party-footer\">");

    out.push_str("<div style=\"justify-self:start;\">");
    if pane.has_boss_totals() {
        let is_boss = pane.is_boss_mode();
        let is_hovered = view.hover == Some(PartyHit::Mode);
        let is_pressed = view.pressed == Some(PartyHit::Mode);
        let switch_style = if is_hovered {
            " style=\"background:var(--hover);\""
        } else {
            ""
        };
        let active_style = if is_hovered && !is_pressed {
            " style=\"background:var(--accent-hover);\""
        } else {
            ""
        };
        let inactive_style = if is_hovered {
            " style=\"color:var(--text);\""
        } else {
            ""
        };
        let (boss_class, boss_style, total_class, total_style) = if is_boss {
            (" active", active_style, "", inactive_style)
        } else {
            ("", inactive_style, " active", active_style)
        };
        let _ = write!(
            out,
            "<div id=\"hit-party-mode\" data-hit=\"party-mode\" class=\"party-mode-switch desktop-only\"{switch_style} aria-label=\"Switch damage mode\"><span class=\"party-mode-opt{boss_class}\"{boss_style}>Boss</span><span class=\"party-mode-opt{total_class}\"{total_style}>Total</span></div>"
        );
    }
    out.push_str("</div>");

    out.push_str("<div class=\"party-pager\">");
    if pane.pages > 0 {
        let older_class = view
            .control_if(PartyHit::Older, pane.page < pane.pages)
            .class_name();
        let newer_class = view.control_if(PartyHit::Newer, pane.page > 0).class_name();
        let page_label = pane.page_label();
        let _ = write!(
            out,
            "<div id=\"hit-party-older\" data-hit=\"party-older\" class=\"btn btn-sm party-pager-btn {older_class}\" aria-label=\"Earlier shared fight\">{ICON_PREV}</div><span class=\"t-tiny ink-dim num party-page-label\">{page_label}</span><div id=\"hit-party-newer\" data-hit=\"party-newer\" class=\"btn btn-sm party-pager-btn {newer_class}\" aria-label=\"Later shared fight\">{ICON_NEXT}</div>"
        );
    }
    out.push_str("</div>");

    out.push_str("<div style=\"justify-self:end;\">");
    if !pane.rows.is_empty() {
        if view.is_copied {
            out.push_str(
                "<div id=\"hit-party-copy\" data-hit=\"party-copy\" class=\"btn btn-sm ctrl-good desktop-only party-copy-btn\" aria-label=\"Fight summary copied\">Copied</div>",
            );
        } else {
            let copy_class = view.control(PartyHit::Copy, false).class_name();
            let _ = write!(
                out,
                "<div id=\"hit-party-copy\" data-hit=\"party-copy\" class=\"btn btn-sm {copy_class} desktop-only party-copy-btn\" aria-label=\"Copy fight summary\">Copy</div>"
            );
        }
    }
    out.push_str("</div></div>");
}
