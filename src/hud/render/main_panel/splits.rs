use std::fmt::Write as _;

use super::super::css_hex;
use super::super::engine::escape_html;
use super::super::format::{compact, group_digits};
use super::super::frame::Frame;
use super::super::hit::Hit;
use super::super::icons::ICON_TABLE;
use super::super::theme::{DANGER, DIM, mix};
use super::{DASH, format_split};
use crate::game::names::stage_name;
use crate::game::run::Split;
use crate::game::state::GameState;
use crate::hud::flags::Flag;

const SPLIT_ROW_HEIGHT: i32 = 22;

pub(crate) fn splits_visible_rows(logical_height: i32, is_music_on: bool) -> usize {
    let overhead = if is_music_on { 338 } else { 298 };
    crate::numeric::to_usize(((logical_height - overhead) / (SPLIT_ROW_HEIGHT + 1)).clamp(4, 40))
}

fn stage_max_dealt(game_state: &GameState, run_index: usize) -> Vec<u32> {
    let Some(run) = game_state.runs.get(run_index) else {
        return Vec::new();
    };
    let open = (run.end_timestamp.is_none() && run_index + 1 == game_state.runs.len())
        .then_some(&game_state.stage_stats)
        .filter(|stage| stage.start_timestamp != 0);
    let stages: Vec<&crate::game::run::StageStats> = run.stages.iter().chain(open).collect();
    let mut max_dealt: Vec<u32> = stages.iter().map(|stage| stage.max_dealt).collect();
    for fight in &run.fights {
        let stage_index = stages
            .iter()
            .filter(|stage| stage.start_timestamp <= fight.start_timestamp)
            .count();
        if let Some(slot) = max_dealt.get_mut(stage_index.max(1) - 1) {
            *slot = (*slot).max(fight.max_dealt);
        }
    }
    max_dealt
}

#[derive(Clone, Copy)]
struct SplitColumns {
    is_full_damage: bool,
    is_full_taken: bool,
    is_full_max: bool,
}

fn format_column(is_full: bool, value: u64) -> String {
    if is_full {
        group_digits(value)
    } else {
        compact(value)
    }
}

fn compute_split_columns(
    rows: &[Split],
    max_by_stage: &[u32],
    shown: &std::ops::Range<usize>,
    total: &Split,
    total_max_dealt: u32,
    logical_width: i32,
) -> SplitColumns {
    let (damage_limit, taken_limit, max_limit) = if logical_width >= 540 {
        (10_000_000, 1_000_000, 1_000_000)
    } else if logical_width <= 340 {
        (10_000, 10_000, 10_000)
    } else {
        (1_000_000, 100_000, 100_000)
    };
    SplitColumns {
        is_full_damage: rows[shown.clone()]
            .iter()
            .chain([total])
            .all(|row| row.damage < damage_limit),
        is_full_taken: rows[shown.clone()]
            .iter()
            .chain([total])
            .all(|row| row.taken < taken_limit),
        is_full_max: shown
            .clone()
            .filter_map(|index| max_by_stage.get(index).copied())
            .chain([total_max_dealt])
            .all(|value| u64::from(value) < max_limit),
    }
}

