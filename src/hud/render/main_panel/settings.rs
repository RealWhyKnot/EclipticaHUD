use super::super::Renderer;
use super::super::format::format_cache_size;
use super::super::frame::Frame;
use super::super::hit::{DELETE_ARMED, DELETE_BUSY, Hit};
use super::super::layout::{
    ALPHA_DOWN_HIT, ALPHA_UP_HIT, BOARD_DELETE_HIT, BOARD_HIT, DISCORD_HIT, MARGIN, MAX_ALPHA,
    MAX_WINDOW, MIN_ALPHA, MIN_SCALE, MIN_WINDOW, MUSIC_CACHE_CLEAR_HIT, MUSIC_CACHE_SIZE,
    MUSIC_HIT, MUSIC_VOLUME_HIT, SCALE_DOWN_HIT, SCALE_UP_HIT, SETTING_VALUE, SETTINGS_CARD,
    SOUND_HIT, SOUND_VOLUME_HIT, USAGE_HIT, VOLUME_TRACK, VOLUME_VALUE, VR_HAND_HIT, VR_PLACE_HIT,
    WINDOW_DOWN_HIT, WINDOW_UP_HIT,
};
use super::super::theme::{
    ACCENT, AMBER, BACKGROUND, CARD, CARD_HIGHLIGHT, DANGER, DIM, EDGE, FONT_BODY, FONT_BOSS,
    FONT_LABEL, GLYPH_MINUS, GLYPH_PLUS, INK_OFF, TEXT, mix,
};
use crate::hud::flags::Flag;
use crate::vr::{Hand, Place};
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT, DT_VCENTER};

impl Renderer {
    pub(super) fn draw_settings(&self, frame: &Frame) {
        let (card_x, card_y, card_width, card_height) = SETTINGS_CARD;
        self.fill_rounded(card_x, card_y, card_width, card_height, 8, CARD_HIGHLIGHT);
        self.draw_steppers(frame);
        self.draw_toggles(frame);
        self.status_dots(frame);
        self.volume_slider(
            frame,
            SOUND_VOLUME_HIT.1,
            "SOUND VOLUME",
            Hit::SoundVolume,
            frame.sound_volume,
            frame.flags.has(Flag::Sound),
        );
        self.volume_slider(
            frame,
            MUSIC_VOLUME_HIT.1,
            "MUSIC VOLUME",
            Hit::MusicVolume,
            frame.music_volume,
            frame.flags.has(Flag::Music),
        );
        self.draw_music_cache(frame);
        self.draw_vr_overlay(frame);
        self.setting_label(BOARD_DELETE_HIT.1, "BOARD KILLS");
        self.delete_button(frame);
    }

    fn draw_steppers(&self, frame: &Frame) {
        let steppers = [
            (
                "SIZE",
                format!("{}%", crate::numeric::to_i32((frame.scale * 100.0).round())),
                (
                    Hit::ScaleDown,
                    SCALE_DOWN_HIT,
                    frame.scale > MIN_SCALE + 0.001,
                ),
                (
                    Hit::ScaleUp,
                    SCALE_UP_HIT,
                    frame.scale < frame.scale_max - 0.001,
                ),
            ),
            (
                "OPACITY",
                format!("{}%", frame.alpha),
                (Hit::AlphaDown, ALPHA_DOWN_HIT, frame.alpha > MIN_ALPHA),
                (Hit::AlphaUp, ALPHA_UP_HIT, frame.alpha < MAX_ALPHA),
            ),
            (
                "STAT WINDOW",
                format!("{} s", frame.window),
                (Hit::WindowDown, WINDOW_DOWN_HIT, frame.window > MIN_WINDOW),
                (Hit::WindowUp, WINDOW_UP_HIT, frame.window < MAX_WINDOW),
            ),
        ];
        let (value_x, value_width) = SETTING_VALUE;
        for (label, value, down, up) in steppers {
            let row_y = down.1.1;
            self.setting_label(row_y, label);
            self.text_in_bounds(
                (value_x, row_y, value_width, 24),
                FONT_BOSS,
                TEXT,
                DT_CENTER | DT_VCENTER,
                &value,
            );
            for (hit, bounds, is_enabled) in [down, up] {
                let glyph = if hit == down.0 {
                    GLYPH_MINUS
                } else {
                    GLYPH_PLUS
                };
                self.glyph_button(
                    bounds,
                    frame
                        .control(hit)
                        .usable(is_enabled && !frame.flags.has(Flag::PromptOpen)),
                    glyph,
                );
            }
        }
    }

    fn draw_toggles(&self, frame: &Frame) {
        for (label, hit, bounds, is_enabled) in [
            (
                "AGGRO SOUND",
                Hit::Sound,
                SOUND_HIT,
                frame.flags.has(Flag::Sound),
            ),
            (
                "OLD MUSIC",
                Hit::Music,
                MUSIC_HIT,
                frame.flags.has(Flag::Music),
            ),
            (
                "DISCORD STATUS",
                Hit::Discord,
                DISCORD_HIT,
                frame.flags.has(Flag::Discord),
            ),
            (
                "SHARE FIGHT DATA",
                Hit::Usage,
                USAGE_HIT,
                frame.flags.has(Flag::Usage),
            ),
            (
                "LEADERBOARD",
                Hit::Board,
                BOARD_HIT,
                frame.flags.has(Flag::Board),
            ),
        ] {
            self.setting_label(bounds.1, label);
            let word = if is_enabled { "On" } else { "Off" };
            self.text_button(
                bounds,
                frame
                    .control(hit)
                    .lit(is_enabled)
                    .usable(!frame.flags.has(Flag::PromptOpen)),
                word,
            );
        }
    }

