mod animation;
mod archive;
mod log_window;
mod navigation;
mod party;
mod settings;
mod sound;
mod tick;

pub(crate) use settings::{WINDOW_STEPS, fit_scale};
pub(crate) use sound::DEFAULT_SOUND_VOLUME;

use crate::discord::{self, Link, Presence};
use crate::game::state::GameState;
use crate::history::History;
use crate::hud::flags::{Flag, Flags};
use crate::hud::render::{
    Environment, Hit, Info, LOG_HEIGHT, LOG_WIDTH, LOGICAL_WIDTH, LogHit, MAX_ALPHA, MAX_SCALE,
    MIN_ALPHA, MIN_SCALE, PARTY_HEIGHT, PARTY_WIDTH, PartyHit, Renderer, RunSync, is_tip_ready,
    main_logical_height,
};
use crate::hud::timeline::Filter;
use crate::update::Badge;
use crate::vr::VrOverlay;
use crate::vrchat::log::{LogWatch, log_directory};
use std::time::Instant;
use windows_sys::Win32::Foundation::HWND;

pub(crate) struct LogState {
    pub hwnd: HWND,
    pub dpi: u32,
    pub size: (i32, i32),
    pub renderer: Renderer,
    pub is_visible: bool,
    pub filter: Filter,
    pub scroll: f32,
    pub scroll_shown: f32,
    pub drag: Option<(i32, f32)>,
    pub hover: Option<LogHit>,
    pub hover_at: Option<Instant>,
    pub is_tracking: bool,
    pub alpha: u8,
    pub alpha_shown: u8,
    wheel_accumulator: i32,
    opened_at: Option<Instant>,
    thumb_progress: f32,
    thumb_seen: Option<Instant>,
    slide_at: Option<Instant>,
    rows: usize,
}

pub(crate) struct PartyWindow {
    pub hwnd: HWND,
    pub dpi: u32,
    pub size: (i32, i32),
    pub renderer: Renderer,
    pub(super) vr_renderer: Option<Renderer>,
    pub is_visible: bool,
    pub hover: Option<PartyHit>,
    pub hover_at: Option<Instant>,
    pub pressed: Option<PartyHit>,
    pub is_tracking: bool,
    pub alpha: u8,
    pub alpha_shown: u8,
    opened_at: Option<Instant>,
    copied_at: Option<Instant>,
    was_copied: bool,
    vr_rgba: Vec<u8>,
    last_tip: Option<PartyHit>,
}

pub(crate) struct App {
    pub flags: Flags,
    pub game_state: GameState,
    pub watch: LogWatch,
    archive: archive::Archive,
    pub renderer: Renderer,
    pub(super) vr_renderer: Option<Renderer>,
    pub main_size: (i32, i32),
    pub log: LogState,
    pub party_window: PartyWindow,
    pub(super) vr: VrOverlay,
    rgba: Vec<u8>,
    last_timestamp: u64,
    last_timestamp_at: Instant,
    last_rendered_now: u64,
    pub hover: Option<Hit>,
    pub hover_at: Option<Instant>,
    pub pressed: Option<Hit>,
    board_armed: Option<Instant>,
    pub board_status: u8,
    party: party::PartyState,
    pub(super) presence: Option<Presence>,
    pub(super) presence_at: Option<Instant>,
    link: Link,
    pub selected_run: Option<usize>,
    pub selected_group: Option<usize>,
    vrc_checked: Option<Instant>,
    last_environment: Option<Environment>,
    pub dpi: u32,
    pub scale: f32,
    pub scale_limit: f32,
    pub alpha: u8,
    pub split_top: usize,
    split_wheel_accumulator: i32,
    sound_wheel_accumulator: i32,
    music_wheel_accumulator: i32,
    split_seen: Option<(usize, usize)>,
    flash_at: Option<Instant>,
    warning_at: Option<Instant>,
    token_alerts_seen: u64,
    last_target_since: u64,
    progress_shown: f32,
    taken_flash_at: Option<Instant>,
    last_taken_sequence: u64,
    dps_shown: f32,
    fight_dps_shown: f32,
    taken_shown: f32,
    taken_rate_shown: f32,
    dead_since: Option<Instant>,
    last_tip: Option<Hit>,
    last_sync: RunSync,
    last_log_tip: Option<LogHit>,
    timer_ms: u32,
    badge: Badge,
    music: crate::music::Player,
    pub sound_volume: u8,
    pub music_volume: u8,
    last_music_track: Option<crate::music::VideoId>,
    last_music_cache_bytes: u64,
    could_reroll_music: bool,
    cutscene_clock: Option<(u64, u8, u64, Instant)>,
    last_fight_strike: Option<(u64, u64, u64)>,
}

