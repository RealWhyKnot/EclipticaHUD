use super::App;
use std::time::Instant;

pub(super) const FLASH_MS: f32 = 3000.0;
pub(super) const TAKEN_FLASH_MS: f32 = 320.0;
pub(super) const FADE_MS: f32 = 200.0;
pub(super) const SLIDE_MS: f32 = 160.0;
pub(super) const THUMB_HOLD_MS: u128 = 900;
pub(super) const DEAD_PULSE_MS: f32 = 1100.0;
pub(super) const WARN_MS: f32 = 5000.0;
pub(super) const COPIED_MS: u128 = 1500;
pub(super) const DELETE_ARM: std::time::Duration = std::time::Duration::from_secs(4);
pub(super) const ANIMATION_MS: u32 = 16;

pub(super) fn approach(current: &mut f32, target: f32, epsilon: f32) -> bool {
    approach_rate(current, target, epsilon, 0.18)
}

pub(super) fn approach_rate(current: &mut f32, target: f32, epsilon: f32, rate: f32) -> bool {
    if !target.is_finite() {
        return false;
    }
    if !current.is_finite() {
        *current = target;
        return false;
    }
    let delta = target - *current;
    if delta.abs() < epsilon {
        *current = target;
        false
    } else {
        *current += delta * rate;
        true
    }
}

pub(super) fn timed(at: Option<Instant>, milliseconds: f32) -> f32 {
    match at {
        Some(started) => {
            (crate::numeric::to_f32(started.elapsed().as_millis()) / milliseconds).min(1.0)
        }
        None => 1.0,
    }
}

impl App {
    pub(super) fn dead_pulse(&self) -> f32 {
        match self.dead_since {
            Some(started) => {
                let phase = crate::numeric::to_f32(started.elapsed().as_millis()) / DEAD_PULSE_MS
                    * std::f32::consts::TAU;
                phase.sin() * 0.5 + 0.5
            }
            None => 0.0,
        }
    }
}
