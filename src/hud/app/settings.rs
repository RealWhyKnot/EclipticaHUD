use super::App;
use crate::discord::{self, Presence};
use crate::hud::flags::Flag;
use crate::hud::render::{
    LOG_SIZE_BOUNDS, MAX_ALPHA, MAX_SCALE, MIN_ALPHA, MIN_SCALE, PARTY_SIZE_BOUNDS,
    adjust_main_height_for_music, main_size_bounds,
};

const SCALE_STEP: f32 = 0.1;
pub(super) const ALPHA_STEP: u8 = 10;
pub(crate) const WINDOW_STEPS: [u64; 12] = [3, 4, 5, 6, 7, 8, 9, 10, 15, 20, 25, 30];

const VOLUME_STEP: u8 = 5;

fn step_volume_by(current: u8, steps: i32) -> u8 {
    let target = (i32::from(current) + steps.saturating_mul(i32::from(VOLUME_STEP))).clamp(0, 100);
    crate::numeric::to_u8(target)
}

pub(crate) fn volume_at(track: (i32, i32), cursor_x: i32) -> u8 {
    let (left, width) = track;
    if width <= 0 {
        return 0;
    }
    let along = (cursor_x - left).clamp(0, width);
    crate::numeric::to_u8((along * 100 + width / 2) / width)
}

pub(crate) fn fit_scale(dpi: u32, size: (i32, i32), work: (i32, i32)) -> f32 {
    let mut scale = MAX_SCALE;
    loop {
        let pixels_per_point = (crate::numeric::to_f32(dpi) * scale).round() / 96.0;
        let does_fit = crate::numeric::to_i32(crate::numeric::to_f32(size.0) * pixels_per_point)
            <= work.0
            && crate::numeric::to_i32(crate::numeric::to_f32(size.1) * pixels_per_point) <= work.1;
        if does_fit || scale <= MIN_SCALE + 0.001 {
            return scale;
        }
        scale = ((scale - SCALE_STEP) * 10.0).round() / 10.0;
    }
}

impl App {
    pub(crate) fn set_scale(&mut self, scale: f32) {
        self.scale = scale.clamp(MIN_SCALE, MAX_SCALE);
        self.rescale();
    }

    pub(crate) fn scale_max(&self) -> f32 {
        self.scale_limit.clamp(MIN_SCALE, MAX_SCALE)
    }

    pub(crate) fn shown_scale(&self) -> f32 {
        self.scale.min(self.scale_max())
    }

    pub(crate) fn set_scale_limit(&mut self, cap: f32) -> bool {
        let before = self.shown_scale();
        self.scale_limit = cap;
        let has_changed = (self.shown_scale() - before).abs() > 0.001;
        if has_changed {
            self.rescale();
        }
        has_changed
    }

    pub(super) fn effective_dpi(&self, dpi: u32) -> u32 {
        crate::numeric::to_u32((crate::numeric::to_f32(dpi) * self.shown_scale()).round())
    }

    pub(crate) fn set_main_size(&mut self, width: i32, height: i32) {
        let (clamped_width, clamped_height) =
            main_size_bounds(self.flags.has(Flag::Music)).clamp(width, height);
        self.main_size = (clamped_width, clamped_height);
        let effective_dpi = self.effective_dpi(self.dpi);
        self.renderer
            .resize(effective_dpi, clamped_width, clamped_height);
    }

    pub(crate) fn set_party_size(&mut self, width: i32, height: i32) {
        let (clamped_width, clamped_height) = PARTY_SIZE_BOUNDS.clamp(width, height);
        self.party_window.size = (clamped_width, clamped_height);
        let effective_dpi = self.effective_dpi(self.party_window.dpi);
        self.party_window
            .renderer
            .resize(effective_dpi, clamped_width, clamped_height);
    }

    pub(crate) fn set_log_size(&mut self, width: i32, height: i32) {
        let (clamped_width, clamped_height) = LOG_SIZE_BOUNDS.clamp(width, height);
        self.log.size = (clamped_width, clamped_height);
        let effective_dpi = self.effective_dpi(self.log.dpi);
        self.log
            .renderer
            .resize(effective_dpi, clamped_width, clamped_height);
        self.log_clamp();
    }

