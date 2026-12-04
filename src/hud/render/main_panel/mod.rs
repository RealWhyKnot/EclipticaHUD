use super::Renderer;
use super::format::{compact, format_animated, group_digits};
use super::frame::{Frame, RunSync};
use super::hit::{Hit, TooltipContext};
use super::layout::{
    BODY_OFFSET_Y, CLOSE_BUTTON, CONTENT_WIDTH, DISCORD_DOT, GRAPH_OFFSET_Y, LOG_BUTTON,
    LOGICAL_WIDTH, MARGIN, PARTY_BUTTON, PIN_BUTTON, SETTINGS_BUTTON, STAGES_BUTTON, UPDATE_HIT,
    footer_top,
};
use super::theme::{
    ACCENT, AMBER, BACKGROUND, DANGER, DIM, FONT_BIG, FONT_BODY, FONT_BOSS, FONT_LABEL, FONT_TINY,
    GLYPH_CLOSE, GLYPH_LOG, GLYPH_PARTY, GLYPH_PIN, GLYPH_SETTINGS, GLYPH_TABLE, GLYPH_UNPIN, GOOD,
    TEXT, ease_out_cubic, interpolate, mix,
};
use crate::discord::Link;
use crate::game::run::{Run, Tally};
use crate::game::state::{GameState, Mode};
use crate::hud::flags::{Flag, Flags};
use crate::update::{Badge, VERSION};
use crate::vr::VrStatus;
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT, DT_VCENTER, GdiFlush};

mod boss;
mod cards;
mod music_strip;
mod settings;
mod splits;
mod status;

const DASH: &str = "-";
pub(super) const SYNCING: &str = "syncing with party";
pub(super) const SYNCED: &str = "synced with party";

fn sync_tag(frame: &Frame) -> Option<(&'static str, u32)> {
    match frame.sync {
        RunSync::Waiting => Some((SYNCING, ACCENT)),
        RunSync::Done => Some((SYNCED, GOOD)),
        RunSync::Idle => None,
    }
}

pub(super) const MISSED: &str = "before you joined";
pub(super) const MISSED_FROM: &str = "result and time from your party";
pub(super) const COLUMN_WIDTH: i32 = (CONTENT_WIDTH - 24) / 3;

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

struct LiveTaken {
    first_label: String,
    first_value: String,
    second_label: &'static str,
    second_value: String,
    third_label: &'static str,
    third_value: String,
    third_color: u32,
    hits: String,
    big: String,
    average: String,
    attacks: Vec<Tally>,
    empty: &'static str,
}

const STATUS_GAP: i32 = 12;

