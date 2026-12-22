use super::App;
use super::animation::{
    ANIMATION_MS, DELETE_ARM, FADE_MS, FLASH_MS, SLIDE_MS, TAKEN_FLASH_MS, THUMB_HOLD_MS, WARN_MS,
    approach, approach_rate, timed,
};
use super::sound::{BLIP, TOKENS, YOU, play};
use crate::discord;
use crate::hud::flags::{Flag, Flags};
use crate::hud::render::{
    Environment, Frame, LOGICAL_WIDTH, LogHit, Renderer, main_logical_height,
};
use crate::update;
use std::time::Instant;

#[derive(Clone, Copy)]
pub(crate) struct Redraw {
    pub is_main_dirty: bool,
    pub is_log_dirty: bool,
    pub is_party_dirty: bool,
}

pub(crate) struct Tick {
    pub redraw: Redraw,
    pub timer_ms: Option<u32>,
    pub should_quit: bool,
}

const VRC_CHECK_SECS: u64 = 2;
const LIVE_MUSIC_POLL_MS: u32 = 150;
const CUTSCENE_MUSIC_POLL_MS: u32 = 40;

impl App {
    pub(super) fn now(&self) -> u64 {
        if self.environment() == Environment::InWorld {
            self.last_timestamp + self.last_timestamp_at.elapsed().as_secs()
        } else {
            self.last_timestamp
        }
    }

    pub(super) fn now_ms(&self) -> u64 {
        let base_ms = self.last_timestamp.saturating_mul(1000);
        if self.environment() == Environment::InWorld {
            let elapsed_ms =
                u64::try_from(self.last_timestamp_at.elapsed().as_millis()).unwrap_or(u64::MAX);
            base_ms.saturating_add(elapsed_ms)
        } else {
            base_ms
        }
    }

    fn frame_flags(&self, environment: Environment) -> Flags {
        Flags::default()
            .with(Flag::SettingsOpen, self.flags.has(Flag::SettingsOpen))
            .with(
                Flag::LogOk,
                environment != Environment::NoVrchat && self.watch.path.is_some(),
            )
            .with(Flag::LogOpen, self.log.is_visible)
            .with(Flag::PromptOpen, self.is_prompt_shown())
            .with(Flag::Sound, self.flags.has(Flag::Sound))
            .with(Flag::Topmost, self.flags.has(Flag::Topmost))
            .with(Flag::Discord, self.flags.has(Flag::Discord))
            .with(Flag::Usage, self.flags.has(Flag::Usage))
            .with(Flag::UsageFailing, self.flags.has(Flag::UsageFailing))
            .with(Flag::Board, self.flags.has(Flag::Board))
            .with(Flag::Music, self.flags.has(Flag::Music))
            .with(
                Flag::RedoneStageMusic,
                self.flags.has(Flag::RedoneStageMusic),
            )
            .with(Flag::MusicFailing, self.flags.has(Flag::MusicFailing))
            .with(
                Flag::MusicDeviceFailing,
                self.flags.has(Flag::MusicDeviceFailing),
            )
            .with(Flag::MusicMuted, self.flags.has(Flag::MusicMuted))
            .with(Flag::MusicLoading, self.flags.has(Flag::MusicLoading))
            .with(Flag::MusicReroll, self.can_reroll_music())
            .with(Flag::UsageAsk, self.is_usage_prompt_shown())
            .with(Flag::PartyOpen, self.party_window.is_visible)
            .with(Flag::RunSelected, self.selected_run.is_some())
            .with(Flag::GroupSelected, self.selected_group.is_some())
            .with(Flag::StagesButton, self.has_stages())
            .with(Flag::Stages, self.should_show_stages())
    }

