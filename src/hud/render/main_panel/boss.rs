use super::super::Renderer;
use super::super::enemies::{ClearingIn, enemies_shown};
use super::super::format::{format_count, format_duration};
use super::super::frame::Frame;
use super::super::graph::GRAPH_COLUMNS;
use super::super::hit::Hit;
use super::super::layout::{
    CONTENT_WIDTH, FIGHT_NEXT_HIT, FIGHT_PREVIOUS_HIT, GRAPH_BOUNDS, MARGIN, MUTE_HIT,
};
use super::super::theme::{
    ACCENT, AMBER, CARD, DANGER, DIM, FONT_BIG, FONT_BOSS, FONT_LABEL, FONT_TINY, GLYPH_MUTE,
    GLYPH_NEXT, GLYPH_PREVIOUS, GLYPH_VOLUME, GOOD, TEXT, ease_out_cubic, mix,
};
use super::{
    DASH, Live, MISSED, STRIP_GAP, STRIP_HEIGHT, STRIP_LEFT, STRIP_TOP, live_kind, strip_layout,
};
use crate::game::names::{boss_name, stage_name};
use crate::game::run::{FightGroup, Page, Run, RunEnd, base_name, phase_number};
use crate::game::state::{GameState, Mode};
use crate::hud::flags::Flag;
use std::borrow::Cow;
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT, DT_VCENTER};

impl Renderer {
    pub(super) fn draw_boss_card(
        &self,
        frame: &Frame,
        game_state: &GameState,
        history: Option<&FightGroup>,
    ) {
        let now = frame.now;
        let is_mine = frame.is_live()
            && !frame.is_empty()
            && game_state.boss.is_some()
            && game_state.is_targeting_me();
        let text_x = self.boss_card_head(frame, game_state, history, is_mine);
        if !frame.is_live() {
            return self.draw_boss_history(
                frame,
                frame.view_run.and_then(|index| game_state.runs.get(index)),
                history,
                text_x,
            );
        }
        match (
            game_state.boss.as_ref().filter(|_| !frame.is_empty()),
            &game_state.target,
        ) {
            (Some(boss), _) => self.boss_fight(frame, game_state, boss, text_x, is_mine),
            (None, _) if game_state.is_pre_boss() && !frame.is_empty() => {
                self.text(
                    (text_x, 88, MARGIN + 226 - text_x),
                    FONT_BOSS,
                    TEXT,
                    DT_LEFT,
                    stage_name(&game_state.stage),
                );
                self.draw_clearing(&ClearingIn {
                    secs: game_state.stage_secs(now),
                    tokens: game_state.tokens_shown(),
                    enemies: enemies_shown(game_state, now),
                });
            }
            (None, _) if game_state.mode == Mode::Intermission && !frame.is_empty() => {
                self.boss_intermission(game_state, now);
            }
            (None, _) => {
                self.text(
                    (MARGIN + 12, 112, CONTENT_WIDTH - 24),
                    FONT_BOSS,
                    DIM,
                    DT_LEFT,
                    "no boss active",
                );
            }
        }
    }

    fn card_label_tag(&self, card_label: &str, kind: u32, number: Option<u32>) -> i32 {
        if kind == DIM {
            self.text(
                (MARGIN + 12, 88, CONTENT_WIDTH - 24),
                FONT_LABEL,
                DIM,
                DT_LEFT,
                card_label,
            );
            MARGIN + 60
        } else {
            let label = match number {
                Some(value) => format!("{card_label} {value}"),
                None => card_label.to_string(),
            };
            let tag_width = self.unscale(self.text_width(FONT_LABEL, &label)) + 12;
            self.fill_rounded(MARGIN + 10, 87, tag_width, 18, 4, mix(CARD, kind, 0.7));
            self.text_in_bounds(
                (MARGIN + 10, 87, tag_width, 18),
                FONT_LABEL,
                TEXT,
                DT_CENTER | DT_VCENTER,
                &label,
            );
            (MARGIN + 10 + tag_width + 8).max(MARGIN + 60)
        }
    }