    pub(crate) fn party_toggle(&mut self) {
        if self.party_window.is_visible {
            self.party_close();
        } else {
            self.party_open();
        }
    }

    pub(crate) fn party_open(&mut self) {
        let window = &mut self.party_window;
        window.is_visible = true;
        window.alpha = 0;
        window.alpha_shown = 0;
        window.opened_at = Some(std::time::Instant::now());
    }

    pub(crate) fn party_close(&mut self) {
        let window = &mut self.party_window;
        window.is_visible = false;
        window.hover = None;
        window.pressed = None;
    }

    pub(crate) fn set_music(&mut self, is_on: bool) {
        let was_on = self.flags.has(Flag::Music);
        self.flags.set(Flag::Music, is_on);
        self.music.set_enabled(is_on);
        self.drive_music();
        if was_on != is_on {
            self.main_size.1 = adjust_main_height_for_music(self.main_size.1, is_on);
            self.rescale();
        }
    }

    pub(crate) fn set_redone_stage_music(&mut self, is_on: bool) {
        self.flags.set(Flag::RedoneStageMusic, is_on);
        self.music.set_redone_stage_music(is_on);
        self.drive_music();
    }

    pub(crate) fn set_sound_volume(&mut self, volume: u8) -> bool {
        let volume = volume.min(100);
        let has_changed = volume != self.sound_volume;
        self.sound_volume = volume;
        has_changed
    }

    pub(crate) fn sound_volume_at(&mut self, left: i32) -> bool {
        self.set_sound_volume(volume_at(self.renderer.sound_slider(), left))
    }

    pub(crate) fn sound_volume_wheel(&mut self, delta: i32) -> bool {
        self.sound_wheel_accumulator += delta;
        let steps = self.sound_wheel_accumulator / super::log_window::WHEEL_DELTA;
        self.sound_wheel_accumulator -= steps * super::log_window::WHEEL_DELTA;
        if steps == 0 {
            return false;
        }
        self.set_sound_volume(step_volume_by(self.sound_volume, steps))
    }

    pub(crate) fn preview_sound_volume(&self) {
        if self.flags.has(Flag::Sound) {
            super::sound::play(super::sound::BLIP, self.sound_volume);
        }
    }

    pub(crate) fn set_music_volume(&mut self, volume: u8) -> bool {
        let volume = volume.min(100);
        let has_changed = volume != self.music_volume;
        self.music_volume = volume;
        self.music.set_volume(volume);
        has_changed
    }

    pub(crate) fn music_volume_at(&mut self, left: i32) -> bool {
        self.set_music_volume(volume_at(self.renderer.music_slider(), left))
    }

    pub(crate) fn music_volume_wheel(&mut self, delta: i32) -> bool {
        self.music_wheel_accumulator += delta;
        let steps = self.music_wheel_accumulator / super::log_window::WHEEL_DELTA;
        self.music_wheel_accumulator -= steps * super::log_window::WHEEL_DELTA;
        if steps == 0 {
            return false;
        }
        self.set_music_volume(step_volume_by(self.music_volume, steps))
    }

    pub(crate) fn toggle_music_muted(&mut self) {
        if !self.flags.has(Flag::Music) {
            return;
        }
        self.music.toggle_muted();
        self.drive_music();
    }

    pub(crate) fn clear_music_cache(&mut self) -> bool {
        if self.music.cache_bytes() == 0 {
            return false;
        }
        self.music.clear_cache();
        self.last_music_cache_bytes = self.music.cache_bytes();
        true
    }

