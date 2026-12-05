use std::borrow::Cow;
use std::fmt::Write as _;

use super::css_hex;
use super::engine::escape_html;
use super::format::{compact, format_animated, group_digits};
use super::frame::{Frame, RunSync};
use super::hit::{Hit, TooltipContext};
use super::icons::{ICON_CLOSE, ICON_LOG, ICON_PARTY, ICON_PIN, ICON_SETTINGS, ICON_UNPIN};
#[cfg(test)]
use super::layout::CONTENT_WIDTH;
use super::layout::MUSIC_STRIP_EXTRA;
use super::prompt::{write_update_prompt_html, write_usage_prompt_html};
use super::theme::{ACCENT, AMBER, BACKGROUND, GOOD, TEXT, ease_out_cubic, interpolate, mix};
use crate::discord::Link;
use crate::game::run::{Run, Tally};
use crate::game::state::{GameState, Mode};
use crate::hud::flags::{Flag, Flags};
use crate::update::{Badge, VERSION};
use crate::vr::VrStatus;

mod boss;
mod cards;
mod music_strip;
mod settings;
mod splits;
mod status;

pub(crate) use splits::splits_visible_rows;

const DASH: &str = "-";
pub(super) const SYNCING: &str = "syncing with party";
pub(super) const SYNCED: &str = "synced with party";

pub(super) fn sync_tag(frame: &Frame) -> Option<(&'static str, u32)> {
    match frame.sync {
        RunSync::Waiting => Some((SYNCING, ACCENT)),
        RunSync::Done => Some((SYNCED, GOOD)),
        RunSync::Idle => None,
    }
}

pub(super) const MISSED: &str = "before you joined";
pub(super) const MISSED_FROM: &str = "result and time from your party";

#[derive(Clone, Copy)]
pub(super) struct CardLayout {
    pub logical_width: i32,
    pub logical_height: i32,
    pub is_music_on: bool,
}

impl CardLayout {
    pub(super) const fn is_narrow(self) -> bool {
        self.logical_width <= 340
    }

    pub(super) const fn is_wide(self) -> bool {
        self.logical_width >= 540
    }

    pub(super) const fn is_graph_grow(self) -> bool {
        self.logical_height > 640 || self.logical_width >= 540
    }

    pub(super) fn max_attacks(self) -> usize {
        let effective_height = if self.is_music_on {
            self.logical_height - MUSIC_STRIP_EXTRA
        } else {
            self.logical_height
        };
        let wide_bonus = if self.is_wide() { 140 } else { 0 };
        let budget = effective_height + wide_bonus;
        if budget < 540 {
            1
        } else if budget < 620 {
            2
        } else {
            crate::numeric::to_usize(((budget - 570) / 24).clamp(3, 12))
        }
    }
}

enum Live<'run> {
    PreBoss,
    Inter(&'run Run),
    Fight,
    Idle,
}

fn live_kind<'state>(frame: &Frame, game_state: &'state GameState) -> Live<'state> {
    if !frame.is_live() || frame.is_empty() {
        return Live::Idle;
    }
    if game_state.is_pre_boss() {
        Live::PreBoss
    } else if let (Mode::Intermission, Some(run)) = (&game_state.mode, game_state.live_run()) {
        Live::Inter(run)
    } else if game_state.boss.is_some() {
        Live::Fight
    } else {
        Live::Idle
    }
}

fn or_dash(frame: &Frame, text: String) -> String {
    if frame.is_empty() {
        DASH.to_string()
    } else {
        text
    }
}

fn or_none(value: u64) -> String {
    if value > 0 {
        value.to_string()
    } else {
        DASH.to_string()
    }
}

fn average_hit(taken: u64, hits: u32) -> String {
    if hits > 0 {
        (taken / u64::from(hits)).to_string()
    } else {
        DASH.to_string()
    }
}

pub(super) fn format_stat_number(value: u64, is_narrow: bool) -> String {
    let threshold = if is_narrow { 100_000 } else { 10_000_000 };
    if value >= threshold {
        compact(value)
    } else {
        group_digits(value)
    }
}