    fn build_frame(&self, environment: Environment) -> Frame {
        let view_run = self.shown_run().map(|(index, _)| index);
        let view_group = self.viewed_group().map(|(index, _)| index);
        let (fight_strike, fight_non_strike) = self.frame_fight_strike(view_run, view_group);
        Frame {
            now: self.now(),
            environment,
            pages: self.pages(),
            view_page: self.viewed_page(),
            flags: self.frame_flags(environment),
            scale: self.shown_scale(),
            scale_max: self.scale_max(),
            alpha: self.alpha,
            sound_volume: self.sound_volume,
            music_volume: self.music_volume,
            window: self.game_state.effective_window(),
            flash_progress: timed(self.flash_at, FLASH_MS),
            taken_flash_progress: timed(self.taken_flash_at, TAKEN_FLASH_MS),
            warning_progress: timed(self.warning_at, WARN_MS),
            dead_pulse: self.dead_pulse(),
            hover: self.hover,
            pressed: self.pressed,
            tip: self.tip(),
            vr: self.vr.status(),
            progress_shown: self.progress_shown,
            dps_shown: self.dps_shown,
            fight_dps_shown: self.fight_dps_shown,
            taken_shown: self.taken_shown,
            taken_rate_shown: self.taken_rate_shown,
            update: self.badge.clone(),
            discord: self.link,
            board_status: self.board_status,
            board_name: self.game_state.me.clone(),
            board_delete: if self.flags.has(Flag::BoardDeleting) {
                crate::hud::render::DELETE_BUSY
            } else if self.board_armed.is_some() {
                crate::hud::render::DELETE_ARMED
            } else {
                0
            },
            view_run,
            view_group,
            group_pages: self.group_pages(),
            split_top: self.split_top,
            sync: self.run_sync(std::time::Instant::now()),
            music_track: self.last_music_track,
            music_cache_bytes: self.music.cache_bytes(),
            vr_config: self.vr.config(),
            fight_strike,
            fight_non_strike,
        }
    }

    fn vr_dimensions(&self) -> (u32, u32) {
        self.vr_renderer.as_ref().map_or((0, 0), |vr_renderer| {
            (
                vr_renderer.width.cast_unsigned(),
                vr_renderer.height.cast_unsigned(),
            )
        })
    }

    fn render_vr(&mut self, environment: Environment, mut frame: Frame) {
        let is_vr_visible = environment == Environment::InWorld;
        let alpha = f32::from(self.alpha) / 100.0;
        if self.vr.status() == crate::vr::VrStatus::Off {
            self.vr.submit(&crate::vr::Panel {
                rgba: &[],
                width: 0,
                height: 0,
                has_changed: false,
                is_visible: is_vr_visible,
                alpha,
                scale: self.scale,
            });
            if self.vr.status() == crate::vr::VrStatus::Off {
                return;
            }
        }
        let (vr_width, vr_height, has_vr_changed) = if is_vr_visible {
            let effective_dpi = self.effective_dpi(self.dpi);
            let is_music_on = self.flags.has(Flag::Music);
            let target_height = main_logical_height(is_music_on);
            let vr_renderer = self
                .vr_renderer
                .get_or_insert_with(|| Renderer::for_main(effective_dpi, is_music_on));
            if vr_renderer.dpi != effective_dpi
                || vr_renderer.logical_width() != LOGICAL_WIDTH
                || vr_renderer.logical_height() != target_height
            {
                vr_renderer.resize(effective_dpi, LOGICAL_WIDTH, target_height);
            }
            frame.hover = None;
            frame.pressed = None;
            frame.tip = None;
            let has_changed = vr_renderer.draw_main_vr(&self.game_state, &frame);
            let needs_copy = has_changed || self.rgba.is_empty();
            if needs_copy {
                vr_renderer.rgba(&mut self.rgba);
            }
            (
                vr_renderer.width.cast_unsigned(),
                vr_renderer.height.cast_unsigned(),
                needs_copy,
            )
        } else {
            let (width, height) = self.vr_dimensions();
            (width, height, false)
        };
        self.vr.submit(&crate::vr::Panel {
            rgba: &self.rgba,
            width: vr_width,
            height: vr_height,
            has_changed: has_vr_changed || self.vr.status() == crate::vr::VrStatus::Failing,
            is_visible: is_vr_visible,
            alpha,
            scale: self.scale,
        });
    }

    pub(crate) fn render(&mut self) {
        if self.flags.has(Flag::Stages) {
            self.split_track();
        }
        let environment = self.environment();
        let frame = self.build_frame(environment);
        self.last_rendered_now = frame.now;
        self.renderer.draw_main(&self.game_state, &frame);
        self.render_vr(environment, frame);
    }