    fn live_cutscene_elapsed_ms(&mut self, is_wanted: bool, now: u64) -> Option<u32> {
        if !is_wanted || self.environment() != crate::hud::render::Environment::InWorld {
            self.cutscene_clock = None;
            return None;
        }
        let Some((kind, since)) = self.game_state.active_cutscene_key_at(now) else {
            self.cutscene_clock = None;
            return None;
        };
        let fight_start = self.game_state.fight_start;
        let log_elapsed_ms = crate::numeric::to_u32(now.saturating_sub(since).saturating_mul(1000));
        if let Some((seen_fight, seen_kind, seen_since, started_at)) = self.cutscene_clock
            && seen_fight == fight_start
            && seen_kind == kind
            && seen_since == since
        {
            let elapsed_ms = u32::try_from(started_at.elapsed().as_millis()).unwrap_or(u32::MAX);
            if log_elapsed_ms <= elapsed_ms.saturating_add(2_500) {
                return Some(elapsed_ms);
            }
            self.cutscene_clock = None;
            return None;
        }
        if !self.flags.has(Flag::Primed) {
            self.cutscene_clock = None;
            return None;
        }
        let lag_secs = now.saturating_sub(since);
        if lag_secs > 3 {
            self.cutscene_clock = None;
            return None;
        }
        let now_instant = std::time::Instant::now();
        let started_at = now_instant
            .checked_sub(std::time::Duration::from_secs(lag_secs))
            .unwrap_or(now_instant);
        self.cutscene_clock = Some((fight_start, kind, since, started_at));
        Some(log_elapsed_ms)
    }

    pub(super) fn drive_music(&mut self) -> bool {
        let is_on = self.flags.has(Flag::Music);
        let is_wanted = is_on && self.flags.has(Flag::VrcRunning) && self.watch.path.is_some();
        let now = self.now();
        let live_cutscene_ms = self.live_cutscene_elapsed_ms(is_wanted, now);
        let scene = crate::music::Scene::of_at_live_ms(
            &self.game_state,
            is_wanted,
            now,
            self.now_ms(),
            live_cutscene_ms,
        );
        self.music.drive(&scene, self.music_volume);
        let active_track = self.music.active_track().map(|track| track.id);
        let can_reroll = self.music.can_reroll();
        let is_device_failing = is_on && self.music.is_device_failing();
        let is_track_failing = is_on && self.music.is_track_unavailable();
        let is_muted = is_on && self.music.is_muted();
        let is_loading = is_on && self.music.is_loading();
        let cache_bytes = self.music.cache_bytes();
        let has_changed = is_device_failing != self.flags.has(Flag::MusicDeviceFailing)
            || is_track_failing != self.flags.has(Flag::MusicFailing)
            || is_muted != self.flags.has(Flag::MusicMuted)
            || is_loading != self.flags.has(Flag::MusicLoading)
            || cache_bytes != self.last_music_cache_bytes
            || active_track != self.last_music_track
            || can_reroll != self.could_reroll_music;
        self.flags.set(Flag::MusicDeviceFailing, is_device_failing);
        self.flags.set(Flag::MusicFailing, is_track_failing);
        self.flags.set(Flag::MusicMuted, is_muted);
        self.flags.set(Flag::MusicLoading, is_loading);
        self.last_music_cache_bytes = cache_bytes;
        self.last_music_track = active_track;
        self.could_reroll_music = can_reroll;
        has_changed
    }

    pub(crate) fn set_alpha(&mut self, alpha: u8) {
        self.alpha = alpha.clamp(MIN_ALPHA, MAX_ALPHA);
    }

    pub(super) fn step_scale(&mut self, direction: f32) -> bool {
        let shown = self.shown_scale();
        let next = ((shown + direction * SCALE_STEP) * 10.0).round() / 10.0;
        let next = next.clamp(MIN_SCALE, self.scale_max());
        if (next - shown).abs() < 0.001 {
            return false;
        }
        self.set_scale(next);
        true
    }

    pub(super) fn step_alpha(&mut self, is_up: bool) -> bool {
        let next = if is_up {
            self.alpha.saturating_add(ALPHA_STEP)
        } else {
            self.alpha.saturating_sub(ALPHA_STEP)
        }
        .clamp(MIN_ALPHA, MAX_ALPHA);
        if next == self.alpha {
            return false;
        }
        self.alpha = next;
        true
    }

    pub(crate) fn set_window(&mut self, window: u64) {
        self.game_state.window =
            window.clamp(WINDOW_STEPS[0], WINDOW_STEPS[WINDOW_STEPS.len() - 1]);
    }

