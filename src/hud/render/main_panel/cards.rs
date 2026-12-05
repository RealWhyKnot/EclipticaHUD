use std::fmt::Write as _;

use super::super::breakdown::{write_attack_breakdown_html, write_strike_breakdown_html};
use super::super::css_hex;
use super::super::engine::escape_html;
use super::super::format::{format_ago, format_duration, format_run_deaths, group_digits};
use super::super::frame::Frame;
use super::super::graph::GraphTone;
use super::super::hit::Hit;
use super::super::icons::ICON_TABLE;
use super::super::theme::{CARD, DANGER, ease_out_cubic, mix};
use super::boss::write_card_graph_html;
use super::{
    CardLayout, DASH, Live, LiveTaken, MISSED_FROM, average_hit, format_animated_stat,
    format_rate_number, format_stat_number, live_kind, or_dash, or_none,
};
use crate::game::names::boss_name;
use crate::game::run::{FightGroup, Run, Tally, merge_tallies};
use crate::game::source::describe_source;
use crate::game::state::GameState;
use crate::hud::flags::Flag;

fn write_stat_row(out: &mut String, stats: &[(&str, &str, &str, &str); 3]) {
    out.push_str("<div class=\"stat-row\">");
    for &(hit_name, label, value, color_class) in stats {
        let _ = write!(
            out,
            "<div id=\"hit-{hit_name}\" data-hit=\"{hit_name}\" class=\"stat-cell\"><span class=\"stat-label\">"
        );
        escape_html(label, out);
        let _ = write!(out, "</span><span class=\"stat-val {color_class}\">");
        escape_html(value, out);
        out.push_str("</span></div>");
    }
    out.push_str("</div>");
}

fn write_dealt_head(out: &mut String, frame: &Frame, stats: &[(&str, &str, &str, &str); 3]) {
    out.push_str("<div class=\"card-head-row\">");
    write_stat_row(out, stats);
    write_stages_button_html(out, frame);
    out.push_str("</div>");
}

fn write_small_stat_row(out: &mut String, stats: &[Option<(&str, &str, &str)>; 3]) {
    out.push_str("<div class=\"stat-row\">");
    for entry in stats {
        match entry {
            Some((hit_name, label, value)) => {
                let _ = write!(
                    out,
                    "<div id=\"hit-{hit_name}\" data-hit=\"{hit_name}\" class=\"stat-cell\"><span class=\"stat-label\">{label}</span><span class=\"stat-val-sm\">"
                );
                escape_html(value, out);
                out.push_str("</span></div>");
            }
            None => out.push_str("<div class=\"stat-cell\"></div>"),
        }
    }
    out.push_str("</div>");
}

fn write_stages_button_html(out: &mut String, frame: &Frame) {
    if frame.flags.has(Flag::StagesButton) && !frame.flags.has(Flag::SettingsOpen) {
        let stages_class = frame
            .control(Hit::Stages)
            .lit(frame.flags.has(Flag::Stages))
            .class_name();
        let _ = write!(
            out,
            "<div id=\"hit-stages\" data-hit=\"stages\" class=\"btn btn-sm {stages_class}\" style=\"width:26px;padding:0;\" aria-label=\"Toggle stage splits\">{ICON_TABLE}</div>"
        );
    }
}