    fn boss_card_head(
        &self,
        frame: &Frame,
        game_state: &GameState,
        history: Option<&FightGroup>,
        is_mine: bool,
    ) -> i32 {
        let has_fights = frame.view_run.is_some_and(|run_index| {
            game_state
                .runs
                .get(run_index)
                .is_some_and(|run| !run.pages().is_empty())
        });
        let is_stage_page =
            !frame.is_live() && history.is_some_and(crate::game::run::FightGroup::is_stage);
        let viewed = frame
            .view_run
            .zip(frame.view_group)
            .and_then(|(run_index, group)| {
                let run = game_state.runs.get(run_index)?;
                Some(run.stage_of(&run.pages().into_iter().nth(group)?))
            });
        let live_number = game_state.stage_number.filter(|_| frame.is_live());
        let (card_label, kind, number) =
            if frame.is_live() && !frame.is_empty() && game_state.is_pre_boss() {
                ("STAGE", ACCENT, live_number)
            } else if frame.is_live() && !frame.is_empty() && game_state.mode == Mode::Intermission
            {
                ("RUN", DIM, None)
            } else if is_stage_page || (!frame.is_live() && !has_fights) {
                ("STAGE", ACCENT, viewed)
            } else if frame.is_live() && (frame.is_empty() || game_state.boss.is_none()) {
                ("BOSS", DIM, None)
            } else {
                ("BOSS", DANGER, live_number.or(viewed))
            };
        let card = if is_mine {
            mix(CARD, DANGER, 0.16)
        } else if kind != DIM {
            mix(CARD, kind, 0.08)
        } else {
            CARD
        };
        self.fill_rounded(MARGIN, 82, CONTENT_WIDTH, 96, 8, card);
        let text_x = self.card_label_tag(card_label, kind, number);
        if has_fights
            && !frame.is_live()
            && let (Some(run_index), Some(group)) = (frame.view_run, frame.view_group)
            && let Some(run) = game_state.runs.get(run_index)
        {
            self.kind_strip(run, group);
        }
        if has_fights {
            let is_free =
                !frame.flags.has(Flag::PromptOpen) && !frame.flags.has(Flag::SettingsOpen);
            let can_go_back = frame
                .view_group
                .map_or(frame.group_pages > 1, |group_index| group_index > 0);
            self.glyph_button(
                FIGHT_PREVIOUS_HIT,
                frame
                    .control(Hit::FightPrevious)
                    .usable(is_free && can_go_back),
                GLYPH_PREVIOUS,
            );
            self.glyph_button(
                FIGHT_NEXT_HIT,
                frame
                    .control(Hit::FightNext)
                    .usable(is_free && frame.flags.has(Flag::GroupSelected)),
                GLYPH_NEXT,
            );
            let index = format!(
                "{}/{}",
                frame
                    .view_group
                    .map_or(frame.group_pages, |group_index| group_index + 1),
                frame.group_pages
            );
            self.text_in_bounds(
                (266, 86, 42, 20),
                FONT_TINY,
                DIM,
                DT_CENTER | DT_VCENTER,
                &index,
            );
        }
        text_x
    }