pub(super) fn write_splits_html(
    out: &mut String,
    frame: &Frame,
    game_state: &GameState,
    logical_width: i32,
    logical_height: i32,
) {
    out.push_str(
        "<div id=\"hit-splits\" data-hit=\"splits\" class=\"card splits-card\"><div class=\"splits-head\"><span class=\"t-label ink-dim\">THIS RUN BY STAGE</span>",
    );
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
    out.push_str("</div>");
    let Some(run_index) = frame.view_run else {
        out.push_str("</div>");
        return;
    };
    let Some(run) = game_state.runs.get(run_index) else {
        out.push_str("</div>");
        return;
    };
    let rows = game_state.run_splits(run_index, frame.now);
    let max_by_stage = stage_max_dealt(game_state, run_index);
    let total_max_dealt = max_by_stage.iter().copied().max().unwrap_or(0);
    let current = if frame.is_live() {
        rows.len().checked_sub(1)
    } else {
        frame
            .view_group
            .and_then(|group| run.pages().into_iter().nth(group))
            .map(|page| crate::numeric::to_usize(run.stage_of(&page)) - 1)
    };
    let visible_rows = splits_visible_rows(logical_height, frame.flags.has(Flag::Music));
    let count = rows.len();
    let top = frame.split_top.min(count.saturating_sub(visible_rows));
    let shown = top..count.min(top + visible_rows);
    let total = rows.iter().fold(Split::default(), |mut sum, row| {
        sum.secs += row.secs;
        sum.damage += row.damage;
        sum.taken += row.taken;
        sum
    });
    let columns = compute_split_columns(
        &rows,
        &max_by_stage,
        &shown,
        &total,
        total_max_dealt,
        logical_width,
    );
    write_split_table_html(out, &rows, &max_by_stage, &shown, current, columns);
    if count > visible_rows {
        let _ = write!(
            out,
            "<div class=\"t-tiny ink-dim\" style=\"text-align:center;flex-shrink:0;\">{} to {} of {count} stages, scroll for the rest</div>",
            shown.start + 1,
            shown.end
        );
    }
    out.push_str(
        "<div class=\"splits-cols splits-total\"><span class=\"t-label ink-dim\">RUN</span>",
    );
    write_split_cells(out, &total, total_max_dealt, columns);
    out.push_str("</div></div>");
}

fn write_split_table_html(
    out: &mut String,
    rows: &[Split],
    max_by_stage: &[u32],
    shown: &std::ops::Range<usize>,
    current: Option<usize>,
    columns: SplitColumns,
) {
    let taken_head_hex = css_hex(mix(DANGER, DIM, 0.4));
    let _ = write!(
        out,
        "<div class=\"splits-cols t-tiny ink-dim\" style=\"flex-shrink:0;\"><span>STAGE</span><span style=\"text-align:right;\">TIME</span><span style=\"text-align:right;\">DEALT</span><span style=\"text-align:right;color:{taken_head_hex};\">TAKEN</span><span style=\"text-align:right;\">MAX</span></div><div class=\"splits-table\">"
    );
    for index in shown.clone() {
        let row = &rows[index];
        let max_dealt = max_by_stage.get(index).copied().unwrap_or(0);
        let row_class = if current == Some(index) {
            "splits-cols splits-row current"
        } else if index % 2 == 1 {
            "splits-cols splits-row alt"
        } else {
            "splits-cols splits-row"
        };
        let stage = stage_name(&row.stage);
        let _ = write!(
            out,
            "<div class=\"{row_class}\"><span class=\"ellipsis ink-text\" style=\"white-space:pre;\">{}  ",
            index + 1
        );
        escape_html(stage, out);
        out.push_str("</span>");
        write_split_cells(out, row, max_dealt, columns);
        out.push_str("</div>");
    }
    out.push_str("</div>");
}

fn write_split_cells(out: &mut String, row: &Split, max_dealt: u32, columns: SplitColumns) {
    let time = format_split(row.secs);
    let _ = write!(
        out,
        "<span class=\"col-num ink-text\" style=\"text-align:right;\">{time}</span>"
    );
    if row.is_missed {
        let _ = write!(
            out,
            "<span class=\"col-num ink-dim\" style=\"text-align:right;\">{DASH}</span><span class=\"col-num ink-dim\" style=\"text-align:right;\">{DASH}</span><span class=\"col-num ink-dim\" style=\"text-align:right;\">{DASH}</span>"
        );
        return;
    }
    let dealt = format_column(columns.is_full_damage, row.damage);
    let taken = format_column(columns.is_full_taken, row.taken);
    let _ = write!(
        out,
        "<span class=\"col-num ink-amber\" style=\"text-align:right;\">{dealt}</span><span class=\"col-num ink-danger\" style=\"text-align:right;\">{taken}</span>"
    );
    if max_dealt > 0 {
        let max_text = format_column(columns.is_full_max, u64::from(max_dealt));
        let _ = write!(
            out,
            "<span class=\"col-num ink-text\" style=\"text-align:right;\">{max_text}</span>"
        );
    } else {
        let _ = write!(
            out,
            "<span class=\"col-num ink-dim\" style=\"text-align:right;\">{DASH}</span>"
        );
    }
}
