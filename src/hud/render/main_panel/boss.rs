use std::borrow::Cow;
use std::fmt::Write as _;

use super::super::css_hex;
use super::super::enemies::{ClearingIn, enemies_shown, write_clearing_html};
use super::super::engine::escape_html;
use super::super::format::{format_count, format_duration};
use super::super::frame::Frame;
use super::super::graph::{GRAPH_COLUMNS, GraphTone, write_empty_graph_html, write_graph_html};
use super::super::hit::Hit;
use super::super::icons::{ICON_MUTE, ICON_NEXT, ICON_PREV, ICON_VOLUME};
use super::super::theme::{ACCENT, DANGER, TEXT, ease_out_cubic, mix};
use super::{DASH, Live, MISSED, live_kind, strip_layout_for};
use crate::game::names::{boss_name, stage_name};
use crate::game::run::{FightGroup, Page, Run, RunEnd, base_name, phase_number};
use crate::game::state::{GameState, Mode};
use crate::hud::flags::Flag;

#[derive(Clone, Copy, PartialEq, Eq)]
enum PillKind {
    Stage,
    Boss,
    Dim,
}

impl PillKind {
    const fn pill_class(self) -> &'static str {
        match self {
            Self::Stage => "pill-stage",
            Self::Boss => "pill-boss",
            Self::Dim => "pill-dim",
        }
    }

    const fn card_tone(self) -> &'static str {
        match self {
            Self::Stage => " tone-stage",
            Self::Boss => " tone-boss",
            Self::Dim => "",
        }
    }
}

#[derive(Clone, Copy)]
struct BossPill {
    label: &'static str,
    kind: PillKind,
    number: Option<u32>,
}

pub(super) fn write_boss_card_html(
    out: &mut String,
    frame: &Frame,
    game_state: &GameState,
    history: Option<&FightGroup>,
    logical_width: i32,
) {
    let is_mine = frame.is_live()
        && !frame.is_empty()
        && game_state.boss.is_some()
        && game_state.is_targeting_me();
    let has_fights = frame.view_run.is_some_and(|run_index| {
        game_state
            .runs
            .get(run_index)
            .is_some_and(|run| !run.pages().is_empty())
    });
    let pill = resolve_boss_pill(frame, game_state, history, has_fights);
    let card_tone = if is_mine {
        " tone-aggro"
    } else {
        pill.kind.card_tone()
    };
    let title = resolve_boss_title(frame, game_state, history);
    let _ = write!(out, "<div class=\"card boss-card{card_tone}\">");
    write_boss_head_html(out, frame, pill, &title, has_fights);
    if frame.is_live() {
        write_live_boss_body_html(out, frame, game_state, is_mine);
    } else {
        let run = frame.view_run.and_then(|index| game_state.runs.get(index));
        write_boss_history_html(out, frame, run, history);
        if has_fights && let (Some(shown_run), Some(group)) = (run, frame.view_group) {
            write_kind_strip_html(out, shown_run, group, logical_width);
        }
    }
    out.push_str("</div>");
}

fn resolve_boss_pill(
    frame: &Frame,
    game_state: &GameState,
    history: Option<&FightGroup>,
    has_fights: bool,
) -> BossPill {
    let is_stage_page = !frame.is_live() && history.is_some_and(FightGroup::is_stage);
    let viewed = frame
        .view_run
        .zip(frame.view_group)
        .and_then(|(run_index, group)| {
            let run = game_state.runs.get(run_index)?;
            Some(run.stage_of(&run.pages().into_iter().nth(group)?))
        });
    let live_number = game_state.stage_number.filter(|_| frame.is_live());
    let (label, kind, number) = if frame.is_live() && !frame.is_empty() && game_state.is_pre_boss()
    {
        ("STAGE", PillKind::Stage, live_number)
    } else if frame.is_live() && !frame.is_empty() && game_state.mode == Mode::Intermission {
        ("RUN", PillKind::Dim, None)
    } else if is_stage_page || (!frame.is_live() && !has_fights) {
        ("STAGE", PillKind::Stage, viewed)
    } else if frame.is_live() && (frame.is_empty() || game_state.boss.is_none()) {
        ("BOSS", PillKind::Dim, None)
    } else {
        ("BOSS", PillKind::Boss, live_number.or(viewed))
    };
    BossPill {
        label,
        kind,
        number,
    }
}