    pub(crate) fn tick(&mut self) -> Tick {
        let has_rotated = self.pump_log();
        if self.game_state.fight_start != 0
            && (self.game_state.fight_strike > 0 || self.game_state.fight_non_strike > 0)
        {
            self.last_fight_strike = Some((
                self.game_state.fight_start,
                self.game_state.fight_strike,
                self.game_state.fight_non_strike,
            ));
        }
        let (environment, has_environment_changed) = self.poll_environment();
        let now = self.now();
        self.game_state.poll_token_alert(now);
        self.cue_effects();
        let has_music_changed = self.drive_music();
        let have_services_changed = self.poll_services(now);
        let has_party_changed = self.poll_party();
        let (is_party_animating, should_redraw_party) = self.tick_party(has_party_changed);
        let is_animating = self.animate(environment, now);
        let is_dead = self.dead_since.is_some();
        let tip = self.tip();
        let has_tip_changed = tip != self.last_tip;
        self.last_tip = tip;
        let sync = self.run_sync(std::time::Instant::now());
        let has_sync_changed = sync != self.last_sync;
        self.last_sync = sync;
        let should_redraw = has_tip_changed
            || has_sync_changed
            || self.game_state.has_changed
            || is_animating
            || (environment == Environment::InWorld
                && self.game_state.live_run().is_some()
                && (!self.flags.has(Flag::Music) || now != self.last_rendered_now))
            || have_services_changed
            || has_music_changed
            || has_environment_changed
            || is_dead != self.flags.has(Flag::WasDead);
        self.flags.set(Flag::WasDead, is_dead);

        let has_changed = self.game_state.has_changed;
        self.game_state.has_changed = false;
        let (is_log_animating, should_redraw_log) = if self.log.is_visible {
            self.tick_log(has_rotated || has_environment_changed || has_changed)
        } else {
            (false, false)
        };
        self.flags.set(Flag::Primed, true);
        if should_redraw {
            self.render();
        } else if environment == Environment::InWorld && self.rgba.is_empty() {
            let frame = self.build_frame(environment);
            self.render_vr(environment, frame);
        } else {
            let (vr_width, vr_height) = self.vr_dimensions();
            self.vr.submit(&crate::vr::Panel {
                rgba: &self.rgba,
                width: vr_width,
                height: vr_height,
                has_changed: environment == Environment::InWorld
                    && self.vr.status() == crate::vr::VrStatus::Failing,
                is_visible: environment == Environment::InWorld,
                alpha: f32::from(self.alpha) / 100.0,
                scale: self.scale,
            });
        }
        let want: u32 = if is_animating || is_log_animating || is_party_animating {
            ANIMATION_MS
        } else if environment == Environment::InWorld
            && self.flags.has(Flag::Music)
            && self.cutscene_clock.is_some()
        {
            CUTSCENE_MUSIC_POLL_MS
        } else if environment == Environment::InWorld && self.flags.has(Flag::Music) {
            LIVE_MUSIC_POLL_MS
        } else {
            1000
        };
        let timer_ms = (want != self.timer_ms).then_some(want);
        self.timer_ms = want;
        Tick {
            redraw: Redraw {
                is_main_dirty: should_redraw,
                is_log_dirty: should_redraw_log,
                is_party_dirty: should_redraw_party,
            },
            timer_ms,
            should_quit: update::is_restart_pending() && self.can_restart(),
        }
    }

    pub(crate) fn board_header(&self) -> crate::board::Header {
        let game_state = &self.game_state;
        crate::board::Header {
            name: game_state.me.clone().unwrap_or_default(),
            party: crate::numeric::to_u32(game_state.roster.len().max(1)),
            room: game_state
                .location
                .as_deref()
                .map_or_else(String::new, |location| {
                    crate::usage::hash(&["eboard room", location], 2)
                }),
            should_share_name: self.flags.has(Flag::Board),
            world_version: (game_state.world_version != 0).then_some(game_state.world_version),
            world_label: game_state.world_label.clone(),
            world_updated: game_state.world_updated.clone(),
        }
    }

    pub(super) fn frame_fight_strike(
        &self,
        view_run: Option<usize>,
        view_group: Option<usize>,
    ) -> (u64, u64) {
        if self.is_live() {
            if self.game_state.boss.is_some() {
                return (
                    self.game_state.fight_strike,
                    self.game_state.fight_non_strike,
                );
            }
            if let Some((start, strike, other)) = self.last_fight_strike
                && self.game_state.runs.last().is_some_and(|run| {
                    run.groups().last().is_some_and(|range| {
                        run.fights[range.start].start_timestamp == start
                            && run.fights[range.end - 1].is_lost
                    })
                })
            {
                return (strike, other);
            }
            return (0, 0);
        }
        if let Some((start, strike, other)) = self.last_fight_strike
            && let Some(group) = view_run
                .zip(view_group)
                .and_then(|(run_index, group_index)| {
                    self.game_state.runs[run_index].page(group_index)
                })
            && group.start == start
            && group.kill.is_none()
            && group.last.is_lost
        {
            return (strike, other);
        }
        (0, 0)
    }