pub(super) fn write_dealt_card_html(
    out: &mut String,
    frame: &Frame,
    game_state: &GameState,
    history: Option<&FightGroup>,
    layout: CardLayout,
) {
    out.push_str("<div class=\"card dealt-card\">");
    if frame.is_live() {
        write_dealt_live_html(out, frame, game_state, history, layout);
    } else if let Some(group) = history.filter(|group| group.is_missed) {
        let duration = format_duration(group.duration(frame.now));
        write_dealt_head(
            out,
            frame,
            &[
                ("info-dealt-0", "DMG", DASH, "ink-dim"),
                ("info-dealt-1", "DPS", DASH, "ink-dim"),
                ("info-dealt-2", "TIME", &duration, "ink-amber"),
            ],
        );
        let is_grow = layout.is_graph_grow();
        write_card_graph_html(
            out,
            frame,
            game_state,
            Some(group),
            GraphTone::Amber,
            is_grow,
        );
        let _ = write!(
            out,
            "<div id=\"hit-info-last-kill\" data-hit=\"info-last-kill\" class=\"t-body ink-dim\">{MISSED_FROM}</div>"
        );
    } else if let Some(group) = history {
        write_dealt_group_html(out, frame, game_state, group, layout);
    } else if let Some(run) = frame.view_run.and_then(|index| game_state.runs.get(index)) {
        write_dealt_run_html(out, frame, run, layout);
    } else {
        out.push_str("<div class=\"card-head-row\"><span class=\"t-body ink-dim\">no data</span>");
        write_stages_button_html(out, frame);
        out.push_str("</div>");
    }
    out.push_str("</div>");
}

fn write_dealt_live_html(
    out: &mut String,
    frame: &Frame,
    game_state: &GameState,
    history: Option<&FightGroup>,
    layout: CardLayout,
) {
    let now = frame.now;
    let is_narrow = layout.is_narrow();
    let kind = live_kind(frame, game_state);
    let window = format!("DPS {}s", frame.window);
    let (first_label, first_value, second_label, second_value, third_label, third_value) =
        match kind {
            Live::PreBoss => (
                window.as_str(),
                or_dash(frame, format_animated_stat(frame.dps_shown, is_narrow)),
                "STAGE DPS",
                format_stat_number(game_state.stage_dps(now), is_narrow),
                "STAGE DMG",
                format_stat_number(game_state.stage_stats.damage, is_narrow),
            ),
            Live::Inter(run) => {
                let active = run.active_secs(now).max(1);
                (
                    "RUN DPS",
                    format_stat_number(run.damage() / active, is_narrow),
                    "RUN DMG",
                    format_stat_number(run.damage(), is_narrow),
                    "BOSSES",
                    format!("{}/{}", run.kills(), run.fights.len()),
                )
            }
            Live::Fight => (
                window.as_str(),
                format_animated_stat(frame.dps_shown, is_narrow),
                "FIGHT DPS",
                format_animated_stat(frame.fight_dps_shown, is_narrow),
                "FIGHT DMG",
                format_stat_number(game_state.fight_damage, is_narrow),
            ),
            Live::Idle => (
                window.as_str(),
                or_dash(frame, format_animated_stat(frame.dps_shown, is_narrow)),
                "FIGHT DPS",
                DASH.to_string(),
                "FIGHT DMG",
                DASH.to_string(),
            ),
        };
    write_dealt_head(
        out,
        frame,
        &[
            ("info-dealt-0", first_label, &first_value, "ink-amber"),
            ("info-dealt-1", second_label, &second_value, "ink-amber"),
            ("info-dealt-2", third_label, &third_value, "ink-amber"),
        ],
    );
    let is_grow = layout.is_graph_grow();
    write_card_graph_html(out, frame, game_state, history, GraphTone::Amber, is_grow);
    write_dealt_live_footer_html(out, frame, game_state, matches!(kind, Live::Fight), layout);
}

fn write_dealt_live_footer_html(
    out: &mut String,
    frame: &Frame,
    game_state: &GameState,
    is_fight: bool,
    layout: CardLayout,
) {
    let is_narrow = layout.is_narrow();
    let (live_strike, live_other) = if frame.fight_strike > 0 || frame.fight_non_strike > 0 {
        (frame.fight_strike, frame.fight_non_strike)
    } else {
        (game_state.fight_strike, game_state.fight_non_strike)
    };
    if !frame.is_empty() && is_fight && (live_strike > 0 || live_other > 0) {
        write_strike_breakdown_html(
            out,
            "info-last-kill",
            "live",
            live_strike,
            live_other,
            is_narrow,
        );
    } else if let Some((boss, strike, other)) =
        game_state.last_kill_total().filter(|_| !frame.is_empty())
    {
        let prefix = format!("last kill  {}", boss_name(&boss));
        write_strike_breakdown_html(out, "info-last-kill", &prefix, strike, other, is_narrow);
    } else if !frame.is_empty() && (frame.fight_strike > 0 || frame.fight_non_strike > 0) {
        let strike = frame.fight_strike;
        let other = frame.fight_non_strike;
        write_strike_breakdown_html(out, "info-last-kill", "wipe", strike, other, is_narrow);
    } else {
        out.push_str(
            "<div id=\"hit-info-last-kill\" data-hit=\"info-last-kill\" class=\"t-body ink-dim\">no kills yet</div>",
        );
    }
}

