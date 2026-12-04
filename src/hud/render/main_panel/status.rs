use super::super::Renderer;
use super::super::format::format_run_deaths;
use super::super::frame::{Environment, Frame};
use super::super::hit::Hit;
use super::super::layout::{CONTENT_WIDTH, LOGICAL_WIDTH, MARGIN, RUN_NEXT_HIT, RUN_PREVIOUS_HIT};
use super::super::theme::{
    ACCENT, AMBER, BACKGROUND, DANGER, DIM, FONT_BODY, FONT_LABEL, FONT_TINY, GLYPH_NEXT,
    GLYPH_PREVIOUS, GOOD, TEXT, mix,
};
use super::{STATUS_GAP, sync_tag};
use crate::game::event::format_clock;
use crate::game::names::{phase_name, stage_name};
use crate::game::run::RunEnd;
use crate::game::state::{GameState, Life, Mode};
use crate::hud::flags::Flag;
use std::fmt::Write as _;
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT, DT_VCENTER};

impl Renderer {
    pub(super) fn draw_status(&self, frame: &Frame, game_state: &GameState) {
        let now = frame.now;
        let is_in_world = frame.environment == Environment::InWorld;
        let (status, status_color) = match (frame.environment, &game_state.mode) {
            (Environment::NoVrchat, _) => ("VRChat is not running".to_string(), DIM),
            (Environment::NotInWorld, _) => ("waiting for you to join Ecliptica".to_string(), DIM),
            (_, Mode::Idle) if game_state.boss.is_some() => ("in a boss fight".to_string(), GOOD),
            (_, Mode::Idle) => ("in Ecliptica, waiting for a run".to_string(), DIM),
            (_, Mode::Lobby) => ("in lobby".to_string(), AMBER),
            (_, Mode::Intermission) => ("intermission".to_string(), ACCENT),
            (_, Mode::Stage) => (
                format!(
                    "{}   {}   {}",
                    stage_name(&game_state.stage),
                    phase_name(game_state.progress),
                    game_state.class
                ),
                GOOD,
            ),
        };
        let life = game_state.life(now);
        let mut right = 0;
        if !is_in_world {
        } else if let Some((tone, label)) = super::super::party_panel::dead_look(life) {
            let color = mix(mix(BACKGROUND, tone, 0.45), tone, frame.dead_pulse);
            self.text(
                (MARGIN, 28, CONTENT_WIDTH),
                FONT_BODY,
                color,
                DT_RIGHT,
                label,
            );
            right = self.unscale(self.text_width(FONT_BODY, label));
        } else {
            if let Some((got, total)) = game_state.tokens_shown() {
                let has_rune = game_state.level_tokens.iter().any(|token| token.0);
                let text = format!(
                    "{got}/{total} token{}{}",
                    if total == 1 { "" } else { "s" },
                    if has_rune { " +rune" } else { "" }
                );
                let color = if got == total {
                    GOOD
                } else if has_rune {
                    AMBER
                } else {
                    DIM
                };
                self.text_in_bounds(
                    (MARGIN, 28, CONTENT_WIDTH, 18),
                    FONT_TINY,
                    color,
                    DT_RIGHT | DT_VCENTER,
                    &text,
                );
                right = self.unscale(self.text_width(FONT_TINY, &text)) + STATUS_GAP;
            }
            if life == Life::OneLeft {
                let label = "LAST LIFE";
                self.text_in_bounds(
                    (MARGIN, 28, CONTENT_WIDTH - right, 18),
                    FONT_TINY,
                    AMBER,
                    DT_RIGHT | DT_VCENTER,
                    label,
                );
                right += self.unscale(self.text_width(FONT_TINY, label)) + STATUS_GAP;
            }
            right = right.saturating_sub(STATUS_GAP);
        }
        let room = if right > 0 {
            CONTENT_WIDTH - right - STATUS_GAP
        } else {
            CONTENT_WIDTH
        };
        self.text_in_bounds(
            (MARGIN, 28, room, 40),
            FONT_BODY,
            status_color,
            DT_LEFT,
            &status,
        );
        if is_in_world && game_state.mode == Mode::Stage {
            self.bar(MARGIN, 47, CONTENT_WIDTH, 4, frame.progress_shown, GOOD);
        }
    }

    pub(super) fn draw_run_pager(&self, frame: &Frame, game_state: &GameState) {
        let is_free = !frame.flags.has(Flag::PromptOpen) && !frame.flags.has(Flag::UsageAsk);
        self.glyph_button(
            RUN_PREVIOUS_HIT,
            frame
                .control(Hit::RunPrevious)
                .usable(is_free && frame.view_page > 0),
            GLYPH_PREVIOUS,
        );
        self.glyph_button(
            RUN_NEXT_HIT,
            frame
                .control(Hit::RunNext)
                .usable(is_free && frame.flags.has(Flag::RunSelected)),
            GLYPH_NEXT,
        );
        let tag = sync_tag(frame);
        let (run_label, run_color) = match frame.view_run {
            None if tag.is_some() => (format!("RUN {}/{}", frame.view_page + 1, frame.pages), DIM),
            None => (
                format!("RUN {}/{}   not started", frame.view_page + 1, frame.pages),
                DIM,
            ),
            Some(_) if frame.is_live() => {
                let mut label = format!("RUN {}/{}", frame.view_page + 1, frame.pages);
                if let Some(stage) = game_state.stage_number {
                    let _ = write!(label, "   stage {stage}");
                }
                (label, DIM)
            }
            Some(index) => match game_state.runs.get(index) {
                Some(run) => {
                    let (tag, color) = match run.end {
                        Some(RunEnd::Won) => ("WON", GOOD),
                        Some(RunEnd::Lost) => ("LOST", DANGER),
                        Some(RunEnd::Lobby) => ("ENDED", TEXT),
                        Some(RunEnd::Left) => ("LEFT", TEXT),
                        None => ("RUN", TEXT),
                    };
                    let mut label = format!(
                        "{} {}/{}   {}   {}",
                        tag,
                        index + 1,
                        frame.pages,
                        &format_clock(run.start_timestamp)[..5],
                        stage_name(&run.stage)
                    );
                    if let Some(stage) = run.stage_number {
                        let _ = write!(label, "   stage {stage}");
                    }
                    if run.deaths > 0 {
                        let _ = write!(label, "   {}", format_run_deaths(run.deaths));
                    }
                    (label, color)
                }
                None => (format!("RUN {}/{}", frame.view_page + 1, frame.pages), DIM),
            },
        };
        let tag = tag.filter(|_| frame.view_run.is_none() || frame.is_live());
        if let Some((tag, color)) = tag {
            let gap = "   ";
            let base = self.unscale(self.text_width(FONT_LABEL, &format!("{run_label}{gap}")));
            let full = base + self.unscale(self.text_width(FONT_LABEL, tag));
            let left = 44 + ((LOGICAL_WIDTH - 88 - full) / 2).max(0);
            self.text_in_bounds(
                (left, 54, base, 24),
                FONT_LABEL,
                run_color,
                DT_LEFT | DT_VCENTER,
                &run_label,
            );
            self.text_in_bounds(
                (left + base, 54, LOGICAL_WIDTH - 44 - left - base, 24),
                FONT_LABEL,
                color,
                DT_LEFT | DT_VCENTER,
                tag,
            );
            return;
        }
        self.text_in_bounds(
            (44, 54, LOGICAL_WIDTH - 88, 24),
            FONT_LABEL,
            run_color,
            DT_CENTER | DT_VCENTER,
            &run_label,
        );
    }
}
