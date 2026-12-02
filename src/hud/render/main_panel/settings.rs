use super::super::Renderer;
use super::super::frame::Frame;
use super::super::hit::{DELETE_ARMED, DELETE_BUSY, Hit};
use super::super::layout::{
    ALPHA_DOWN_HIT, ALPHA_UP_HIT, BOARD_DELETE_HIT, BOARD_HIT, DISCORD_HIT, M, MAX_ALPHA,
    MAX_WINDOW, MIN_ALPHA, MIN_SCALE, MIN_WINDOW, MUSIC_HIT, MUSIC_TRACK, MUSIC_VALUE,
    MUSIC_VOLUME_HIT, SCALE_DOWN_HIT, SCALE_UP_HIT, SETTING_VALUE, SETTINGS_CARD, SOUND_HIT,
    USAGE_HIT, WINDOW_DOWN_HIT, WINDOW_UP_HIT,
};
use super::super::theme::{
    ACCENT, AMBER, BG, CARD, CARD_HI, DANGER, DIM, EDGE, F_BOSS, F_LABEL, GLYPH_MINUS, GLYPH_PLUS,
    INK_OFF, TEXT, mix,
};
use crate::hud::flags::Flag;
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT, DT_VCENTER};

impl Renderer {
    pub(super) fn draw_settings(&self, frame: &Frame) {
        let (card_x, card_y, card_width, card_height) = SETTINGS_CARD;
        self.rround(card_x, card_y, card_width, card_height, 8, CARD_HI);
        self.draw_steppers(frame);
        self.draw_toggles(frame);
        self.status_dots(frame);
        self.volume_slider(frame);
        self.setting_label(BOARD_DELETE_HIT.1, "BOARD KILLS");
        self.delete_button(frame);
    }

    fn draw_steppers(&self, frame: &Frame) {
        let steppers = [
            (
                "SIZE",
                format!("{}%", crate::num::to_i32((frame.scale * 100.0).round())),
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
            self.text_rect(
                (value_x, row_y, value_width, 24),
                F_BOSS,
                TEXT,
                DT_CENTER | DT_VCENTER,
                &value,
            );
            for (hit, rect, is_enabled) in [down, up] {
                let glyph = if hit == down.0 {
                    GLYPH_MINUS
                } else {
                    GLYPH_PLUS
                };
                self.glyph_button(
                    rect,
                    frame
                        .ctl(hit)
                        .usable(is_enabled && !frame.flags.has(Flag::PromptOpen)),
                    glyph,
                );
            }
        }
    }

    fn draw_toggles(&self, frame: &Frame) {
        for (label, hit, rect, is_enabled) in [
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
            self.setting_label(rect.1, label);
            let word = if is_enabled { "On" } else { "Off" };
            self.text_button(
                rect,
                frame
                    .ctl(hit)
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
        if frame.flags.has(Flag::MusicFailing) {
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
                self.rround(button_x, button_y, width, height, 6, fill);
                ("Sure?", BG)
            }
            _ if frame.flags.has(Flag::PromptOpen) => ("Delete", INK_OFF),
            _ => {
                if is_hovered {
                    self.rround(button_x, button_y, width, height, 6, mix(CARD, DANGER, 0.3));
                }
                self.outline(button_x, button_y, width, height, 6, mix(EDGE, DANGER, 0.6));
                ("Delete", DANGER)
            }
        };
        self.text_rect(
            (button_x, button_y, width, height),
            F_LABEL,
            ink,
            DT_CENTER | DT_VCENTER,
            word,
        );
    }

    fn volume_slider(&self, frame: &Frame) {
        let row_y = MUSIC_VOLUME_HIT.1;
        self.setting_label(row_y, "MUSIC VOLUME");
        let (track_x, track_width) = MUSIC_TRACK;
        let is_usable = !frame.flags.has(Flag::PromptOpen);
        let is_active = is_usable
            && (frame.hover == Some(Hit::MusicVolume) || frame.pressed == Some(Hit::MusicVolume));
        let fraction = f32::from(frame.music_volume.min(100)) / 100.0;
        let (fill, knob) = match (is_usable, is_active) {
            (false, _) => (INK_OFF, INK_OFF),
            (true, false) => (ACCENT, TEXT),
            (true, true) => (mix(ACCENT, TEXT, 0.2), TEXT),
        };
        self.bar_on((track_x, row_y + 9, track_width, 6), fraction, fill, CARD);
        let knob_diameter = if is_active { 16 } else { 14 };
        let center =
            track_x + crate::num::to_i32((crate::num::to_f32(track_width) * fraction).round());
        self.dot(
            center - knob_diameter / 2,
            row_y + 12 - knob_diameter / 2,
            knob_diameter,
            knob,
        );
        let (value_x, value_width) = MUSIC_VALUE;
        let ink = if is_usable { TEXT } else { INK_OFF };
        self.text_rect(
            (value_x, row_y, value_width, 24),
            F_BOSS,
            ink,
            DT_RIGHT | DT_VCENTER,
            &format!("{}%", frame.music_volume.min(100)),
        );
    }

    fn setting_label(&self, row_y: i32, label: &str) {
        self.text_rect(
            (M + 12, row_y, SCALE_DOWN_HIT.0 - M - 20, 24),
            F_LABEL,
            DIM,
            DT_LEFT | DT_VCENTER,
            label,
        );
    }
}