fn start_flags() -> Flags {
    Flags::default()
        .with(Flag::Tracking, false)
        .with(Flag::Sound, true)
        .with(Flag::Music, false)
        .with(Flag::RedoneStageMusic, true)
        .with(Flag::Topmost, true)
        .with(Flag::Discord, false)
        .with(Flag::Usage, false)
        .with(Flag::UsageFailing, false)
        .with(Flag::Board, false)
        .with(Flag::BoardDeleting, false)
        .with(Flag::UsageAsk, false)
        .with(Flag::Party, false)
        .with(Flag::VrcRunning, true)
        .with(Flag::SettingsOpen, false)
        .with(Flag::Stages, false)
        .with(Flag::Primed, false)
        .with(Flag::WasDead, false)
        .with(Flag::PromptOpen, false)
}

fn default_log_state(dpi: u32) -> LogState {
    LogState {
        hwnd: std::ptr::null_mut(),
        dpi,
        size: (LOG_WIDTH, LOG_HEIGHT),
        renderer: Renderer::new(dpi, LOG_WIDTH, LOG_HEIGHT),
        is_visible: false,
        filter: Filter::All,
        scroll: 0.0,
        scroll_shown: 0.0,
        drag: None,
        hover: None,
        hover_at: None,
        is_tracking: false,
        alpha: 0,
        alpha_shown: 0,
        wheel_accumulator: 0,
        opened_at: None,
        thumb_progress: 0.0,
        thumb_seen: None,
        slide_at: None,
        rows: 0,
    }
}

fn default_party_window(dpi: u32) -> PartyWindow {
    PartyWindow {
        hwnd: std::ptr::null_mut(),
        dpi,
        size: (PARTY_WIDTH, PARTY_HEIGHT),
        renderer: Renderer::new(dpi, PARTY_WIDTH, PARTY_HEIGHT),
        vr_renderer: None,
        is_visible: false,
        hover: None,
        hover_at: None,
        pressed: None,
        is_tracking: false,
        alpha: 0,
        alpha_shown: 0,
        opened_at: None,
        copied_at: None,
        was_copied: false,
        vr_rgba: Vec::new(),
        last_tip: None,
    }
}

impl App {
    pub(crate) fn new(dpi: u32) -> Self {
        let flags = start_flags();
        let main_size = (LOGICAL_WIDTH, main_logical_height(flags.has(Flag::Music)));
        App {
            game_state: GameState::default(),
            watch: LogWatch::new(),
            archive: archive::Archive::default(),
            renderer: Renderer::for_main(dpi, flags.has(Flag::Music)),
            vr_renderer: None,
            main_size,
            log: default_log_state(dpi),
            party_window: default_party_window(dpi),
            vr: VrOverlay::new(),
            rgba: Vec::new(),
            last_timestamp: 0,
            last_timestamp_at: Instant::now(),
            last_rendered_now: 0,
            hover: None,
            hover_at: None,
            pressed: None,
            flags,
            board_armed: None,
            board_status: crate::board::OK,
            party: party::PartyState::new(),
            presence: None,
            presence_at: None,
            link: Link::Off,
            selected_run: None,
            selected_group: None,
            vrc_checked: None,
            last_environment: None,
            dpi,
            scale: 1.0,
            scale_limit: MAX_SCALE,
            alpha: MAX_ALPHA,
            split_top: 0,
            split_wheel_accumulator: 0,
            sound_wheel_accumulator: 0,
            music_wheel_accumulator: 0,
            split_seen: None,
            flash_at: None,
            warning_at: None,
            token_alerts_seen: 0,
            last_target_since: 0,
            progress_shown: 0.0,
            taken_flash_at: None,
            last_taken_sequence: 0,
            dps_shown: 0.0,
            fight_dps_shown: 0.0,
            taken_shown: 0.0,
            taken_rate_shown: 0.0,
            dead_since: None,
            last_tip: None,
            last_sync: RunSync::Idle,
            last_log_tip: None,
            timer_ms: 1000,
            badge: Badge::None,
            music: crate::music::Player::new(),
            sound_volume: DEFAULT_SOUND_VOLUME,
            music_volume: crate::music::DEFAULT_VOLUME,
            last_music_track: None,
            last_music_cache_bytes: 0,
            could_reroll_music: false,
            cutscene_clock: None,
            last_fight_strike: None,
        }
    }