pub(super) fn format_rate_number(value: u64, is_narrow: bool) -> String {
    if is_narrow && value >= 100_000 {
        compact(value)
    } else {
        value.to_string()
    }
}

pub(super) fn format_animated_stat(value: f32, is_narrow: bool) -> String {
    if is_narrow {
        let rounded = crate::numeric::to_u64(value.max(0.0).round());
        if rounded >= 100_000 {
            return compact(rounded);
        }
    }
    format_animated(value)
}

struct LiveTaken {
    first_label: String,
    first_value: String,
    second_label: &'static str,
    second_value: String,
    third_label: &'static str,
    third_value: String,
    third_color: &'static str,
    hits: String,
    big: String,
    average: String,
    attacks: Vec<Tally>,
    empty: &'static str,
}

impl LiveTaken {
    fn of(frame: &Frame, game_state: &GameState, is_narrow: bool) -> Self {
        let now = frame.now;
        let window = format!("DTPS {}s", frame.window);
        let stats = &game_state.stage_stats;
        match live_kind(frame, game_state) {
            Live::PreBoss => Self {
                first_label: window,
                first_value: or_dash(frame, format_animated_stat(frame.taken_shown, is_narrow)),
                second_label: "STAGE DTPS",
                second_value: format_stat_number(game_state.stage_taken_rate(now), is_narrow),
                third_label: "STAGE TAKEN",
                third_value: format_stat_number(stats.taken, is_narrow),
                third_color: "ink-danger",
                hits: stats.hits.to_string(),
                big: stats.max_hit.to_string(),
                average: average_hit(stats.taken, stats.hits),
                attacks: stats.attacks.clone(),
                empty: "nothing has hit you this stage",
            },
            Live::Inter(run) => Self::intermission(run, game_state, now, is_narrow),
            Live::Fight => Self {
                first_label: window,
                first_value: format_animated_stat(frame.taken_shown, is_narrow),
                second_label: "FIGHT DTPS",
                second_value: format_animated_stat(frame.taken_rate_shown, is_narrow),
                third_label: "FIGHT TAKEN",
                third_value: format_stat_number(game_state.fight_taken, is_narrow),
                third_color: "ink-danger",
                hits: game_state.fight_hits.to_string(),
                big: game_state.fight_max_hit.to_string(),
                average: average_hit(game_state.fight_taken, game_state.fight_hits),
                attacks: game_state.fight_attacks.clone(),
                empty: "nothing has hit you this fight",
            },
            Live::Idle => Self {
                first_label: window,
                first_value: or_dash(frame, format_animated_stat(frame.taken_shown, is_narrow)),
                second_label: "FIGHT DTPS",
                second_value: DASH.to_string(),
                third_label: "FIGHT TAKEN",
                third_value: DASH.to_string(),
                third_color: "ink-danger",
                hits: DASH.to_string(),
                big: DASH.to_string(),
                average: DASH.to_string(),
                attacks: Vec::new(),
                empty: "attack breakdown starts with the next boss",
            },
        }
    }

    fn intermission(run: &Run, game_state: &GameState, now: u64, is_narrow: bool) -> Self {
        let active = run.active_secs(now).max(1);
        let max_dealt = run
            .fights
            .iter()
            .map(|fight| fight.max_dealt)
            .chain(run.stages.iter().map(|stage| stage.max_dealt))
            .max()
            .unwrap_or(0)
            .max(game_state.fight_max_dealt);
        let (third_value, third_color) = if max_dealt > 0 {
            (
                format_stat_number(u64::from(max_dealt), is_narrow),
                "ink-amber",
            )
        } else {
            (DASH.to_string(), "ink-dim")
        };
        Self {
            first_label: "RUN DTPS".to_string(),
            first_value: format_stat_number(run.taken() / active, is_narrow),
            second_label: "RUN TAKEN",
            second_value: format_stat_number(run.taken(), is_narrow),
            third_label: "MAX HIT",
            third_value,
            third_color,
            hits: run.hit_count().to_string(),
            big: run.max_hit().to_string(),
            average: average_hit(run.taken(), run.hit_count()),
            attacks: run.attacks(),
            empty: "nothing has hit you this run",
        }
    }
}