fn write_dealt_group_html(
    out: &mut String,
    frame: &Frame,
    game_state: &GameState,
    group: &FightGroup,
    layout: CardLayout,
) {
    let now = frame.now;
    let is_narrow = layout.is_narrow();
    let damage = format_stat_number(group.damage, is_narrow);
    let dps = format_rate_number(group.dps(now), is_narrow);
    let duration = format_duration(group.duration(now));
    write_dealt_head(
        out,
        frame,
        &[
            ("info-dealt-0", "DMG", &damage, "ink-amber"),
            ("info-dealt-1", "DPS", &dps, "ink-amber"),
            ("info-dealt-2", "TIME", &duration, "ink-amber"),
        ],
    );
    let is_grow = layout.is_graph_grow();
    write_card_graph_html(
        out,
        frame,
        game_state,
        Some(group),
        GraphTone::Amber,
        is_grow,
    );
    match group.kill {
        Some((strike, other)) => {
            let prefix = if group.last.is_lost { "dealt" } else { "kill" };
            write_strike_breakdown_html(out, "info-last-kill", prefix, strike, other, is_narrow);
        }
        None if !group.is_stage()
            && group.last.is_lost
            && (frame.fight_strike > 0 || frame.fight_non_strike > 0) =>
        {
            let strike = frame.fight_strike;
            let other = frame.fight_non_strike;
            write_strike_breakdown_html(out, "info-last-kill", "wipe", strike, other, is_narrow);
        }
        None => {
            let empty = if group.is_stage() {
                "clearing before the boss"
            } else {
                "no kill recorded"
            };
            let _ = write!(
                out,
                "<div id=\"hit-info-last-kill\" data-hit=\"info-last-kill\" class=\"t-body ink-dim\">{empty}</div>"
            );
        }
    }
}

fn write_dealt_run_html(out: &mut String, frame: &Frame, run: &Run, layout: CardLayout) {
    let is_narrow = layout.is_narrow();
    let active = run.active_secs(run.end_timestamp.unwrap_or(frame.now));
    let damage = format_stat_number(run.damage(), is_narrow);
    let dps = format_rate_number(run.damage() / active.max(1), is_narrow);
    let duration = format_duration(active);
    write_dealt_head(
        out,
        frame,
        &[
            ("info-dealt-0", "DMG", &damage, "ink-amber"),
            ("info-dealt-1", "DPS", &dps, "ink-amber"),
            ("info-dealt-2", "CLEARING", &duration, "ink-amber"),
        ],
    );
    out.push_str(
        "<div id=\"hit-info-last-kill\" data-hit=\"info-last-kill\" class=\"t-body ink-dim\">no boss fight</div>",
    );
}