fn resolve_boss_title<'state>(
    frame: &Frame,
    game_state: &'state GameState,
    history: Option<&'state FightGroup<'state>>,
) -> Cow<'state, str> {
    if frame.is_live() {
        if frame.is_empty() {
            return Cow::Borrowed("");
        }
        if let Some(boss) = game_state.boss.as_deref() {
            return boss_name(base_name(boss));
        }
        if game_state.is_pre_boss() {
            return Cow::Borrowed(stage_name(&game_state.stage));
        }
        if game_state.mode == Mode::Intermission {
            return match game_state.live_run().and_then(|shown| shown.fights.last()) {
                Some(fight) => {
                    let outcome = if fight.is_lost {
                        "lost"
                    } else if fight.kill.is_some() {
                        "killed"
                    } else {
                        "unfinished"
                    };
                    Cow::Owned(format!("{} {outcome}", boss_name(base_name(&fight.name))))
                }
                None => Cow::Borrowed("no boss yet"),
            };
        }
        return Cow::Borrowed("");
    }
    if let Some(group) = history {
        return if group.is_stage() {
            Cow::Borrowed(stage_name(group.name))
        } else {
            boss_name(base_name(group.name))
        };
    }
    frame
        .view_run
        .and_then(|index| game_state.runs.get(index))
        .map_or(Cow::Borrowed(""), |run| {
            Cow::Borrowed(stage_name(&run.stage))
        })
}

fn write_boss_head_html(
    out: &mut String,
    frame: &Frame,
    pill: BossPill,
    title: &str,
    has_fights: bool,
) {
    let pill_class = pill.kind.pill_class();
    let _ = write!(
        out,
        "<div class=\"boss-head\"><div id=\"hit-info-boss\" data-hit=\"info-boss\" class=\"boss-head-left\"><span class=\"boss-pill {pill_class}\">"
    );
    match (pill.kind, pill.number) {
        (PillKind::Dim, _) | (_, None) => out.push_str(pill.label),
        (_, Some(value)) => {
            let _ = write!(out, "{} {value}", pill.label);
        }
    }
    out.push_str("</span>");
    if !title.is_empty() {
        out.push_str("<span class=\"boss-name\">");
        escape_html(title, out);
        out.push_str("</span>");
    }
    out.push_str("</div>");
    if has_fights {
        let is_free = !frame.flags.has(Flag::PromptOpen) && !frame.flags.has(Flag::SettingsOpen);
        let can_go_back = frame
            .view_group
            .map_or(frame.group_pages > 1, |group_index| group_index > 0);
        let prev_class = frame
            .control(Hit::FightPrevious)
            .usable(is_free && can_go_back)
            .class_name();
        let next_class = frame
            .control(Hit::FightNext)
            .usable(is_free && frame.flags.has(Flag::GroupSelected))
            .class_name();
        let page_num = frame
            .view_group
            .map_or(frame.group_pages, |group_index| group_index + 1);
        let total_pages = frame.group_pages;
        let _ = write!(
            out,
            "<div class=\"fight-pager\"><div id=\"hit-fight-prev\" data-hit=\"fight-prev\" class=\"btn btn-sm {prev_class}\" style=\"width:24px;padding:0;\" aria-label=\"Previous fight\">{ICON_PREV}</div><span class=\"fight-pager-index\">{page_num}/{total_pages}</span><div id=\"hit-fight-next\" data-hit=\"fight-next\" class=\"btn btn-sm {next_class}\" style=\"width:24px;padding:0;\" aria-label=\"Next fight\">{ICON_NEXT}</div></div>"
        );
    }
    out.push_str("</div>");
}