pub(super) fn format_split(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

#[cfg(test)]
pub(super) const STRIP_WIDTH: i32 = CONTENT_WIDTH - 24;
const STRIP_GAP: i32 = 4;
pub(super) const STRIP_MIN: i32 = 26;

pub(super) fn strip_layout_for(
    count: usize,
    current: usize,
    available_width: i32,
) -> (std::ops::Range<usize>, i32) {
    let width = available_width.max(STRIP_MIN);
    let fit = crate::numeric::to_usize((width + STRIP_GAP) / (STRIP_MIN + STRIP_GAP)).max(1);
    let shown = count.min(fit).max(1);
    let start = current
        .saturating_sub(shown / 2)
        .min(count.saturating_sub(shown));
    let slots = crate::numeric::to_i32(shown);
    let slot_width = ((width - STRIP_GAP * (slots - 1)) / slots).min(40);
    (start..(start + shown).min(count), slot_width)
}

#[cfg(test)]
pub(super) fn strip_layout(count: usize, current: usize) -> (std::ops::Range<usize>, i32) {
    strip_layout_for(count, current, STRIP_WIDTH)
}

pub(super) fn render_main_html(
    state: &GameState,
    frame: &Frame,
    logical_width: i32,
    logical_height: i32,
) -> (String, Option<(String, String)>) {
    let history = frame
        .view_run
        .zip(frame.view_group)
        .and_then(|(run_index, group_index)| {
            state
                .runs
                .get(run_index)
                .and_then(|run| run.page(group_index))
        });
    let is_music_on = frame.flags.has(Flag::Music);
    let layout = CardLayout {
        logical_width,
        logical_height,
        is_music_on,
    };
    let mut out = String::with_capacity(8192);
    if is_music_on {
        out.push_str("<div class=\"hud-shell has-music\">");
    } else {
        out.push_str("<div class=\"hud-shell\">");
    }
    write_titlebar_html(&mut out, frame);
    out.push_str("<div class=\"hud-body\">");
    status::write_status_html(&mut out, frame, state);
    status::write_run_pager_html(&mut out, frame, state);
    boss::write_boss_card_html(&mut out, frame, state, history.as_ref(), logical_width);
    if frame.flags.has(Flag::Stages) {
        splits::write_splits_html(&mut out, frame, state, logical_width, logical_height);
    } else {
        out.push_str("<div class=\"metrics-grid\">");
        cards::write_dealt_card_html(&mut out, frame, state, history.as_ref(), layout);
        cards::write_taken_card_html(&mut out, frame, state, history.as_ref(), layout);
        out.push_str("</div>");
    }
    out.push_str("</div>");
    if is_music_on {
        music_strip::write_music_strip_html(&mut out, frame);
    }
    write_footer_html(&mut out, frame, logical_width);
    if frame.flags.has(Flag::SettingsOpen) {
        settings::write_settings_html(&mut out, frame);
    }
    if frame.flags.has(Flag::PromptOpen) {
        write_update_prompt_html(&mut out, frame);
    } else if frame.flags.has(Flag::UsageAsk) {
        write_usage_prompt_html(&mut out, frame);
    }
    if frame.warning_progress < 1.0 {
        write_token_warning_html(&mut out, frame, state);
    }
    out.push_str(
        "<div class=\"resize-grip desktop-only\" aria-hidden=\"true\"><svg viewBox=\"0 0 10 10\" width=\"10\" height=\"10\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.2\" stroke-linecap=\"round\"><path d=\"M9 4L4 9M9 7.5L7.5 9\"/></svg></div></div>",
    );
    let tooltip = build_tooltip(frame, is_music_on);
    (out, tooltip)
}

fn write_titlebar_html(out: &mut String, frame: &Frame) {
    let is_free = !frame.flags.has(Flag::PromptOpen) && !frame.flags.has(Flag::UsageAsk);
    let party_class = frame
        .control(Hit::Party)
        .lit(frame.flags.has(Flag::PartyOpen))
        .class_name();
    let settings_class = frame
        .control(Hit::Settings)
        .lit(frame.flags.has(Flag::SettingsOpen))
        .usable(is_free)
        .class_name();
    let pin_class = frame.control(Hit::Pin).class_name();
    let (pin_icon, pin_aria) = if frame.flags.has(Flag::Topmost) {
        (ICON_PIN, "Unpin HUD from top")
    } else {
        (ICON_UNPIN, "Pin HUD on top")
    };
    let log_class = frame
        .control(Hit::Log)
        .lit(frame.flags.has(Flag::LogOpen))
        .class_name();
    let close_class = frame.control(Hit::Close).class_name();
    let _ = write!(
        out,
        "<div class=\"titlebar\"><span class=\"titlebar-title\">ECLIPTICA HUD</span><div class=\"titlebar-actions desktop-only\"><div id=\"hit-party\" data-hit=\"party\" class=\"btn btn-icon {party_class}\" aria-label=\"Shared damage\">{ICON_PARTY}</div><div id=\"hit-settings\" data-hit=\"settings\" class=\"btn btn-icon {settings_class}\" aria-label=\"Settings\">{ICON_SETTINGS}</div><div id=\"hit-pin\" data-hit=\"pin\" class=\"btn btn-icon {pin_class}\" aria-label=\"{pin_aria}\">{pin_icon}</div><div id=\"hit-log\" data-hit=\"log\" class=\"btn btn-icon {log_class}\" aria-label=\"Event log\">{ICON_LOG}</div><div id=\"hit-close\" data-hit=\"close\" class=\"btn btn-icon {close_class}\" aria-label=\"Close HUD\">{ICON_CLOSE}</div></div></div>"
    );
}

fn write_footer_html(out: &mut String, frame: &Frame, logical_width: i32) {
    let vr_dot = match frame.vr {
        VrStatus::On => "dot-good",
        VrStatus::Off => "dot-dim",
        VrStatus::Failing => "dot-danger",
    };
    let log_dot = if frame.flags.has(Flag::LogOk) {
        "dot-good"
    } else {
        "dot-amber"
    };
    let discord_dot = match (frame.flags.has(Flag::Discord), frame.discord) {
        (false, _) | (true, Link::Off) => "dot-dim",
        (true, Link::Waiting) => "dot-amber",
        (true, Link::Connected) => "dot-good",
        (true, Link::Rejected) => "dot-danger",
    };
    let _ = write!(
        out,
        "<div class=\"footer\"><div class=\"footer-dots\"><span id=\"hit-info-vr\" data-hit=\"info-vr\" class=\"status-pill\"><span class=\"dot {vr_dot}\"></span><span>STEAMVR</span></span><span id=\"hit-info-log-dot\" data-hit=\"info-log-dot\" class=\"status-pill\"><span class=\"dot {log_dot}\"></span><span>LOG</span></span><span id=\"hit-info-discord\" data-hit=\"info-discord\" class=\"status-pill\"><span class=\"dot {discord_dot}\"></span><span>DISCORD</span></span></div>"
    );
    let (update_text, update_class) = match &frame.update {
        Badge::Ready(_) if frame.flags.has(Flag::PromptOpen) => (Cow::Borrowed(VERSION), "ink-dim"),
        Badge::None => (Cow::Borrowed(VERSION), "ink-dim"),
        Badge::Ready(_) if logical_width <= 340 => (Cow::Borrowed("update"), "ink-accent"),
        Badge::Ready(tag) => (Cow::Owned(format!("update {tag}")), "ink-accent"),
        Badge::Installing(_) => (Cow::Borrowed("updating"), "ink-amber"),
        Badge::Failed(_) if logical_width <= 340 => (Cow::Borrowed("retry"), "ink-danger"),
        Badge::Failed(_) => (Cow::Borrowed("update failed"), "ink-danger"),
    };
    if matches!(
        frame.update,
        Badge::Ready(_) | Badge::Installing(_) | Badge::Failed(_)
    ) && !frame.flags.has(Flag::PromptOpen)
    {
        let link_class = if frame.is_hovered(Hit::Update) {
            "ink-text"
        } else {
            update_class
        };
        let _ = write!(
            out,
            "<div id=\"hit-update\" data-hit=\"update\" class=\"footer-link desktop-only {link_class}\">"
        );
        escape_html(&update_text, out);
        out.push_str("</div>");
    } else {
        let _ = write!(
            out,
            "<div id=\"hit-info-version\" data-hit=\"info-version\" class=\"num {update_class}\" style=\"white-space:nowrap;flex-shrink:0;\">"
        );
        escape_html(&update_text, out);
        out.push_str("</div>");
    }
    out.push_str("</div>");
}

fn write_token_warning_html(out: &mut String, frame: &Frame, game_state: &GameState) {
    let (got, total) = game_state.tokens_shown().unwrap_or((0, 0));
    let progress = frame.warning_progress;
    let slide_in = ease_out_cubic((progress / 0.08).min(1.0));
    let slide_out = ease_out_cubic(((progress - 0.88) / 0.12).max(0.0));
    let top = crate::numeric::to_i32(interpolate(-140.0, 96.0, slide_in) - slide_out * 236.0);
    let pulse = 0.5 + 0.5 * (progress * std::f32::consts::TAU * 3.0).sin();
    let border_hex = css_hex(mix(AMBER, TEXT, pulse * 0.6));
    let fill_hex = css_hex(mix(BACKGROUND, AMBER, 0.18));
    let _ = write!(
        out,
        "<div class=\"token-banner\" style=\"top:{top}px;border-color:{border_hex};background:{fill_hex};\"><div class=\"t-hero ink-amber\">COLLECT YOUR TOKENS</div><div class=\"t-boss ink-text num\">{got}/{total} picked up</div><div class=\"t-body ink-dim\">grab the rest before you summon the boss</div></div>"
    );
}

fn build_tooltip(frame: &Frame, is_music_on: bool) -> Option<(String, String)> {
    let hit = frame.tip?;
    let context = TooltipContext {
        flags: Flags::default()
            .with(Flag::Live, frame.is_live())
            .with(Flag::Topmost, frame.flags.has(Flag::Topmost))
            .with(Flag::Sound, frame.flags.has(Flag::Sound))
            .with(Flag::LogOpen, frame.flags.has(Flag::LogOpen))
            .with(Flag::Discord, frame.flags.has(Flag::Discord))
            .with(Flag::Usage, frame.flags.has(Flag::Usage))
            .with(Flag::UsageFailing, frame.flags.has(Flag::UsageFailing))
            .with(Flag::Board, frame.flags.has(Flag::Board))
            .with(Flag::PartyOpen, frame.flags.has(Flag::PartyOpen))
            .with(Flag::Stages, frame.flags.has(Flag::Stages))
            .with(Flag::Music, is_music_on)
            .with(Flag::MusicFailing, frame.flags.has(Flag::MusicFailing))
            .with(
                Flag::MusicDeviceFailing,
                frame.flags.has(Flag::MusicDeviceFailing),
            )
            .with(Flag::MusicMuted, frame.flags.has(Flag::MusicMuted))
            .with(Flag::MusicLoading, frame.flags.has(Flag::MusicLoading))
            .with(Flag::MusicReroll, frame.flags.has(Flag::MusicReroll)),
        board_status: frame.board_status,
        board_delete: frame.board_delete,
        music_track: frame.music_track,
        music_cache_bytes: frame.music_cache_bytes,
    };
    let text = hit.tip(context);
    if text.is_empty() {
        None
    } else {
        Some((format!("hit-{}", hit.attr_name()), text.into_owned()))
    }
}