pub(super) fn write_taken_card_html(
    out: &mut String,
    frame: &Frame,
    game_state: &GameState,
    history: Option<&FightGroup>,
    layout: CardLayout,
) {
    let flash_amount = 0.22 * (1.0 - ease_out_cubic(frame.taken_flash_progress));
    if flash_amount > 0.001 {
        let flash_hex = css_hex(mix(CARD, DANGER, flash_amount));
        let _ = write!(
            out,
            "<div class=\"card taken-card\" style=\"background:{flash_hex};\">"
        );
    } else {
        out.push_str("<div class=\"card taken-card\">");
    }
    if frame.is_live() {
        write_taken_live_html(out, frame, game_state, history, layout);
    } else if history.is_some_and(|group| group.is_missed) {
        write_stat_row(
            out,
            &[
                ("info-taken-0", "TAKEN", DASH, "ink-dim"),
                ("info-taken-1", "DTPS", DASH, "ink-dim"),
                ("info-taken-2", "HITS", DASH, "ink-dim"),
            ],
        );
        let is_grow = layout.is_graph_grow();
        write_card_graph_html(out, frame, game_state, history, GraphTone::Danger, is_grow);
        write_taken_history_tail(out, DASH, DASH, &[], DASH, layout);
    } else if let Some(group) = history {
        write_taken_group_html(out, frame, game_state, group, layout);
    } else if let Some(run) = frame.view_run.and_then(|index| game_state.runs.get(index)) {
        write_taken_run_html(out, frame, run, layout);
    } else {
        out.push_str("<div class=\"t-body ink-dim\">no data</div>");
    }
    out.push_str("</div>");
}

fn write_taken_live_html(
    out: &mut String,
    frame: &Frame,
    game_state: &GameState,
    history: Option<&FightGroup>,
    layout: CardLayout,
) {
    let now = frame.now;
    let is_narrow = layout.is_narrow();
    let taken = LiveTaken::of(frame, game_state, is_narrow);
    write_stat_row(
        out,
        &[
            (
                "info-taken-0",
                &taken.first_label,
                &taken.first_value,
                "ink-danger",
            ),
            (
                "info-taken-1",
                taken.second_label,
                &taken.second_value,
                "ink-danger",
            ),
            (
                "info-taken-2",
                taken.third_label,
                &taken.third_value,
                taken.third_color,
            ),
        ],
    );
    let is_grow = layout.is_graph_grow();
    write_card_graph_html(out, frame, game_state, history, GraphTone::Danger, is_grow);
    out.push_str(
        "<div id=\"hit-info-last-hit\" data-hit=\"info-last-hit\" class=\"last-hit-row\">",
    );
    match game_state.taken.back().filter(|_| !frame.is_empty()) {
        Some(last) => {
            let (who, attack) = describe_source(&last.source);
            let amount = last.amount;
            let ago = format_ago(now, last.timestamp);
            let _ = write!(
                out,
                "<span class=\"t-body ink-text ellipsis\" style=\"white-space:pre;\">last hit  {amount}   "
            );
            escape_html(&who, out);
            out.push_str("   ");
            escape_html(&attack, out);
            let _ = write!(
                out,
                "</span><span class=\"t-tiny ink-dim num\" style=\"flex-shrink:0;\">{ago}</span>"
            );
        }
        None => out.push_str("<span class=\"t-body ink-dim\">no hits yet</span>"),
    }
    out.push_str("</div>");
    write_small_stat_row(
        out,
        &[
            Some(("info-taken-more-0", "HITS", &taken.hits)),
            Some(("info-taken-more-1", "BIGGEST HIT", &taken.big)),
            Some(("info-taken-more-2", "AVG HIT", &taken.average)),
        ],
    );
    let deaths = game_state.live_run().map_or(0, |run| run.deaths);
    let note = (!frame.is_empty() && deaths > 0).then(|| format_run_deaths(deaths));
    let max_rows = layout.max_attacks();
    write_attack_breakdown_html(
        out,
        &taken.attacks,
        note.as_deref(),
        taken.empty,
        max_rows,
        is_narrow,
    );
}

fn write_taken_history_tail(
    out: &mut String,
    big: &str,
    avg: &str,
    attacks: &[Tally],
    empty: &str,
    layout: CardLayout,
) {
    write_small_stat_row(
        out,
        &[
            Some(("info-taken-more-0", "BIGGEST HIT", big)),
            Some(("info-taken-more-1", "AVG HIT", avg)),
            None,
        ],
    );
    write_attack_breakdown_html(
        out,
        attacks,
        None,
        empty,
        layout.max_attacks(),
        layout.is_narrow(),
    );
}