    fn boss_fight(
        &self,
        frame: &Frame,
        game_state: &GameState,
        boss: &str,
        text_x: i32,
        is_mine: bool,
    ) {
        let now = frame.now;
        let target = &game_state.target;
        let shown = boss_name(base_name(boss));
        self.text(
            (text_x, 88, MARGIN + 226 - text_x),
            FONT_BOSS,
            TEXT,
            DT_LEFT,
            &shown,
        );
        if is_mine {
            self.text(
                (MARGIN + 12, 114, CONTENT_WIDTH - 24),
                FONT_LABEL,
                DANGER,
                DT_LEFT,
                "TARGETING YOU",
            );
        } else {
            self.text(
                (MARGIN + 12, 114, CONTENT_WIDTH - 24),
                FONT_LABEL,
                DIM,
                DT_LEFT,
                "TARGET",
            );
        }
        let glyph = if frame.flags.has(Flag::Sound) {
            GLYPH_VOLUME
        } else {
            GLYPH_MUTE
        };
        let is_free = !frame.flags.has(Flag::PromptOpen) && !frame.flags.has(Flag::SettingsOpen);
        self.glyph_button(MUTE_HIT, frame.control(Hit::Mute).usable(is_free), glyph);
        let phase = phase_number(boss);
        if phase > 1 {
            let note = format!("phase {phase}");
            let right = MUTE_HIT.0 - 8 - (MARGIN + 12);
            self.text((MARGIN + 12, 114, right), FONT_TINY, DIM, DT_RIGHT, &note);
        }
        let color = if is_mine {
            mix(TEXT, DANGER, ease_out_cubic(frame.flash_progress))
        } else {
            mix(ACCENT, TEXT, ease_out_cubic(frame.flash_progress))
        };
        match target {
            Some(started) => {
                self.text(
                    (MARGIN + 12, 128, CONTENT_WIDTH - 24),
                    FONT_BIG,
                    color,
                    DT_LEFT,
                    started,
                );
                let held = now.saturating_sub(game_state.target_since);
                self.text_in_bounds(
                    (MARGIN + 12, 128, CONTENT_WIDTH - 24, 34),
                    FONT_TINY,
                    DIM,
                    DT_RIGHT | DT_VCENTER,
                    &format!("{held}s"),
                );
            }
            None => self.text(
                (MARGIN + 12, 128, CONTENT_WIDTH - 24),
                FONT_BOSS,
                DIM,
                DT_LEFT,
                DASH,
            ),
        }
    }

    fn boss_intermission(&self, game_state: &GameState, now: u64) {
        let run = game_state.live_run();
        let head = match run.and_then(|shown| shown.fights.last()) {
            Some(fight) => format!(
                "{} {}",
                boss_name(base_name(&fight.name)),
                if fight.is_lost {
                    "lost"
                } else if fight.kill.is_some() {
                    "killed"
                } else {
                    "unfinished"
                }
            ),
            None => "no boss yet".to_string(),
        };
        self.text((MARGIN + 60, 88, 166), FONT_BOSS, TEXT, DT_LEFT, &head);
        self.text(
            (MARGIN + 12, 114, CONTENT_WIDTH - 24),
            FONT_LABEL,
            DIM,
            DT_LEFT,
            "INTERMISSION",
        );
        let line = match run {
            Some(shown) => format!(
                "{} down   {} in the run",
                format_count(shown.kills(), "boss", "bosses"),
                format_duration(now.saturating_sub(shown.start_timestamp))
            ),
            None => DASH.to_string(),
        };
        self.text(
            (MARGIN + 12, 128, CONTENT_WIDTH - 24),
            FONT_BOSS,
            TEXT,
            DT_LEFT,
            &line,
        );
    }

    fn kind_strip(&self, run: &Run, current: usize) {
        let pages = run.pages();
        let (shown, slot_width) = strip_layout(pages.len(), current);
        for (slot, index) in shown.enumerate() {
            let page = &pages[index];
            let is_stage = matches!(page, Page::Stage(_));
            let tone = if is_stage { ACCENT } else { DANGER };
            let is_current = index == current;
            let left = STRIP_LEFT + crate::numeric::to_i32(slot) * (slot_width + STRIP_GAP);
            let fill = mix(CARD, tone, if is_current { 0.75 } else { 0.22 });
            self.fill_rounded(left, STRIP_TOP, slot_width, STRIP_HEIGHT, 4, fill);
            let label = format!("{}{}", if is_stage { "S" } else { "B" }, run.stage_of(page));
            if self.unscale(self.text_width(FONT_TINY, &label)) + 4 <= slot_width {
                let ink = if is_current { TEXT } else { DIM };
                self.text_in_bounds(
                    (left, STRIP_TOP, slot_width, STRIP_HEIGHT),
                    FONT_TINY,
                    ink,
                    DT_CENTER | DT_VCENTER,
                    &label,
                );
            }
        }
    }