fn write_live_boss_body_html(
    out: &mut String,
    frame: &Frame,
    game_state: &GameState,
    is_mine: bool,
) {
    let now = frame.now;
    match game_state.boss.as_deref().filter(|_| !frame.is_empty()) {
        Some(boss) => write_boss_fight_html(out, frame, game_state, boss, is_mine),
        None if game_state.is_pre_boss() && !frame.is_empty() => {
            write_clearing_html(
                out,
                &ClearingIn {
                    secs: game_state.stage_secs(now),
                    tokens: game_state.tokens_shown(),
                    enemies: enemies_shown(game_state, now),
                },
            );
        }
        None if game_state.mode == Mode::Intermission && !frame.is_empty() => {
            write_boss_intermission_html(out, game_state, now);
        }
        None => {
            out.push_str(
                "<div class=\"boss-result-row\"><span class=\"t-boss ink-dim\">no boss active</span></div>",
            );
        }
    }
}

fn write_boss_fight_html(
    out: &mut String,
    frame: &Frame,
    game_state: &GameState,
    boss: &str,
    is_mine: bool,
) {
    let (label_class, label_text) = if is_mine {
        ("ink-danger", "TARGETING YOU")
    } else {
        ("ink-dim", "TARGET")
    };
    let is_free = !frame.flags.has(Flag::PromptOpen) && !frame.flags.has(Flag::SettingsOpen);
    let mute_class = frame.control(Hit::Mute).usable(is_free).class_name();
    let mute_icon = if frame.flags.has(Flag::Sound) {
        ICON_VOLUME
    } else {
        ICON_MUTE
    };
    let phase = phase_number(boss);
    let _ = write!(
        out,
        "<div class=\"boss-sub-row\"><span class=\"t-label {label_class}\">{label_text}</span><div style=\"display:flex;align-items:center;gap:8px;flex-shrink:0;\">"
    );
    if phase > 1 {
        let _ = write!(
            out,
            "<span class=\"t-tiny ink-dim num\">phase {phase}</span>"
        );
    }
    let _ = write!(
        out,
        "<div id=\"hit-mute\" data-hit=\"mute\" class=\"btn btn-sm {mute_class}\" style=\"width:26px;padding:0;\" aria-label=\"Toggle aggro alert sound\">{mute_icon}</div></div></div>"
    );
    let target_color = if is_mine {
        mix(TEXT, DANGER, ease_out_cubic(frame.flash_progress))
    } else {
        mix(ACCENT, TEXT, ease_out_cubic(frame.flash_progress))
    };
    let target_hex = css_hex(target_color);
    out.push_str("<div id=\"hit-info-target\" data-hit=\"info-target\" class=\"boss-target-row\">");
    match &game_state.target {
        Some(started) => {
            let held = frame.now.saturating_sub(game_state.target_since);
            let _ = write!(
                out,
                "<span class=\"boss-target-name\" style=\"color:{target_hex};\">"
            );
            escape_html(started, out);
            let _ = write!(
                out,
                "</span><span class=\"t-tiny ink-dim num\" style=\"flex-shrink:0;\">{held}s</span>"
            );
        }
        None => {
            let _ = write!(out, "<span class=\"t-boss ink-dim\">{DASH}</span>");
        }
    }
    out.push_str("</div>");
}

fn write_boss_intermission_html(out: &mut String, game_state: &GameState, now: u64) {
    out.push_str("<div class=\"boss-sub-row\"><span class=\"t-label ink-dim\">INTERMISSION</span></div><div class=\"boss-result-row\"><span class=\"t-boss ink-text ellipsis\" style=\"white-space:pre;\">");
    match game_state.live_run() {
        Some(shown) => {
            let kills = format_count(shown.kills(), "boss", "bosses");
            let elapsed = format_duration(now.saturating_sub(shown.start_timestamp));
            let _ = write!(out, "{kills} down   {elapsed} in the run");
        }
        None => out.push_str(DASH),
    }
    out.push_str("</span></div>");
}