    pub(crate) fn can_reroll_music(&self) -> bool {
        self.flags.has(Flag::Music) && self.music.can_reroll()
    }

    pub(crate) fn skip_music_track(&mut self) -> bool {
        if !self.flags.has(Flag::Music) || !self.music.reroll() {
            return false;
        }
        self.drive_music();
        true
    }

    pub(crate) fn rescale(&mut self) {
        let main_dpi = self.effective_dpi(self.dpi);
        let log_dpi = self.effective_dpi(self.log.dpi);
        let party_dpi = self.effective_dpi(self.party_window.dpi);
        self.renderer
            .resize(main_dpi, self.main_size.0, self.main_size.1);
        self.log
            .renderer
            .resize(log_dpi, self.log.size.0, self.log.size.1);
        self.party_window.renderer.resize(
            party_dpi,
            self.party_window.size.0,
            self.party_window.size.1,
        );
        self.vr_renderer = None;
        self.party_window.vr_renderer = None;
        self.rgba.clear();
        self.party_window.vr_rgba.clear();
    }

    pub(crate) fn alpha_byte(&self) -> u8 {
        crate::numeric::to_u8(u32::from(self.alpha) * 255 / 100)
    }

    pub(crate) fn is_update_ready(&self) -> bool {
        matches!(self.badge, Badge::Ready(_) | Badge::Failed(_))
    }

    pub(crate) fn is_prompt_shown(&self) -> bool {
        self.flags.has(Flag::PromptOpen)
            && self.badge != Badge::None
            && self.game_state.boss.is_none()
    }

    pub(crate) fn can_restart(&self) -> bool {
        self.game_state.boss.is_none()
    }

    pub(crate) fn is_usage_prompt_shown(&self) -> bool {
        self.flags.has(Flag::UsageAsk) && !self.is_prompt_shown() && self.game_state.boss.is_none()
    }

    pub(crate) fn skip_update(&mut self) -> Option<String> {
        self.flags.set(Flag::PromptDue, false);
        self.flags.set(Flag::PromptOpen, false);
        let tag = crate::update::skip();
        self.badge = crate::update::badge();
        tag
    }

    pub(crate) fn set_history(&mut self, database: Option<History>) {
        self.archive.database = database;
    }

    pub(crate) fn backfill_history(&mut self) {
        let directory = log_directory();
        archive::backfill(
            &mut self.game_state,
            directory.as_deref(),
            self.archive.database.as_mut(),
        );
    }

    pub(crate) fn environment(&self) -> Environment {
        if !self.flags.has(Flag::VrcRunning) {
            Environment::NoVrchat
        } else if !self.game_state.is_in_ecliptica() {
            Environment::NotInWorld
        } else {
            Environment::InWorld
        }
    }

