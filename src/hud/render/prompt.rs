use super::Renderer;
use super::frame::Frame;
use super::hit::Hit;
use super::layout::{
    ASK_LINES, ASK_TOP, CONTENT_WIDTH, LOGICAL_WIDTH, MARGIN, MUSIC_STRIP_EXTRA, PROMPT_AREA,
    PROMPT_TOP, UPDATE_LATER_HIT, UPDATE_NOW_HIT, UPDATE_SKIP_HIT, USAGE_NO_HIT, USAGE_YES_HIT,
};
use super::theme::{BACKGROUND, DANGER, DIM, FONT_BIG, FONT_BODY, FONT_TINY, GOOD, TEXT, mix};
use crate::hud::flags::Flag;
use crate::update::{Badge, VERSION};
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_VCENTER};

impl Renderer {
    pub(super) fn draw_update_prompt(&self, frame: &Frame) {
        let tag = match &frame.update {
            Badge::Ready(version) | Badge::Installing(version) | Badge::Failed(version) => version,
            Badge::None => return,
        };
        let prompt_height = PROMPT_AREA.1
            + if frame.flags.has(Flag::Music) {
                MUSIC_STRIP_EXTRA
            } else {
                0
            };
        self.fill(0, PROMPT_AREA.0, LOGICAL_WIDTH, prompt_height, BACKGROUND);
        let centered = DT_CENTER | DT_VCENTER;
        let (body_x, body_width) = (MARGIN + 12, CONTENT_WIDTH - 24);
        self.text_in_bounds(
            (body_x, PROMPT_TOP, body_width, 32),
            FONT_BIG,
            TEXT,
            centered,
            "Update available",
        );
        let current = format!("Current version: {VERSION}");
        self.text_in_bounds(
            (body_x, PROMPT_TOP + 44, body_width, 20),
            FONT_BODY,
            DANGER,
            centered,
            &current,
        );
        let next = format!("New version: {}", tag.trim_start_matches(['v', 'V']));
        self.text_in_bounds(
            (body_x, PROMPT_TOP + 64, body_width, 20),
            FONT_BODY,
            GOOD,
            centered,
            &next,
        );
        let (now_y, now_height) = (UPDATE_NOW_HIT.1, UPDATE_NOW_HIT.3);
        let later = frame.control(Hit::UpdateLater);
        let ink = self.control(UPDATE_LATER_HIT, later);
        let (later_x, later_y, later_width, later_height) = UPDATE_LATER_HIT;
        self.text_in_bounds(
            (later_x, later_y, later_width, later_height),
            FONT_BODY,
            ink,
            centered,
            "Later",
        );
        if let Badge::Installing(_) = frame.update {
            let (now_x, _, now_width, _) = UPDATE_NOW_HIT;
            self.text_in_bounds(
                (now_x, now_y, now_width, now_height),
                FONT_BODY,
                DIM,
                centered,
                "Downloading...",
            );
        } else {
            self.choice(frame, Hit::UpdateNow, UPDATE_NOW_HIT, GOOD, "Update");
            let (_, skip_y, _, skip_height) = UPDATE_SKIP_HIT;
            if matches!(frame.update, Badge::Failed(_)) {
                self.text_in_bounds(
                    (body_x, skip_y, body_width, skip_height),
                    FONT_TINY,
                    DANGER,
                    centered,
                    "Update failed",
                );
            } else {
                let (skip_x, _, skip_width, _) = UPDATE_SKIP_HIT;
                let ink = if frame.is_hovered(Hit::UpdateSkip) {
                    TEXT
                } else {
                    DIM
                };
                self.link(
                    (skip_x, skip_y, skip_width, skip_height),
                    FONT_TINY,
                    ink,
                    DT_CENTER,
                    "Skip this version",
                );
            }
        }
    }

    pub(super) fn draw_usage_prompt(&self, frame: &Frame) {
        let prompt_height = PROMPT_AREA.1
            + if frame.flags.has(Flag::Music) {
                MUSIC_STRIP_EXTRA
            } else {
                0
            };
        self.fill(0, PROMPT_AREA.0, LOGICAL_WIDTH, prompt_height, BACKGROUND);
        let centered = DT_CENTER | DT_VCENTER;
        let (body_x, body_width) = (MARGIN + 12, CONTENT_WIDTH - 24);
        self.text_in_bounds(
            (body_x, ASK_TOP, body_width, 32),
            FONT_BIG,
            TEXT,
            centered,
            "Share fight data?",
        );
        for (index, line) in ASK_LINES.iter().enumerate() {
            let line_y = ASK_TOP + 44 + 20 * crate::numeric::to_i32(index);
            self.text_in_bounds(
                (body_x, line_y, body_width, 20),
                FONT_BODY,
                DIM,
                centered,
                line,
            );
        }
        self.choice(frame, Hit::UsageYes, USAGE_YES_HIT, GOOD, "Share");
        let no = frame.control(Hit::UsageNo);
        let ink = self.control(USAGE_NO_HIT, no);
        let (refuse_x, refuse_y, refuse_width, refuse_height) = USAGE_NO_HIT;
        self.text_in_bounds(
            (refuse_x, refuse_y, refuse_width, refuse_height),
            FONT_BODY,
            ink,
            centered,
            "No thanks",
        );
        let note_y = USAGE_YES_HIT.1 + USAGE_YES_HIT.3 + 10;
        let note = "You can change this in settings";
        self.text_in_bounds(
            (body_x, note_y, body_width, 20),
            FONT_TINY,
            DIM,
            centered,
            note,
        );
    }

    fn choice(
        &self,
        frame: &Frame,
        hit: Hit,
        bounds: (i32, i32, i32, i32),
        tint: u32,
        label: &str,
    ) {
        let blend = if frame.is_pressed(hit) {
            0.55
        } else if frame.is_hovered(hit) {
            0.4
        } else {
            0.25
        };
        self.fill_rounded(
            bounds.0,
            bounds.1,
            bounds.2,
            bounds.3,
            8,
            mix(BACKGROUND, tint, blend),
        );
        self.text_in_bounds(
            (bounds.0, bounds.1, bounds.2, bounds.3),
            FONT_BODY,
            TEXT,
            DT_CENTER | DT_VCENTER,
            label,
        );
    }
}
