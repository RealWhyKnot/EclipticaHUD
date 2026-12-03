use super::App;
use crate::hud::flags::Flag;
use crate::hud::render::{MAX_ALPHA, MAX_SCALE, MIN_ALPHA, MIN_SCALE};

const SCALE_STEP: f32 = 0.1;
pub(super) const ALPHA_STEP: u8 = 10;
pub(crate) const WINDOW_STEPS: [u64; 12] = [3, 4, 5, 6, 7, 8, 9, 10, 15, 20, 25, 30];

const MUSIC_STEP: u8 = 5;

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
        self.flags.set(Flag::Music, is_on);
        self.music.set_enabled(is_on);
        self.drive_music();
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
        let next = if is_up {
            self.music_volume.saturating_add(MUSIC_STEP)
        } else {
            self.music_volume.saturating_sub(MUSIC_STEP)
        };
        self.set_music_volume(next)
    }

    pub(super) fn drive_music(&mut self) -> bool {
        let is_wanted = self.flags.has(Flag::Music)
            && self.flags.has(Flag::VrcRunning)
            && self.watch.path.is_some();
        let scene = crate::music::Scene::of(&self.game_state, is_wanted);
        self.music.drive(&scene, self.music_volume);
        let is_failing = self.flags.has(Flag::Music) && self.music.is_failing();
        let has_changed = is_failing != self.flags.has(Flag::MusicFailing);
        self.flags.set(Flag::MusicFailing, is_failing);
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
}