    fn draw_boss_history(
        &self,
        frame: &Frame,
        run: Option<&Run>,
        history: Option<&FightGroup>,
        text_x: i32,
    ) {
        let Some(group) = history else {
            return self.draw_boss_run_result(frame, run, text_x);
        };
        self.text(
            (text_x, 88, MARGIN + 226 - text_x),
            FONT_BOSS,
            TEXT,
            DT_LEFT,
            &if group.is_stage() {
                Cow::Borrowed(stage_name(group.name))
            } else {
                boss_name(base_name(group.name))
            },
        );
        self.text(
            (MARGIN + 12, 114, CONTENT_WIDTH - 24),
            FONT_LABEL,
            DIM,
            DT_LEFT,
            "RESULT",
        );
        if group.phase_count > 1 {
            let note = format!("{} phases", group.phase_count);
            self.text(
                (MARGIN + 12, 114, CONTENT_WIDTH - 24),
                FONT_TINY,
                DIM,
                DT_RIGHT,
                &note,
            );
        }
        let result = group.result();
        let color = match result {
            "lost" => DANGER,
            "killed" | "cleared" => GOOD,
            "unfinished" => DIM,
            _ => AMBER,
        };
        self.text(
            (MARGIN + 12, 128, CONTENT_WIDTH - 24),
            FONT_BOSS,
            color,
            DT_LEFT,
            result,
        );
        let deaths: u32 = group.fights.iter().map(|fight| fight.deaths).sum();
        let mut right = format_duration(group.duration(frame.now));
        if deaths > 0 {
            right = format!("died {deaths}x   {right}");
        }
        self.text_in_bounds(
            (MARGIN + 12, 128, CONTENT_WIDTH - 24, 22),
            FONT_TINY,
            DIM,
            DT_RIGHT | DT_VCENTER,
            &right,
        );
    }

    fn draw_boss_run_result(&self, frame: &Frame, run: Option<&Run>, text_x: i32) {
        let Some(run) = run else {
            return self.text(
                (MARGIN + 12, 112, CONTENT_WIDTH - 24),
                FONT_BOSS,
                DIM,
                DT_LEFT,
                "no boss fights",
            );
        };
        self.text(
            (text_x, 88, MARGIN + 226 - text_x),
            FONT_BOSS,
            TEXT,
            DT_LEFT,
            stage_name(&run.stage),
        );
        self.text(
            (MARGIN + 12, 114, CONTENT_WIDTH - 24),
            FONT_LABEL,
            DIM,
            DT_LEFT,
            "RESULT",
        );
        let result = match run.end {
            Some(RunEnd::Left) => "left before a boss",
            Some(_) => "lobby before a boss",
            None => "no boss yet",
        };
        self.text(
            (MARGIN + 12, 128, CONTENT_WIDTH - 24),
            FONT_BOSS,
            DIM,
            DT_LEFT,
            result,
        );
        let duration = format_duration(
            run.end_timestamp
                .unwrap_or(frame.now)
                .saturating_sub(run.start_timestamp),
        );
        self.text_in_bounds(
            (MARGIN + 12, 128, CONTENT_WIDTH - 24, 22),
            FONT_TINY,
            DIM,
            DT_RIGHT | DT_VCENTER,
            &duration,
        );
    }

    pub(super) fn card_graph(
        &self,
        frame: &Frame,
        game_state: &GameState,
        history: Option<&FightGroup>,
        graph_y: i32,
        is_taken: bool,
    ) {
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
        let (graph_x, _, graph_width, graph_height) = GRAPH_BOUNDS;
        match shown {
            Some(group) if group.is_missed => {
                self.graph_well(graph_x, graph_y, graph_width, graph_height);
                self.text_in_bounds(
                    (graph_x, graph_y, graph_width, graph_height),
                    FONT_TINY,
                    DIM,
                    DT_CENTER | DT_VCENTER,
                    MISSED,
                );
            }
            Some(group) if is_taken => {
                self.graph(
                    graph_x,
                    graph_y,
                    graph_width,
                    graph_height,
                    &group.taken_graph(frame.now, GRAPH_COLUMNS),
                    DANGER,
                );
            }
            Some(group) => self.graph(
                graph_x,
                graph_y,
                graph_width,
                graph_height,
                &group.graph(frame.now, GRAPH_COLUMNS),
                AMBER,
            ),
            None if frame.is_live() => {
                self.graph_well(graph_x, graph_y, graph_width, graph_height);
                self.text_in_bounds(
                    (graph_x, graph_y, graph_width, graph_height),
                    FONT_TINY,
                    DIM,
                    DT_CENTER | DT_VCENTER,
                    "graph starts with the boss",
                );
            }
            None => {}
        }
    }
}
