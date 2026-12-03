use super::App;
use crate::discord::{self, Presence};
use crate::hud::flags::Flag;
use crate::hud::render::{MAX_ALPHA, MAX_SCALE, MIN_ALPHA, MIN_SCALE};

const SCALE_STEP: f32 = 0.1;
pub(super) const ALPHA_STEP: u8 = 10;
pub(crate) const WINDOW_STEPS: [u64; 12] = [3, 4, 5, 6, 7, 8, 9, 10, 15, 20, 25, 30];

const VOLUME_STEP: u8 = 5;

fn step_volume(current: u8, is_up: bool) -> u8 {
    if is_up {
        current.saturating_add(VOLUME_STEP)
    } else {
        current.saturating_sub(VOLUME_STEP)
    }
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

    pub(crate) fn set_music(&mut self, is_on: bool) {
        let was_on = self.flags.has(Flag::Music);
        self.flags.set(Flag::Music, is_on);
        self.music.set_enabled(is_on);
        self.drive_music();
        if was_on != is_on {
            self.rescale();
        }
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

    pub(crate) fn step_sound_volume(&mut self, is_up: bool) -> bool {
        self.set_sound_volume(step_volume(self.sound_volume, is_up))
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

    #[cfg(test)]
    pub(crate) fn music_track(&self) -> Option<&'static str> {
        self.music.track()
    }

    pub(crate) fn music_volume_at(&mut self, left: i32) -> bool {
        self.set_music_volume(volume_at(self.renderer.music_slider(), left))
    }

    pub(crate) fn step_music_volume(&mut self, is_up: bool) -> bool {
        self.set_music_volume(step_volume(self.music_volume, is_up))
    }

    pub(super) fn drive_music(&mut self) -> bool {
        let is_wanted = self.flags.has(Flag::Music)
            && self.flags.has(Flag::VrcRunning)
            && self.watch.path.is_some();
        let scene = crate::music::Scene::of_at(&self.game_state, is_wanted, self.now());
        self.music.drive(&scene, self.music_volume);
        let active_track = self.music.active_track().map(|track| track.id);
        let can_reroll = self.music.can_reroll();
        let is_failing = self.flags.has(Flag::Music) && self.music.is_failing();
        let has_changed = is_failing != self.flags.has(Flag::MusicFailing)
            || active_track != self.last_music_track
            || can_reroll != self.could_reroll_music;
        self.flags.set(Flag::MusicFailing, is_failing);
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

    pub(crate) fn set_vr_config(&mut self, config: crate::vr::VrConfig) {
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
}
