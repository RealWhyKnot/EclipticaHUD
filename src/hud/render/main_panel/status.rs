use std::fmt::Write as _;

use super::super::css_hex;
use super::super::engine::escape_html;
use super::super::format::format_run_deaths;
use super::super::frame::{Environment, Frame};
use super::super::hit::Hit;
use super::super::icons::{ICON_NEXT, ICON_PREV};
use super::super::theme::{BACKGROUND, mix};
use super::sync_tag;
use crate::game::event::format_clock;
use crate::game::names::{phase_name, stage_name};
use crate::game::run::RunEnd;
use crate::game::state::{GameState, Life, Mode};
use crate::hud::flags::Flag;

pub(super) fn write_status_html(out: &mut String, frame: &Frame, game_state: &GameState) {
    let now = frame.now;
    let is_in_world = frame.environment == Environment::InWorld;
    let (status, status_class) = match (frame.environment, &game_state.mode) {
        (Environment::NoVrchat, _) => ("VRChat is not running".to_string(), "ink-dim"),
        (Environment::NotInWorld, _) => {
            ("waiting for you to join Ecliptica".to_string(), "ink-dim")
        }
        (_, Mode::Idle) if game_state.boss.is_some() => ("in a boss fight".to_string(), "ink-good"),
        (_, Mode::Idle) => ("in Ecliptica, waiting for a run".to_string(), "ink-dim"),
        (_, Mode::Lobby) => ("in lobby".to_string(), "ink-amber"),
        (_, Mode::Intermission) => ("intermission".to_string(), "ink-accent"),
        (_, Mode::Stage) => (
            format!(
                "{}   {}   {}",
                stage_name(&game_state.stage),
                phase_name(game_state.progress),
                game_state.class
            ),
            "ink-good",
        ),
    };
    let _ = write!(
        out,
        "<div class=\"status-block\"><div id=\"hit-info-status\" data-hit=\"info-status\" class=\"status-row\"><div class=\"status-main {status_class}\" style=\"white-space:pre;\">"
    );
    escape_html(&status, out);
    out.push_str("</div>");
    if is_in_world {
        write_status_meta_html(out, frame, game_state, now);
    }
    out.push_str("</div>");
    if is_in_world && game_state.mode == Mode::Stage {
        let shown = if frame.progress_shown.is_finite() {
            frame.progress_shown
        } else {
            0.0
        };
        let pct = shown.clamp(0.0, 1.0) * 100.0;
        let _ = write!(
            out,
            "<div id=\"hit-info-progress\" data-hit=\"info-progress\" class=\"progress-track\"><div class=\"progress-fill\" style=\"width:{pct:.1}%;\"></div></div>"
        );
    }
    out.push_str("</div>");
}

fn write_status_meta_html(out: &mut String, frame: &Frame, game_state: &GameState, now: u64) {
    let life = game_state.life(now);
    if let Some((tone, label)) = super::super::party_panel::dead_look(life) {
        let color = css_hex(mix(mix(BACKGROUND, tone, 0.45), tone, frame.dead_pulse));
        let _ = write!(
            out,
            "<div class=\"status-meta\"><span class=\"t-body\" style=\"color:{color};\">"
        );
        escape_html(label, out);
        out.push_str("</span></div>");
        return;
    }
    let tokens = game_state.tokens_shown();
    let is_last_life = life == Life::OneLeft;
    if !is_last_life && tokens.is_none() {
        return;
    }
    out.push_str("<div class=\"status-meta\">");
    if is_last_life {
        out.push_str("<span class=\"t-tiny ink-amber\">LAST LIFE</span>");
    }
    if let Some((got, total)) = tokens {
        let has_rune = game_state.level_tokens.iter().any(|token| token.0);
        let color_class = if got == total {
            "ink-good"
        } else if has_rune {
            "ink-amber"
        } else {
            "ink-dim"
        };
        let suffix = if total == 1 { "" } else { "s" };
        let rune = if has_rune { " +rune" } else { "" };
        let _ = write!(
            out,
            "<span class=\"t-tiny {color_class}\">{got}/{total} token{suffix}{rune}</span>"
        );
    }
    out.push_str("</div>");
}

pub(super) fn write_run_pager_html(out: &mut String, frame: &Frame, game_state: &GameState) {
    let is_free = !frame.flags.has(Flag::PromptOpen) && !frame.flags.has(Flag::UsageAsk);
    let prev_class = frame
        .control(Hit::RunPrevious)
        .usable(is_free && frame.view_page > 0)
        .class_name();
    let next_class = frame
        .control(Hit::RunNext)
        .usable(is_free && frame.flags.has(Flag::RunSelected))
        .class_name();
    let tag = sync_tag(frame);
    let (run_label, run_color_class) = match frame.view_run {
        None if tag.is_some() => (
            format!("RUN {}/{}", frame.view_page + 1, frame.pages),
            "ink-dim",
        ),
        None => (
            format!("RUN {}/{}   not started", frame.view_page + 1, frame.pages),
            "ink-dim",
        ),
        Some(_) if frame.is_live() => {
            let mut label = format!("RUN {}/{}", frame.view_page + 1, frame.pages);
            if let Some(stage) = game_state.stage_number {
                let _ = write!(label, "   stage {stage}");
            }
            (label, "ink-dim")
        }
        Some(index) => match game_state.runs.get(index) {
            Some(run) => {
                let (end_tag, color_class) = match run.end {
                    Some(RunEnd::Won) => ("WON", "ink-good"),
                    Some(RunEnd::Lost) => ("LOST", "ink-danger"),
                    Some(RunEnd::Lobby) => ("ENDED", "ink-text"),
                    Some(RunEnd::Left) => ("LEFT", "ink-text"),
                    None => ("RUN", "ink-text"),
                };
                let clock = format_clock(run.start_timestamp);
                let short_clock = clock.get(..5).unwrap_or(&clock);
                let mut label = format!(
                    "{end_tag} {}/{}   {short_clock}   {}",
                    index + 1,
                    frame.pages,
                    stage_name(&run.stage)
                );
                if let Some(stage) = run.stage_number {
                    let _ = write!(label, "   stage {stage}");
                }
                if run.deaths > 0 {
                    let _ = write!(label, "   {}", format_run_deaths(run.deaths));
                }
                (label, color_class)
            }
            None => (
                format!("RUN {}/{}", frame.view_page + 1, frame.pages),
                "ink-dim",
            ),
        },
    };
    let live_tag = tag.filter(|_| frame.view_run.is_none() || frame.is_live());
    let _ = write!(
        out,
        "<div class=\"run-pager\"><div id=\"hit-run-prev\" data-hit=\"run-prev\" class=\"btn btn-icon {prev_class}\" aria-label=\"Previous run\">{ICON_PREV}</div><div id=\"hit-info-run-row\" data-hit=\"info-run-row\" class=\"run-pager-label {run_color_class}\" style=\"white-space:pre;\">"
    );
    escape_html(&run_label, out);
    if let Some((tag_text, tag_color)) = live_tag {
        let hex = css_hex(tag_color);
        let _ = write!(out, "   <span style=\"color:{hex};\">{tag_text}</span>");
    }
    let _ = write!(
        out,
        "</div><div id=\"hit-run-next\" data-hit=\"run-next\" class=\"btn btn-icon {next_class}\" aria-label=\"Next run\">{ICON_NEXT}</div></div>"
    );
}
