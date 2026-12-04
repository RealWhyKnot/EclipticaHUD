use super::super::Renderer;
use super::super::frame::Frame;
use super::super::hit::Hit;
use super::super::layout::{MUSIC_MUTE_HIT, MUSIC_SKIP_HIT, MUSIC_STRIP_BOUNDS};
use super::super::theme::{
    ACCENT, CARD, DANGER, DIM, FONT_BODY, FONT_GLYPH, GLYPH_MUSIC_NOTE, GLYPH_MUSIC_SKIP,
    GLYPH_MUTE, GLYPH_VOLUME, TEXT,
};
use crate::hud::flags::Flag;
use std::borrow::Cow;
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_VCENTER};

impl Renderer {
    pub(super) fn draw_music_strip(&self, frame: &Frame) {
        let (strip_x, strip_y, strip_width, strip_height) = MUSIC_STRIP_BOUNDS;
        self.fill_rounded(strip_x, strip_y, strip_width, strip_height, 8, CARD);
        let is_device_failing = frame.flags.has(Flag::MusicDeviceFailing);
        let is_track_failing = frame.flags.has(Flag::MusicFailing);
        let is_muted = frame.flags.has(Flag::MusicMuted);
        let is_loading = frame.flags.has(Flag::MusicLoading);
        let track_info = frame.music_track.and_then(crate::music::track_info);
        let (note_color, label, label_color) = if is_device_failing {
            (DANGER, Cow::Borrowed("Audio device error"), DANGER)
        } else if is_track_failing {
            (DANGER, Cow::Borrowed("Track unavailable"), DANGER)
        } else if is_muted {
            (DIM, Cow::Borrowed("Muted"), DIM)
        } else if is_loading {
            match track_info {
                Some(info) => (ACCENT, Cow::Owned(format!("{}\u{2026}", info.title)), DIM),
                None => (DIM, Cow::Borrowed("Loading\u{2026}"), DIM),
            }
        } else if let Some(info) = track_info {
            (ACCENT, Cow::Borrowed(info.title), TEXT)
        } else {
            (DIM, Cow::Borrowed("Silent"), DIM)
        };
        let note_left = strip_x + 12;
        let note_width = 16;
        self.text_in_bounds(
            (note_left, strip_y, note_width, strip_height),
            FONT_GLYPH,
            note_color,
            DT_CENTER | DT_VCENTER,
            GLYPH_MUSIC_NOTE,
        );
        let text_left = note_left + note_width + 8;
        let text_width = MUSIC_MUTE_HIT.0 - 8 - text_left;
        self.text_in_bounds(
            (text_left, strip_y, text_width, strip_height),
            FONT_BODY,
            label_color,
            DT_LEFT | DT_VCENTER,
            &label,
        );
        let is_free = !frame.flags.has(Flag::PromptOpen) && !frame.flags.has(Flag::UsageAsk);
        let mute_glyph = if is_muted { GLYPH_MUTE } else { GLYPH_VOLUME };
        self.glyph_button(
            MUSIC_MUTE_HIT,
            frame.control(Hit::MusicMute).lit(is_muted).usable(is_free),
            mute_glyph,
        );
        let can_reroll = frame.flags.has(Flag::MusicReroll) && is_free;
        self.glyph_button(
            MUSIC_SKIP_HIT,
            frame.control(Hit::MusicSkip).usable(can_reroll),
            GLYPH_MUSIC_SKIP,
        );
    }
}