fn write_boss_history_html(
    out: &mut String,
    frame: &Frame,
    run: Option<&Run>,
    history: Option<&FightGroup>,
) {
    if let Some(group) = history {
        out.push_str("<div class=\"boss-sub-row\"><span class=\"t-label ink-dim\">RESULT</span>");
        if group.phase_count > 1 {
            let phases = group.phase_count;
            let _ = write!(
                out,
                "<span class=\"t-tiny ink-dim num\">{phases} phases</span>"
            );
        }
        out.push_str("</div>");
        let result = group.result();
        let color_class = match result {
            "lost" => "ink-danger",
            "killed" | "cleared" => "ink-good",
            "unfinished" => "ink-dim",
            _ => "ink-amber",
        };
        let deaths: u32 = group.fights.iter().map(|fight| fight.deaths).sum();
        let duration = format_duration(group.duration(frame.now));
        let _ = write!(
            out,
            "<div id=\"hit-info-result\" data-hit=\"info-result\" class=\"boss-result-row\"><span class=\"t-boss {color_class}\">{result}</span><span class=\"t-tiny ink-dim num\" style=\"white-space:pre;\">"
        );
        if deaths > 0 {
            let _ = write!(out, "died {deaths}x   {duration}");
        } else {
            out.push_str(&duration);
        }
        out.push_str("</span></div>");
        return;
    }
    let Some(shown_run) = run else {
        out.push_str(
            "<div id=\"hit-info-result\" data-hit=\"info-result\" class=\"boss-result-row\"><span class=\"t-boss ink-dim\">no boss fights</span></div>",
        );
        return;
    };
    let result = match shown_run.end {
        Some(RunEnd::Left) => "left before a boss",
        Some(_) => "lobby before a boss",
        None => "no boss yet",
    };
    let duration = format_duration(
        shown_run
            .end_timestamp
            .unwrap_or(frame.now)
            .saturating_sub(shown_run.start_timestamp),
    );
    let _ = write!(
        out,
        "<div class=\"boss-sub-row\"><span class=\"t-label ink-dim\">RESULT</span></div><div id=\"hit-info-result\" data-hit=\"info-result\" class=\"boss-result-row\"><span class=\"t-boss ink-dim\">{result}</span><span class=\"t-tiny ink-dim num\">{duration}</span></div>"
    );
}

fn write_kind_strip_html(out: &mut String, run: &Run, current: usize, logical_width: i32) {
    let pages = run.pages();
    let available_width = (logical_width - 48).max(160);
    let (shown, _) = strip_layout_for(pages.len(), current, available_width);
    out.push_str("<div id=\"hit-info-pages\" data-hit=\"info-pages\" class=\"boss-strip\">");
    for index in shown {
        let page = &pages[index];
        let is_stage = matches!(page, Page::Stage(_));
        let kind_class = if is_stage { "stage" } else { "boss" };
        let active_class = if index == current { " active" } else { "" };
        let prefix = if is_stage { "S" } else { "B" };
        let number = run.stage_of(page);
        let _ = write!(
            out,
            "<div class=\"strip-pill {kind_class}{active_class}\">{prefix}{number}</div>"
        );
    }
    out.push_str("</div>");
}

pub(super) fn write_card_graph_html(
    out: &mut String,
    frame: &Frame,
    game_state: &GameState,
    history: Option<&FightGroup>,
    tone: GraphTone,
    is_grow: bool,
) {
    let hit_name = match tone {
        GraphTone::Amber => "info-dealt-graph",
        GraphTone::Danger => "info-taken-graph",
    };
    let live_group = match live_kind(frame, game_state) {
        Live::Fight | Live::Inter(_) => game_state
            .live_run()
            .and_then(|run| run.group(run.groups().len().checked_sub(1)?)),
        _ => None,
    };
    let shown = if frame.is_live() {
        live_group.as_ref()
    } else {
        history
    };
    match shown {
        Some(group) if group.is_missed => {
            write_empty_graph_html(out, hit_name, Some(MISSED), is_grow);
        }
        Some(group) => {
            let graph = match tone {
                GraphTone::Danger => group.taken_graph(frame.now, GRAPH_COLUMNS),
                GraphTone::Amber => group.graph(frame.now, GRAPH_COLUMNS),
            };
            write_graph_html(out, hit_name, &graph, tone, is_grow);
        }
        None if frame.is_live() => {
            write_empty_graph_html(out, hit_name, Some("graph starts with the boss"), is_grow);
        }
        None => {}
    }
}