    pub(super) fn step_window(&mut self, is_up: bool) -> bool {
        let current = self.game_state.effective_window();
        let next = if is_up {
            WINDOW_STEPS.iter().copied().find(|steps| *steps > current)
        } else {
            WINDOW_STEPS
                .iter()
                .rev()
                .copied()
                .find(|steps| *steps < current)
        };
        match next {
            Some(steps) => {
                self.game_state.window = steps;
                true
            }
            None => false,
        }
    }

    pub(crate) fn set_usage(&mut self, is_on: bool) {
        if is_on && let Some(database) = self.archive.database.as_mut() {
            database.usage_start();
        }
        self.store_usage(is_on);
    }

    pub(crate) fn restore_usage(&mut self, is_on: bool) {
        if is_on
            && let Some(database) = self.archive.database.as_mut()
            && !database.usage_cursors().contains_key("")
        {
            database.usage_start();
        }
        self.store_usage(is_on);
    }

    fn store_usage(&mut self, is_on: bool) {
        self.flags.set(Flag::Usage, is_on);
        crate::usage::IS_ENABLED.store(is_on, std::sync::atomic::Ordering::Relaxed);
    }

    pub(crate) fn set_board(&mut self, is_on: bool) {
        self.flags.set(Flag::Board, is_on);
        crate::board::IS_ENABLED.store(is_on, std::sync::atomic::Ordering::Relaxed);
    }

    pub(crate) fn delete_board(&mut self) {
        self.flags.set(Flag::BoardDeleting, true);
        crate::board::forget();
    }

    pub(crate) fn vr_config(&self) -> crate::vr::VrConfig {
        self.vr.config()
    }

    pub(crate) fn set_vr_config(&mut self, config: crate::vr::VrConfig) {
        self.vr.set_config(config);
    }

    pub(crate) fn cycle_vr_hand(&mut self) {
        let mut config = self.vr.config();
        config.hand = match config.hand {
            crate::vr::Hand::Left => crate::vr::Hand::Right,
            crate::vr::Hand::Right => crate::vr::Hand::Left,
        };
        self.vr.set_config(config);
    }

    pub(crate) fn cycle_vr_place(&mut self) {
        let mut config = self.vr.config();
        config.place = match config.place {
            crate::vr::Place::Back => crate::vr::Place::Inside,
            crate::vr::Place::Inside => crate::vr::Place::Old,
            crate::vr::Place::Old => crate::vr::Place::Back,
        };
        self.vr.set_config(config);
    }

    pub(crate) fn set_discord(&mut self, is_on: bool) {
        self.flags.set(Flag::Discord, is_on);
        self.presence_at = None;
        if is_on {
            discord::register_scheme();
            self.presence.get_or_insert_with(Presence::new);
        } else if let Some(presence) = self.presence.as_mut() {
            presence.off();
        }
    }

    pub(super) fn activate_setting(&mut self, hit: crate::hud::render::Hit) -> Option<bool> {
        use crate::hud::render::Hit;
        match hit {
            Hit::Discord => {
                self.set_discord(!self.flags.has(Flag::Discord));
                Some(true)
            }
            Hit::Music => {
                self.set_music(!self.flags.has(Flag::Music));
                Some(true)
            }
            Hit::RedoneStageMusic => {
                self.set_redone_stage_music(!self.flags.has(Flag::RedoneStageMusic));
                Some(true)
            }
            Hit::MusicMute => {
                self.toggle_music_muted();
                Some(true)
            }
            Hit::MusicCacheClear => Some(self.clear_music_cache()),
            Hit::MusicSkip => Some(self.skip_music_track()),
            Hit::VrHand => {
                self.cycle_vr_hand();
                Some(true)
            }
            Hit::VrPlace => {
                self.cycle_vr_place();
                Some(true)
            }
            Hit::Usage => {
                self.set_usage(!self.flags.has(Flag::Usage));
                Some(true)
            }
            Hit::Board => {
                self.set_board(!self.flags.has(Flag::Board));
                Some(true)
            }
            Hit::BoardDelete => {
                let now = std::time::Instant::now();
                if self.board_armed.is_some_and(|armed_at| {
                    now.duration_since(armed_at) < super::animation::DELETE_ARM
                }) {
                    self.board_armed = None;
                    self.delete_board();
                } else {
                    self.board_armed = Some(now);
                }
                Some(true)
            }
            _ => None,
        }
    }
}