    pub(crate) fn is_hit_enabled(&self, hit: Hit) -> bool {
        if self.is_prompt_shown() {
            return match hit {
                Hit::UpdateNow => self.is_update_ready(),
                Hit::Close | Hit::Log | Hit::Pin | Hit::Party | Hit::UpdateLater => true,
                Hit::UpdateSkip => matches!(self.badge, Badge::Ready(_)),
                _ => false,
            };
        }
        if self.is_usage_prompt_shown() {
            return matches!(
                hit,
                Hit::Close | Hit::Log | Hit::Pin | Hit::Party | Hit::UsageYes | Hit::UsageNo
            );
        }
        match hit {
            Hit::Discord
            | Hit::Sound
            | Hit::SoundVolume
            | Hit::Music
            | Hit::MusicVolume
            | Hit::VrHand
            | Hit::VrPlace
            | Hit::Usage
            | Hit::Board
            | Hit::Support => self.flags.has(Flag::SettingsOpen),
            Hit::RedoneStageMusic => {
                self.flags.has(Flag::SettingsOpen) && self.flags.has(Flag::Music)
            }
            Hit::MusicCacheClear => {
                self.flags.has(Flag::SettingsOpen) && self.music.cache_bytes() > 0
            }
            Hit::BoardDelete => {
                self.flags.has(Flag::SettingsOpen) && !self.flags.has(Flag::BoardDeleting)
            }
            Hit::ScaleDown => {
                self.flags.has(Flag::SettingsOpen) && self.shown_scale() > MIN_SCALE + 0.001
            }
            Hit::ScaleUp => {
                self.flags.has(Flag::SettingsOpen) && self.shown_scale() < self.scale_max() - 0.001
            }
            Hit::AlphaDown => self.flags.has(Flag::SettingsOpen) && self.alpha > MIN_ALPHA,
            Hit::AlphaUp => self.flags.has(Flag::SettingsOpen) && self.alpha < MAX_ALPHA,
            Hit::WindowDown => {
                self.flags.has(Flag::SettingsOpen)
                    && self.game_state.effective_window() > WINDOW_STEPS[0]
            }
            Hit::WindowUp => {
                self.flags.has(Flag::SettingsOpen)
                    && self.game_state.effective_window() < WINDOW_STEPS[WINDOW_STEPS.len() - 1]
            }
            Hit::Info(
                Info::Dealt(_)
                | Info::DealtGraph
                | Info::LastKill
                | Info::Taken(_)
                | Info::TakenGraph
                | Info::LastHit
                | Info::Deaths
                | Info::TakenMore(_)
                | Info::TopAttacks,
            ) if self.should_show_stages() => false,
            Hit::Mute
            | Hit::FightPrevious
            | Hit::FightNext
            | Hit::Stages
            | Hit::Splits
            | Hit::Info(
                Info::Boss
                | Info::Result
                | Info::Pages
                | Info::Target
                | Info::Dealt(_)
                | Info::DealtGraph
                | Info::LastKill,
            ) if self.flags.has(Flag::SettingsOpen) => false,
            Hit::Info(info) if self.flags.has(Flag::SettingsOpen) && info.is_under_settings() => {
                false
            }
            Hit::Info(Info::Version) => !self.is_update_ready(),
            Hit::Info(Info::Pages) => !self.is_live() && self.viewed_group().is_some(),
            Hit::Info(info) if info.is_live_only() => self.is_live(),
            Hit::Info(info) if info.is_history_only() => !self.is_live(),
            Hit::Info(Info::MusicTrack) | Hit::MusicMute => self.flags.has(Flag::Music),
            Hit::Close | Hit::Log | Hit::Pin | Hit::Settings | Hit::Party | Hit::Info(_) => true,
            Hit::MusicSkip => self.can_reroll_music(),
            Hit::Update => self.badge != Badge::None,
            Hit::UpdateNow | Hit::UpdateLater | Hit::UpdateSkip | Hit::UsageYes | Hit::UsageNo => {
                false
            }
            Hit::Mute => self.is_live() && self.game_state.boss.is_some(),
            Hit::RunPrevious => self.viewed_page() > 0,
            Hit::RunNext => self.selected_run.is_some(),
            Hit::FightPrevious => self.current_group().is_some_and(|index| index > 0),
            Hit::FightNext => self.selected_group.is_some(),
            Hit::Stages => self.has_stages(),
            Hit::Splits => self.should_show_stages(),
        }
    }

