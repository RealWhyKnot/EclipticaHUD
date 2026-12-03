use super::super::Renderer;
use super::super::frame::Frame;
use super::super::hit::Hit;
use super::super::layout::{MUSIC_SKIP_HIT, MUSIC_STRIP_BOUNDS};
use super::super::theme::{
    ACCENT, CARD, DANGER, DIM, FONT_BODY, FONT_GLYPH, GLYPH_MUSIC_NOTE, GLYPH_MUSIC_SKIP, TEXT,
};
use crate::hud::flags::Flag;
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_VCENTER};

impl Renderer {
    pub(super) fn draw_music_strip(&self, frame: &Frame) {
        let (strip_x, strip_y, strip_width, strip_height) = MUSIC_STRIP_BOUNDS;
        self.fill_rounded(strip_x, strip_y, strip_width, strip_height, 8, CARD);
        let is_failing = frame.flags.has(Flag::MusicFailing);
        let track_info = frame.music_track.and_then(crate::music::track_info);
        let (note_color, label, label_color) = if is_failing {
            (DANGER, "Track unavailable", DANGER)
        } else if let Some(info) = track_info {
            (ACCENT, info.title, TEXT)
        } else {
            (DIM, "Silent", DIM)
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
        let text_width = MUSIC_SKIP_HIT.0 - 8 - text_left;
        self.text_in_bounds(
            (text_left, strip_y, text_width, strip_height),
            FONT_BODY,
            label_color,
            DT_LEFT | DT_VCENTER,
            label,
        );
        let can_reroll = frame.flags.has(Flag::MusicReroll)
            && !frame.flags.has(Flag::PromptOpen)
            && !frame.flags.has(Flag::UsageAsk);
        self.glyph_button(
            MUSIC_SKIP_HIT,
            frame.control(Hit::MusicSkip).usable(can_reroll),
            GLYPH_MUSIC_SKIP,
        );
    }
}