    fn status_dots(&self, frame: &Frame) {
        if frame.flags.has(Flag::UsageFailing) {
            self.dot(USAGE_HIT.0 - 16, USAGE_HIT.1 + 8, 8, AMBER);
        }
        if frame.flags.has(Flag::MusicDeviceFailing) {
            self.dot(MUSIC_HIT.0 - 16, MUSIC_HIT.1 + 8, 8, DANGER);
        } else if frame.flags.has(Flag::MusicFailing) {
            self.dot(MUSIC_HIT.0 - 16, MUSIC_HIT.1 + 8, 8, AMBER);
        }
        if frame.flags.has(Flag::Board) && frame.board_status != crate::board::OK {
            let color = if frame.board_status == crate::board::TAKEN {
                DANGER
            } else {
                AMBER
            };
            self.dot(BOARD_HIT.0 - 16, BOARD_HIT.1 + 8, 8, color);
        }
    }

    fn delete_button(&self, frame: &Frame) {
        let (button_x, button_y, width, height) = BOARD_DELETE_HIT;
        let is_hovered =
            frame.hover == Some(Hit::BoardDelete) && !frame.flags.has(Flag::PromptOpen);
        let (word, ink) = match frame.board_delete {
            DELETE_BUSY => ("Deleting", INK_OFF),
            DELETE_ARMED => {
                let fill = if is_hovered {
                    mix(DANGER, TEXT, 0.2)
                } else {
                    DANGER
                };
                self.fill_rounded(button_x, button_y, width, height, 6, fill);
                ("Sure?", BACKGROUND)
            }
            _ if frame.flags.has(Flag::PromptOpen) => ("Delete", INK_OFF),
            _ => {
                if is_hovered {
                    self.fill_rounded(button_x, button_y, width, height, 6, mix(CARD, DANGER, 0.3));
                }
                self.outline(button_x, button_y, width, height, 6, mix(EDGE, DANGER, 0.6));
                ("Delete", DANGER)
            }
        };
        self.text_in_bounds(
            (button_x, button_y, width, height),
            FONT_LABEL,
            ink,
            DT_CENTER | DT_VCENTER,
            word,
        );
    }

    fn draw_music_cache(&self, frame: &Frame) {
        self.setting_label(MUSIC_CACHE_CLEAR_HIT.1, "MUSIC CACHE");
        let size = format_cache_size(frame.music_cache_bytes);
        let ink = if frame.music_cache_bytes > 0 {
            TEXT
        } else {
            DIM
        };
        self.text_in_bounds(
            MUSIC_CACHE_SIZE,
            FONT_BODY,
            ink,
            DT_RIGHT | DT_VCENTER,
            &size,
        );
        let is_usable = !frame.flags.has(Flag::PromptOpen) && frame.music_cache_bytes > 0;
        self.text_button(
            MUSIC_CACHE_CLEAR_HIT,
            frame.control(Hit::MusicCacheClear).usable(is_usable),
            "Clear",
        );
    }

    fn draw_vr_overlay(&self, frame: &Frame) {
        self.setting_label(VR_HAND_HIT.1, "VR OVERLAY");
        let is_usable = !frame.flags.has(Flag::PromptOpen);
        let hand_label = match frame.vr_config.hand {
            Hand::Left => "Left",
            Hand::Right => "Right",
        };
        let place_label = match frame.vr_config.place {
            Place::Back => "Back",
            Place::Inside => "Inside",
            Place::Old => "Old",
        };
        self.text_button(
            VR_HAND_HIT,
            frame.control(Hit::VrHand).usable(is_usable),
            hand_label,
        );
        self.text_button(
            VR_PLACE_HIT,
            frame.control(Hit::VrPlace).usable(is_usable),
            place_label,
        );
    }

    fn volume_slider(
        &self,
        frame: &Frame,
        row_y: i32,
        label: &str,
        hit: Hit,
        volume: u8,
        is_parent_on: bool,
    ) {
        self.setting_label(row_y, label);
        let (track_x, track_width) = VOLUME_TRACK;
        let is_usable = !frame.flags.has(Flag::PromptOpen);
        let is_active = is_usable && (frame.hover == Some(hit) || frame.pressed == Some(hit));
        let fraction = f32::from(volume.min(100)) / 100.0;
        let (fill, knob, ink) = match (is_usable, is_parent_on, is_active) {
            (false, _, _) => (INK_OFF, INK_OFF, INK_OFF),
            (true, false, false) => (INK_OFF, DIM, DIM),
            (true, false, true) => (mix(INK_OFF, ACCENT, 0.35), mix(DIM, TEXT, 0.25), DIM),
            (true, true, false) => (ACCENT, TEXT, TEXT),
            (true, true, true) => (mix(ACCENT, TEXT, 0.2), TEXT, TEXT),
        };
        self.bar_on((track_x, row_y + 9, track_width, 6), fraction, fill, CARD);
        let knob_diameter = if is_active { 16 } else { 14 };
        let center = track_x
            + crate::numeric::to_i32((crate::numeric::to_f32(track_width) * fraction).round());
        self.dot(
            center - knob_diameter / 2,
            row_y + 12 - knob_diameter / 2,
            knob_diameter,
            knob,
        );
        let (value_x, value_width) = VOLUME_VALUE;
        self.text_in_bounds(
            (value_x, row_y, value_width, 24),
            FONT_BOSS,
            ink,
            DT_RIGHT | DT_VCENTER,
            &format!("{}%", volume.min(100)),
        );
    }

    fn setting_label(&self, row_y: i32, label: &str) {
        self.text_in_bounds(
            (MARGIN + 12, row_y, SCALE_DOWN_HIT.0 - MARGIN - 20, 24),
            FONT_LABEL,
            DIM,
            DT_LEFT | DT_VCENTER,
            label,
        );
    }
}
