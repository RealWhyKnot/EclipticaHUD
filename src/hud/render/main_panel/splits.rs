use super::super::Renderer;
use super::super::format::{compact, group_digits};
use super::super::frame::Frame;
use super::super::layout::{
    CONTENT_WIDTH, MARGIN, SPLIT_ROW_HEIGHT, SPLIT_ROWS, SPLITS_CARD, STAGES_BUTTON,
};
use super::super::theme::{
    ACCENT, AMBER, CARD, CARD_HIGHLIGHT, DANGER, DIM, EDGE, FONT_BODY, FONT_LABEL, FONT_TINY, TEXT,
    mix,
};
use super::{DASH, SPLIT_COLUMNS, format_split};
use crate::game::names::stage_name;
use crate::game::run::Split;
use crate::game::state::GameState;
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_VCENTER};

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

impl Renderer {
    pub(super) fn draw_splits(&self, frame: &Frame, game_state: &GameState) {
        let (card_x, card_y, card_width, card_height) = SPLITS_CARD;
        self.fill_rounded(card_x, card_y, card_width, card_height, 8, CARD);
        let Some(run_index) = frame.view_run else {
            return;
        };
        let Some(run) = game_state.runs.get(run_index) else {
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
        let header_y = card_y + 26;
        self.draw_split_header(header_y);
        let count = rows.len();
        let top = frame.split_top.min(count.saturating_sub(SPLIT_ROWS));
        let shown = top..count.min(top + SPLIT_ROWS);
        let total = rows.iter().fold(Split::default(), |mut sum, row| {
            sum.secs += row.secs;
            sum.damage += row.damage;
            sum.taken += row.taken;
            sum
        });
        let fits = |column: usize, pick: fn(&Split) -> u64| {
            rows[shown.clone()].iter().chain([&total]).all(|row| {
                self.text_width(FONT_BODY, &group_digits(pick(row)))
                    <= self.device_pixels(SPLIT_COLUMNS[column].1)
            })
        };
        let columns = SplitColumns {
            is_full_damage: fits(2, |row| row.damage),
            is_full_taken: fits(3, |row| row.taken),
            is_full_max: shown
                .clone()
                .filter_map(|index| max_by_stage.get(index).copied())
                .chain([total_max_dealt])
                .all(|value| {
                    self.text_width(FONT_BODY, &group_digits(u64::from(value)))
                        <= self.device_pixels(SPLIT_COLUMNS[4].1)
                }),
        };
        let mut row_y = header_y + 18;
        for index in shown.clone() {
            let row = &rows[index];
            let max_dealt = max_by_stage.get(index).copied().unwrap_or(0);
            self.draw_split_stripe(index, current, row_y);
            let name = format!("{}  {}", index + 1, stage_name(&row.stage));
            self.draw_split_cell(row_y, 0, FONT_BODY, TEXT, &name);
            self.draw_split_values(row_y, row, max_dealt, columns);
            row_y += SPLIT_ROW_HEIGHT;
        }
        row_y = self.draw_split_more(&shown, count, row_y);
        self.fill_rounded(MARGIN + 12, row_y + 3, CONTENT_WIDTH - 24, 1, 0, EDGE);
        row_y += 6;
        self.draw_split_cell(row_y, 0, FONT_LABEL, DIM, "RUN");
        self.draw_split_values(row_y, &total, total_max_dealt, columns);
    }

    fn draw_split_cell(&self, row_y: i32, column: usize, font: usize, ink: u32, text: &str) {
        let (column_x, width, align, _) = SPLIT_COLUMNS[column];
        self.text_in_bounds(
            (column_x, row_y, width, SPLIT_ROW_HEIGHT),
            font,
            ink,
            align | DT_VCENTER,
            text,
        );
    }

    fn draw_split_values(&self, row_y: i32, row: &Split, max_dealt: u32, columns: SplitColumns) {
        let format_value = |is_full: bool, value: u64| {
            if is_full {
                group_digits(value)
            } else {
                compact(value)
            }
        };
        self.draw_split_cell(row_y, 1, FONT_BODY, TEXT, &format_split(row.secs));
        if row.is_missed {
            for column in 2..=4 {
                self.draw_split_cell(row_y, column, FONT_BODY, DIM, DASH);
            }
            return;
        }
        self.draw_split_cell(
            row_y,
            2,
            FONT_BODY,
            AMBER,
            &format_value(columns.is_full_damage, row.damage),
        );
        self.draw_split_cell(
            row_y,
            3,
            FONT_BODY,
            DANGER,
            &format_value(columns.is_full_taken, row.taken),
        );
        if max_dealt > 0 {
            self.draw_split_cell(
                row_y,
                4,
                FONT_BODY,
                TEXT,
                &format_value(columns.is_full_max, u64::from(max_dealt)),
            );
        } else {
            self.draw_split_cell(row_y, 4, FONT_BODY, DIM, DASH);
        }
    }

    fn draw_split_stripe(&self, index: usize, current: Option<usize>, row_y: i32) {
        let stripe = if current == Some(index) {
            Some(mix(CARD, ACCENT, 0.18))
        } else if index % 2 == 1 {
            Some(mix(CARD, CARD_HIGHLIGHT, 0.5))
        } else {
            None
        };
        if let Some(fill) = stripe {
            self.fill_rounded(
                MARGIN + 6,
                row_y,
                CONTENT_WIDTH - 12,
                SPLIT_ROW_HEIGHT,
                5,
                fill,
            );
        }
    }

    fn draw_split_more(&self, shown: &std::ops::Range<usize>, count: usize, row_y: i32) -> i32 {
        if count <= SPLIT_ROWS {
            return row_y;
        }
        let more = format!(
            "{} to {} of {count} stages, scroll for the rest",
            shown.start + 1,
            shown.end
        );
        self.text_in_bounds(
            (MARGIN + 12, row_y, CONTENT_WIDTH - 24, 20),
            FONT_TINY,
            DIM,
            DT_CENTER | DT_VCENTER,
            &more,
        );
        row_y + 20
    }

    fn draw_split_header(&self, top: i32) {
        self.text_in_bounds(
            (
                MARGIN + 12,
                STAGES_BUTTON.1,
                STAGES_BUTTON.0 - MARGIN - 20,
                STAGES_BUTTON.3,
            ),
            FONT_LABEL,
            DIM,
            DT_LEFT | DT_VCENTER,
            "THIS RUN BY STAGE",
        );
        for (column_x, width, align, head) in SPLIT_COLUMNS {
            let ink = if head == "TAKEN" {
                mix(DANGER, DIM, 0.4)
            } else {
                DIM
            };
            self.text_in_bounds(
                (column_x, top, width, 16),
                FONT_TINY,
                ink,
                align | DT_VCENTER,
                head,
            );
        }
    }
}