    pub(crate) fn enabled_hit(&self, point_x: i32, point_y: i32) -> Option<Hit> {
        self.renderer
            .hit_test_where(point_x, point_y, |hit| self.is_hit_enabled(hit))
    }

    pub(crate) fn hover_hit(&self, point_x: i32, point_y: i32) -> Option<Hit> {
        let is_free = !self.is_prompt_shown() && !self.is_usage_prompt_shown();
        self.renderer.hit_test_where(point_x, point_y, |hit| {
            self.is_hit_enabled(hit)
                || (is_free
                    && ((hit == Hit::MusicSkip && self.flags.has(Flag::Music))
                        || (hit == Hit::MusicCacheClear && self.flags.has(Flag::SettingsOpen))))
        })
    }

    pub(crate) fn activate(&mut self, hit: Hit) -> bool {
        if let Some(handled) = self.activate_setting(hit) {
            return handled;
        }
        match hit {
            Hit::Mute | Hit::Sound => {
                self.flags.set(Flag::Sound, !self.flags.has(Flag::Sound));
                true
            }
            Hit::RunPrevious => self.run_previous(),
            Hit::RunNext => self.run_next(),
            Hit::FightPrevious => self.group_previous(),
            Hit::FightNext => self.group_next(),
            Hit::Log => {
                self.log_toggle();
                true
            }
            Hit::Pin => {
                self.flags
                    .set(Flag::Topmost, !self.flags.has(Flag::Topmost));
                true
            }
            Hit::Settings => {
                self.flags
                    .set(Flag::SettingsOpen, !self.flags.has(Flag::SettingsOpen));
                true
            }
            Hit::Stages => {
                self.flags.set(Flag::Stages, !self.flags.has(Flag::Stages));
                self.split_follow();
                true
            }
            Hit::Party => {
                self.party_toggle();
                true
            }
            Hit::ScaleDown => self.step_scale(-1.0),
            Hit::ScaleUp => self.step_scale(1.0),
            Hit::AlphaDown => self.step_alpha(false),
            Hit::AlphaUp => self.step_alpha(true),
            Hit::WindowDown => self.step_window(false),
            Hit::WindowUp => self.step_window(true),
            Hit::Update => {
                self.flags.set(Flag::PromptDue, false);
                self.flags.set(Flag::PromptOpen, true);
                true
            }
            Hit::UpdateLater => {
                self.flags.set(Flag::PromptOpen, false);
                true
            }
            Hit::UsageYes | Hit::UsageNo => {
                self.flags.set(Flag::UsageAsk, false);
                self.set_usage(hit == Hit::UsageYes);
                true
            }
            Hit::Close
            | Hit::UpdateNow
            | Hit::UpdateSkip
            | Hit::Splits
            | Hit::SoundVolume
            | Hit::MusicVolume
            | Hit::Info(_)
            | Hit::Discord
            | Hit::Music
            | Hit::RedoneStageMusic
            | Hit::MusicMute
            | Hit::MusicCacheClear
            | Hit::MusicSkip
            | Hit::VrHand
            | Hit::VrPlace
            | Hit::Usage
            | Hit::Board
            | Hit::BoardDelete
            | Hit::Support => false,
        }
    }

    fn feed_presence(&mut self, now: u64) {
        if !self.flags.has(Flag::Discord)
            || self
                .presence_at
                .is_some_and(|sent_at| sent_at.elapsed().as_millis() < 1000)
        {
            return;
        }
        self.presence_at = Some(Instant::now());
        let unix_now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs());
        let activity = if self.flags.has(Flag::VrcRunning) {
            discord::activity(&self.game_state, now, unix_now)
        } else {
            None
        };
        if let Some(presence) = self.presence.as_mut() {
            presence.show(activity);
        }
    }

    pub(crate) fn set_hover(&mut self, over: Option<Hit>) -> bool {
        if over == self.hover {
            return false;
        }
        self.hover = over;
        self.hover_at = over.map(|_| Instant::now());
        true
    }

    pub(crate) fn tip(&self) -> Option<Hit> {
        self.hover.filter(|_| is_tip_ready(self.hover_at))
    }
}