    fn pump_log(&mut self) -> bool {
        let game_state = &mut self.game_state;
        let last_fight_strike = &mut self.last_fight_strike;
        let mut newest = 0u64;
        let mut kept = Vec::new();
        let has_rotated = self.watch.poll(|line| {
            if let Some((timestamp, lines)) = game_state.feed_kept(line) {
                newest = newest.max(timestamp);
                lines.push_to(timestamp, &mut kept);
                if game_state.fight_start != 0
                    && (game_state.fight_strike > 0 || game_state.fight_non_strike > 0)
                {
                    *last_fight_strike = Some((
                        game_state.fight_start,
                        game_state.fight_strike,
                        game_state.fight_non_strike,
                    ));
                }
            }
        });
        let watch = &self.watch;
        self.archive
            .flush(watch.path.as_deref(), watch.pass, &kept, newest);
        crate::board::feed(&kept, || self.board_header());
        if has_rotated {
            self.game_state.log_rotated();
        }
        self.archive.settle(self.game_state.live_run().is_some());
        if newest > self.last_timestamp {
            self.last_timestamp = newest;
            self.last_timestamp_at = Instant::now();
        }
        has_rotated
    }

    fn poll_environment(&mut self) -> (Environment, bool) {
        if cfg!(not(test))
            && self
                .vrc_checked
                .is_none_or(|checked| checked.elapsed().as_secs() >= VRC_CHECK_SECS)
        {
            self.vrc_checked = Some(Instant::now());
            self.flags
                .set(Flag::VrcRunning, crate::process::is_running("VRChat.exe"));
        }
        let environment = self.environment();
        let has_environment_changed = self
            .last_environment
            .is_some_and(|last| last != environment);
        self.last_environment = Some(environment);
        (environment, has_environment_changed)
    }

    fn cue_effects(&mut self) {
        if self.game_state.target_since != self.last_target_since {
            self.last_target_since = self.game_state.target_since;
            if self.game_state.target.is_some() {
                self.flash_at = Some(Instant::now());
                if self.flags.has(Flag::Sound) {
                    play(
                        if self.game_state.is_targeting_me() {
                            YOU
                        } else {
                            BLIP
                        },
                        self.sound_volume,
                    );
                }
            }
        }
        if self.game_state.token_alerts != self.token_alerts_seen {
            self.token_alerts_seen = self.game_state.token_alerts;
            if self.flags.has(Flag::Primed) {
                self.warning_at = Some(Instant::now());
                if self.flags.has(Flag::Sound) {
                    play(TOKENS, self.sound_volume);
                }
            }
        }
        let taken_seq = self
            .game_state
            .taken
            .back()
            .map_or(0, |entry| entry.sequence);
        if taken_seq != self.last_taken_sequence {
            self.last_taken_sequence = taken_seq;
            if self.flags.has(Flag::Primed) && taken_seq != 0 {
                self.taken_flash_at = Some(Instant::now());
            }
        }
    }

    fn poll_services(&mut self, now: u64) -> bool {
        self.feed_presence(now);
        let link = discord::link();
        let has_link_changed = link != self.link;
        self.link = link;
        let is_failing = self.flags.has(Flag::Usage)
            && crate::usage::IS_FAILING.load(std::sync::atomic::Ordering::Relaxed);
        let has_failing_changed = is_failing != self.flags.has(Flag::UsageFailing);
        self.flags.set(Flag::UsageFailing, is_failing);
        let board = crate::board::STATUS.load(std::sync::atomic::Ordering::Relaxed);
        let has_board_changed = board != self.board_status;
        self.board_status = board;
        let is_deleting = self.flags.has(Flag::BoardDeleting)
            && crate::board::IS_DELETING.load(std::sync::atomic::Ordering::Relaxed);
        let is_expired = self
            .board_armed
            .is_some_and(|armed| armed.elapsed() >= DELETE_ARM);
        if is_expired {
            self.board_armed = None;
        }
        let has_delete_changed = is_expired || is_deleting != self.flags.has(Flag::BoardDeleting);
        self.flags.set(Flag::BoardDeleting, is_deleting);
        let has_badge_changed = self.poll_badge();
        has_link_changed
            || has_failing_changed
            || has_board_changed
            || has_delete_changed
            || has_badge_changed
    }