fn write_taken_group_html(
    out: &mut String,
    frame: &Frame,
    game_state: &GameState,
    group: &FightGroup,
    layout: CardLayout,
) {
    let now = frame.now;
    let is_narrow = layout.is_narrow();
    let duration = group.duration(now).max(1);
    let taken_val = format_stat_number(group.taken, is_narrow);
    let dtps_val = format_rate_number(group.taken / duration, is_narrow);
    let hits_val = group.hits.to_string();
    write_stat_row(
        out,
        &[
            ("info-taken-0", "TAKEN", &taken_val, "ink-danger"),
            ("info-taken-1", "DTPS", &dtps_val, "ink-danger"),
            ("info-taken-2", "HITS", &hits_val, "ink-danger"),
        ],
    );
    let is_grow = layout.is_graph_grow();
    write_card_graph_html(
        out,
        frame,
        game_state,
        Some(group),
        GraphTone::Danger,
        is_grow,
    );
    let max_dealt = group
        .fights
        .iter()
        .map(|fight| fight.max_dealt)
        .max()
        .unwrap_or(0);
    write_history_highlight_html(out, max_dealt, group.kill);
    let big = group
        .fights
        .iter()
        .map(|fight| fight.max_hit)
        .max()
        .unwrap_or(0);
    let big_text = or_none(big);
    let avg_text = average_hit(group.taken, group.hits);
    let attacks = merge_tallies(group.fights.iter().map(|fight| fight.attacks.as_slice()));
    write_taken_history_tail(
        out,
        &big_text,
        &avg_text,
        &attacks,
        "nothing hit you",
        layout,
    );
}

fn write_taken_run_html(out: &mut String, frame: &Frame, run: &Run, layout: CardLayout) {
    let is_narrow = layout.is_narrow();
    let active = run
        .active_secs(run.end_timestamp.unwrap_or(frame.now))
        .max(1);
    let taken_val = format_stat_number(run.taken(), is_narrow);
    let dtps_val = format_rate_number(run.taken() / active, is_narrow);
    let hits_val = run.hit_count().to_string();
    write_stat_row(
        out,
        &[
            ("info-taken-0", "TAKEN", &taken_val, "ink-danger"),
            ("info-taken-1", "DTPS", &dtps_val, "ink-danger"),
            ("info-taken-2", "HITS", &hits_val, "ink-danger"),
        ],
    );
    let max_dealt = run
        .fights
        .iter()
        .map(|fight| fight.max_dealt)
        .chain(run.stages.iter().map(|stage| stage.max_dealt))
        .max()
        .unwrap_or(0);
    write_history_highlight_html(out, max_dealt, None);
    let big_text = or_none(run.max_hit());
    let avg_text = average_hit(run.taken(), run.hit_count());
    write_taken_history_tail(
        out,
        &big_text,
        &avg_text,
        &run.attacks(),
        "nothing hit you",
        layout,
    );
}

fn write_history_highlight_html(out: &mut String, max_dealt: u32, kill: Option<(u64, u64)>) {
    let strike_share = kill.and_then(|(strike, other)| {
        let total = strike.saturating_add(other);
        (total > 0).then(|| (u128::from(strike) * 100 + u128::from(total) / 2) / u128::from(total))
    });
    let (text, color_class) = match (max_dealt > 0, strike_share) {
        (true, Some(percent)) => (
            format!(
                "max {}   {percent}% strike",
                group_digits(u64::from(max_dealt))
            ),
            "ink-text",
        ),
        (true, None) => (
            format!("max {}", group_digits(u64::from(max_dealt))),
            "ink-text",
        ),
        (false, Some(percent)) => (format!("{percent}% strike"), "ink-dim"),
        (false, None) => return,
    };
    let _ = write!(
        out,
        "<div id=\"hit-info-deaths\" data-hit=\"info-deaths\" class=\"last-hit-row\"><span class=\"t-body {color_class} ellipsis\" style=\"white-space:pre;\">{text}</span></div>"
    );
}