impl LiveTaken {
    fn of(frame: &Frame, game_state: &GameState) -> Self {
        let now = frame.now;
        let window = format!("DTPS {}s", frame.window);
        let stats = &game_state.stage_stats;
        match live_kind(frame, game_state) {
            Live::PreBoss => LiveTaken {
                first_label: window,
                first_value: or_dash(frame, format_animated(frame.taken_shown)),
                second_label: "STAGE DTPS",
                second_value: group_digits(game_state.stage_taken_rate(now)),
                third_label: "STAGE TAKEN",
                third_value: group_digits(stats.taken),
                third_color: DANGER,
                hits: stats.hits.to_string(),
                big: stats.max_hit.to_string(),
                average: average_hit(stats.taken, stats.hits),
                attacks: stats.attacks.clone(),
                empty: "nothing has hit you this stage",
            },
            Live::Inter(run) => {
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
                    let formatted = if max_dealt >= 10_000_000 {
                        compact(u64::from(max_dealt))
                    } else {
                        group_digits(u64::from(max_dealt))
                    };
                    (formatted, AMBER)
                } else {
                    (DASH.to_string(), DIM)
                };
                LiveTaken {
                    first_label: "RUN DTPS".to_string(),
                    first_value: group_digits(run.taken() / active),
                    second_label: "RUN TAKEN",
                    second_value: group_digits(run.taken()),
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
            Live::Fight => LiveTaken {
                first_label: window,
                first_value: format_animated(frame.taken_shown),
                second_label: "FIGHT DTPS",
                second_value: format_animated(frame.taken_rate_shown),
                third_label: "FIGHT TAKEN",
                third_value: group_digits(game_state.fight_taken),
                third_color: DANGER,
                hits: game_state.fight_hits.to_string(),
                big: game_state.fight_max_hit.to_string(),
                average: average_hit(game_state.fight_taken, game_state.fight_hits),
                attacks: game_state.fight_attacks.clone(),
                empty: "nothing has hit you this fight",
            },
            Live::Idle => LiveTaken {
                first_label: window,
                first_value: or_dash(frame, format_animated(frame.taken_shown)),
                second_label: "FIGHT DTPS",
                second_value: DASH.to_string(),
                third_label: "FIGHT TAKEN",
                third_value: DASH.to_string(),
                third_color: DANGER,
                hits: DASH.to_string(),
                big: DASH.to_string(),
                average: DASH.to_string(),
                attacks: Vec::new(),
                empty: "attack breakdown starts with the next boss",
            },
        }
    }
}

pub(super) const SPLIT_COLUMNS: [(i32, i32, u32, &str); 5] = [
    (MARGIN + 12, 102, DT_LEFT, "STAGE"),
    (MARGIN + 116, 44, DT_RIGHT, "TIME"),
    (MARGIN + 162, 56, DT_RIGHT, "DEALT"),
    (MARGIN + 220, 50, DT_RIGHT, "TAKEN"),
    (MARGIN + 272, 48, DT_RIGHT, "MAX"),
];

pub(super) fn format_split(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

pub(super) const STRIP_LEFT: i32 = MARGIN + 12;
pub(super) const STRIP_TOP: i32 = 156;
pub(super) const STRIP_HEIGHT: i32 = 16;
pub(super) const STRIP_WIDTH: i32 = CONTENT_WIDTH - 24;
const STRIP_GAP: i32 = 4;
pub(super) const STRIP_MIN: i32 = 26;

pub(super) fn strip_layout(count: usize, current: usize) -> (std::ops::Range<usize>, i32) {
    let fit = crate::numeric::to_usize((STRIP_WIDTH + STRIP_GAP) / (STRIP_MIN + STRIP_GAP));
    let shown = count.min(fit).max(1);
    let start = current
        .saturating_sub(shown / 2)
        .min(count.saturating_sub(shown));
    let slots = crate::numeric::to_i32(shown);
    let slot_width = ((STRIP_WIDTH - STRIP_GAP * (slots - 1)) / slots).min(40);
    (start..(start + shown).min(count), slot_width)
}

impl Renderer {
    pub(crate) fn draw_main(&mut self, game_state: &GameState, frame: &Frame) {
        let history = frame
            .view_run
            .zip(frame.view_group)
            .and_then(|(run_index, group_index)| {
                game_state
                    .runs
                    .get(run_index)
                    .and_then(|run| run.page(group_index))
            });
        let is_music_on = frame.flags.has(Flag::Music);
        self.is_music_on = is_music_on;
        self.fill(0, 0, LOGICAL_WIDTH, self.logical_height, BACKGROUND);
        self.draw_titlebar(frame);
        self.shifted(BODY_OFFSET_Y, || {
            self.draw_status(frame, game_state);
            self.draw_run_pager(frame, game_state);
            self.draw_boss_card(frame, game_state, history.as_ref());
            if frame.flags.has(Flag::Stages) {
                self.draw_splits(frame, game_state);
            } else {
                self.draw_dealt_card(frame, game_state, history.as_ref());
            }
            if frame.flags.has(Flag::StagesButton) && !frame.flags.has(Flag::SettingsOpen) {
                let control = frame
                    .control(Hit::Stages)
                    .lit(frame.flags.has(Flag::Stages));
                self.glyph_button(STAGES_BUTTON, control, GLYPH_TABLE);
            }
        });
        if !frame.flags.has(Flag::Stages) {
            self.shifted(GRAPH_OFFSET_Y + BODY_OFFSET_Y, || {
                self.draw_taken_card(frame, game_state, history.as_ref());
            });
        }
        if frame.flags.has(Flag::SettingsOpen) {
            self.shifted(BODY_OFFSET_Y, || self.draw_settings(frame));
        }
        if is_music_on {
            self.draw_music_strip(frame);
        }
        self.draw_footer(frame);
        if frame.flags.has(Flag::PromptOpen) {
            self.draw_update_prompt(frame);
        } else if frame.flags.has(Flag::UsageAsk) {
            self.draw_usage_prompt(frame);
        }
        if frame.warning_progress < 1.0 {
            self.draw_token_warning(frame, game_state);
        }
        if let Some(hit) = frame.tip {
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
            self.tooltip(
                hit.bounds_for(is_music_on),
                &hit.tip(context),
                LOGICAL_WIDTH,
                self.logical_height,
            );
        }
        // SAFETY: GdiFlush takes no arguments and only waits for pending drawing.
        unsafe { GdiFlush() };
    }

    fn statistic(&self, top: i32, column: i32, label: &str, value: &str, color: u32) {
        let left = MARGIN + 12 + column * COLUMN_WIDTH;
        self.text((left, top, COLUMN_WIDTH), FONT_LABEL, DIM, DT_LEFT, label);
        self.text(
            (left, top + 16, COLUMN_WIDTH),
            FONT_BOSS,
            color,
            DT_LEFT,
            value,
        );
    }

    fn small_statistic(&self, top: i32, column: i32, label: &str, value: &str) {
        let left = MARGIN + 12 + column * COLUMN_WIDTH;
        self.text((left, top, COLUMN_WIDTH), FONT_LABEL, DIM, DT_LEFT, label);
        self.text(
            (left, top + 15, COLUMN_WIDTH),
            FONT_BODY,
            TEXT,
            DT_LEFT,
            value,
        );
    }

    fn draw_titlebar(&self, frame: &Frame) {
        self.text_in_bounds(
            (MARGIN, 8, CONTENT_WIDTH, 24),
            FONT_LABEL,
            ACCENT,
            DT_LEFT | DT_VCENTER,
            "ECLIPTICA HUD",
        );
        let is_free = !frame.flags.has(Flag::PromptOpen) && !frame.flags.has(Flag::UsageAsk);
        self.glyph_button(
            PARTY_BUTTON,
            frame
                .control(Hit::Party)
                .lit(frame.flags.has(Flag::PartyOpen)),
            GLYPH_PARTY,
        );
        self.glyph_button(
            SETTINGS_BUTTON,
            frame
                .control(Hit::Settings)
                .lit(frame.flags.has(Flag::SettingsOpen))
                .usable(is_free),
            GLYPH_SETTINGS,
        );
        self.glyph_button(
            PIN_BUTTON,
            frame.control(Hit::Pin),
            if frame.flags.has(Flag::Topmost) {
                GLYPH_PIN
            } else {
                GLYPH_UNPIN
            },
        );
        self.glyph_button(
            LOG_BUTTON,
            frame.control(Hit::Log).lit(frame.flags.has(Flag::LogOpen)),
            GLYPH_LOG,
        );
        self.glyph_button(CLOSE_BUTTON, frame.control(Hit::Close), GLYPH_CLOSE);
    }

    fn draw_footer(&self, frame: &Frame) {
        let footer_y = footer_top(frame.flags.has(Flag::Music)) + 6;
        let vr_color = match frame.vr {
            VrStatus::On => GOOD,
            VrStatus::Off => DIM,
            VrStatus::Failing => DANGER,
        };
        self.dot(MARGIN, footer_y + 4, 8, vr_color);
        self.text(
            (MARGIN + 14, footer_y, 80),
            FONT_TINY,
            DIM,
            DT_LEFT,
            "STEAMVR",
        );
        let log_color = if frame.flags.has(Flag::LogOk) {
            GOOD
        } else {
            AMBER
        };
        self.dot(MARGIN + 76, footer_y + 4, 8, log_color);
        self.text((MARGIN + 90, footer_y, 80), FONT_TINY, DIM, DT_LEFT, "LOG");
        let discord_color = match (frame.flags.has(Flag::Discord), frame.discord) {
            (false, _) | (true, Link::Off) => DIM,
            (true, Link::Waiting) => AMBER,
            (true, Link::Connected) => GOOD,
            (true, Link::Rejected) => DANGER,
        };
        let (discord_x, _, _, _) = DISCORD_DOT;
        self.dot(discord_x + 4, footer_y + 4, 8, discord_color);
        self.text(
            (discord_x + 18, footer_y, 60),
            FONT_TINY,
            DIM,
            DT_LEFT,
            "DISCORD",
        );
        let (utext, ucolor) = match &frame.update {
            Badge::Ready(_) if frame.flags.has(Flag::PromptOpen) => (VERSION.to_string(), DIM),
            Badge::None => (VERSION.to_string(), DIM),
            Badge::Ready(tag) => (format!("update {tag}"), ACCENT),
            Badge::Installing(_) => ("updating".to_string(), AMBER),
            Badge::Failed(_) => ("update failed".to_string(), DANGER),
        };
        if matches!(frame.update, Badge::Ready(_) | Badge::Installing(_))
            && !frame.flags.has(Flag::PromptOpen)
        {
            let color = if frame.is_hovered(Hit::Update) {
                TEXT
            } else {
                ucolor
            };
            let update_x = UPDATE_HIT.0;
            self.link(
                (
                    update_x,
                    footer_y - 3,
                    LOGICAL_WIDTH - MARGIN - update_x,
                    20,
                ),
                FONT_TINY,
                color,
                DT_RIGHT,
                &utext,
            );
        } else {
            self.text(
                (MARGIN, footer_y, CONTENT_WIDTH),
                FONT_TINY,
                ucolor,
                DT_RIGHT,
                &utext,
            );
        }
    }

    fn draw_token_warning(&self, frame: &Frame, game_state: &GameState) {
        let (got, total) = game_state.tokens_shown().unwrap_or((0, 0));
        let progress = frame.warning_progress;
        let slide_in = ease_out_cubic((progress / 0.08).min(1.0));
        let slide_out = ease_out_cubic(((progress - 0.88) / 0.12).max(0.0));
        let top = crate::numeric::to_i32(interpolate(-140.0, 96.0, slide_in) - slide_out * 236.0);
        let pulse = 0.5 + 0.5 * (progress * std::f32::consts::TAU * 3.0).sin();
        self.fill_rounded(
            MARGIN,
            top,
            CONTENT_WIDTH,
            128,
            10,
            mix(AMBER, TEXT, pulse * 0.6),
        );
        self.fill_rounded(
            MARGIN + 3,
            top + 3,
            CONTENT_WIDTH - 6,
            122,
            8,
            mix(BACKGROUND, AMBER, 0.18),
        );
        let centered = DT_CENTER | DT_VCENTER;
        self.text_in_bounds(
            (MARGIN, top + 14, CONTENT_WIDTH, 40),
            FONT_BIG,
            AMBER,
            centered,
            "COLLECT YOUR TOKENS",
        );
        let line = format!("{got}/{total} picked up");
        self.text_in_bounds(
            (MARGIN, top + 58, CONTENT_WIDTH, 28),
            FONT_BOSS,
            TEXT,
            centered,
            &line,
        );
        let hint = "grab the rest before you summon the boss";
        self.text_in_bounds(
            (MARGIN, top + 88, CONTENT_WIDTH, 24),
            FONT_BODY,
            DIM,
            centered,
            hint,
        );
    }
}