    pub(crate) fn poll_badge(&mut self) -> bool {
        self.show_badge(update::badge())
    }

    pub(crate) fn show_badge(&mut self, badge: update::Badge) -> bool {
        let has_badge_changed = badge != self.badge;
        if has_badge_changed {
            if matches!(badge, update::Badge::Ready(_)) && self.badge == update::Badge::None {
                self.flags.set(Flag::PromptDue, true);
            }
            self.badge = badge;
        }
        let is_due = self.flags.has(Flag::PromptDue)
            && self.game_state.mode != crate::game::state::Mode::Stage;
        if is_due {
            self.flags.set(Flag::PromptDue, false);
            self.flags.set(Flag::PromptOpen, true);
        }
        has_badge_changed || is_due
    }

    fn animate(&mut self, environment: Environment, now: u64) -> bool {
        let rolling = self.game_state.rolling_dps(now);
        let rolling_taken = self.game_state.rolling_taken(now);
        let is_tip_pending = self.hover.is_some() && self.tip().is_none();
        let mut is_animating = approach(&mut self.progress_shown, self.game_state.progress, 0.002);
        is_animating |= is_tip_pending;
        is_animating |= approach(&mut self.dps_shown, crate::numeric::to_f32(rolling), 0.5);
        is_animating |= approach(
            &mut self.fight_dps_shown,
            crate::numeric::to_f32(self.game_state.fight_dps(now)),
            0.5,
        );
        is_animating |= approach(
            &mut self.taken_shown,
            crate::numeric::to_f32(rolling_taken),
            0.5,
        );
        is_animating |= approach(
            &mut self.taken_rate_shown,
            crate::numeric::to_f32(self.game_state.fight_taken_rate(now)),
            0.5,
        );
        is_animating |= self.flash_at.is_some() && timed(self.flash_at, FLASH_MS) < 1.0;
        is_animating |=
            self.taken_flash_at.is_some() && timed(self.taken_flash_at, TAKEN_FLASH_MS) < 1.0;
        is_animating |= self.warning_at.is_some() && timed(self.warning_at, WARN_MS) < 1.0;
        let is_dead = environment == Environment::InWorld && self.game_state.is_dead(now);
        if is_dead && self.dead_since.is_none() {
            self.dead_since = Some(Instant::now());
        } else if !is_dead {
            self.dead_since = None;
        }
        is_animating | is_dead
    }

    fn tick_log(&mut self, is_dirty: bool) -> (bool, bool) {
        let is_log_tip_pending = self.log.hover.is_some() && self.log_tip().is_none();
        let rows = self.log_rows();
        if rows != self.log.rows {
            if rows > self.log.rows && self.flags.has(Flag::Primed) && self.log.scroll_shown < 1.0 {
                self.log.slide_at = Some(Instant::now());
            }
            self.log.rows = rows;
            self.log_clamp();
        }
        let mut is_log_animating =
            approach_rate(&mut self.log.scroll_shown, self.log.scroll, 0.5, 0.4);
        let is_thumb_lit = self.log.drag.is_some()
            || matches!(self.log.hover, Some(LogHit::Thumb | LogHit::Track))
            || self
                .log
                .thumb_seen
                .is_some_and(|touched| touched.elapsed().as_millis() < THUMB_HOLD_MS);
        is_log_animating |= approach(
            &mut self.log.thumb_progress,
            if is_thumb_lit { 1.0 } else { 0.0 },
            0.01,
        );
        is_log_animating |= self.log.slide_at.is_some() && timed(self.log.slide_at, SLIDE_MS) < 1.0;
        let fade = timed(self.log.opened_at, FADE_MS);
        self.log.alpha = crate::numeric::to_u8(
            crate::hud::render::ease_out_cubic(fade) * f32::from(self.alpha_byte()),
        );
        is_log_animating |= fade < 1.0;
        is_log_animating |= is_log_tip_pending;
        let log_tip = self.log_tip();
        let has_log_tip_changed = log_tip != self.last_log_tip;
        self.last_log_tip = log_tip;
        let should_redraw_log = is_dirty || is_log_animating || has_log_tip_changed;
        if should_redraw_log {
            self.render_log();
        }
        (is_log_animating, should_redraw_log)
    }

    pub(crate) fn nudge_timer(&mut self) {
        self.timer_ms = ANIMATION_MS;
    }
}
