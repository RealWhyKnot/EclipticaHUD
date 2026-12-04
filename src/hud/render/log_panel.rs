use super::frame::LogView;
use super::hit::LogHit;
use super::layout::{
    LOG_BODY, LOG_CLOSE_BUTTON, LOG_COUNT, LOG_HEIGHT, LOG_TAB_HEIGHT, LOG_TAB_TOP, LOG_TABS,
    LOG_TRACK, LOG_WIDTH,
};
use super::theme::{
    ACCENT, BACKGROUND, CARD, CARD_HIGHLIGHT, DANGER, DIM, EDGE, FONT_BODY, FONT_LABEL, FONT_TINY,
    GLYPH_CLOSE, TEXT, mix,
};
use super::{Control, Renderer};
use crate::game::event::format_clock;
use crate::game::names::boss_name;
use crate::game::run::base_name;
use crate::game::source::{describe_source, is_generic_attacker};
use crate::hud::timeline::{self, Row};
use windows_sys::Win32::Graphics::Gdi::{
    DT_CENTER, DT_LEFT, DT_RIGHT, DT_VCENTER, GdiFlush, IntersectClipRect, RestoreDC, SaveDC,
};

struct LogRow<'text> {
    mark: u32,
    timestamp: u64,
    tag: (&'text str, usize, u32),
    who: (&'text str, u32),
    what: Option<&'text str>,
}

impl Renderer {
    pub(crate) fn draw_log(&mut self, src: Option<timeline::Source<'_>>, view: &LogView) {
        self.fill(0, 0, LOG_WIDTH, LOG_HEIGHT, BACKGROUND);
        let rows = timeline::timeline(src, view.filter);
        self.text_in_bounds(
            (14, LOG_TAB_TOP, 74, LOG_TAB_HEIGHT),
            FONT_LABEL,
            ACCENT,
            DT_LEFT | DT_VCENTER,
            "EVENT LOG",
        );
        let count = match rows
            .iter()
            .filter(|row| !matches!(row, Row::Fight(_)))
            .count()
        {
            0 => "nothing yet".to_string(),
            1 => "1 event".to_string(),
            events => format!("{events} events"),
        };
        let (count_x, count_y, count_width, count_height) = LOG_COUNT;
        self.text_in_bounds(
            (count_x, count_y, count_width, count_height),
            FONT_TINY,
            DIM,
            DT_LEFT | DT_VCENTER,
            &count,
        );
        for (filter, label, tab_x, tab_width) in LOG_TABS {
            let control =
                Control::rest(view.hover == Some(LogHit::Tab(filter))).lit(view.filter == filter);
            self.text_button(
                (tab_x, LOG_TAB_TOP, tab_width, LOG_TAB_HEIGHT),
                control,
                label,
            );
        }
        let close = Control::rest(view.hover == Some(LogHit::Close));
        self.glyph_button(LOG_CLOSE_BUTTON, close, GLYPH_CLOSE);

        let (body_x, body_y, body_width, body_height) = LOG_BODY;
        if rows.is_empty() {
            let message = "nothing logged yet";
            self.text_in_bounds(
                (body_x, body_y, body_width, body_height),
                FONT_BODY,
                DIM,
                DT_CENTER | DT_VCENTER,
                message,
            );
            if let Some(hit) = view.tip {
                self.tooltip(hit.bounds(view.thumb), hit.tip(), LOG_WIDTH, LOG_HEIGHT);
            }
            // SAFETY: GdiFlush takes no arguments and only waits for pending drawing.
            unsafe { GdiFlush() };
            return;
        }
        self.draw_rows(&rows, view);
        let row_count = rows.len();
        if let Some((thumb_y, thumb_height)) = timeline::thumb(row_count, body_height, view.scroll)
        {
            let (track_x, track_y, track_width, track_height) = LOG_TRACK;
            self.fill_rounded(track_x, track_y, track_width, track_height, 3, CARD);
            let is_lit = view.is_dragging || view.hover == Some(LogHit::Thumb);
            let color = if is_lit {
                ACCENT
            } else {
                mix(EDGE, DIM, view.thumb_progress)
            };
            self.fill_rounded(
                track_x,
                track_y + thumb_y,
                track_width,
                thumb_height,
                3,
                color,
            );
        }
        if let Some(hit) = view.tip {
            self.tooltip(hit.bounds(view.thumb), hit.tip(), LOG_WIDTH, LOG_HEIGHT);
        }
        // SAFETY: GdiFlush takes no arguments and only waits for pending drawing.
        unsafe { GdiFlush() };
    }

    fn draw_rows(&self, rows: &[Row], view: &LogView) {
        let (body_x, body_y, body_width, body_height) = LOG_BODY;
        // SAFETY: `self.device_context` is this renderer's live DC, and the state saved here is restored before returning.
        unsafe {
            let saved = SaveDC(self.device_context);
            IntersectClipRect(
                self.device_context,
                self.device_pixels(body_x),
                self.device_pixels(body_y),
                self.device_pixels(body_x + body_width),
                self.device_pixels(body_y + body_height),
            );
            let first = crate::numeric::to_usize(
                (view.scroll / crate::numeric::to_f32(timeline::ROW_HEIGHT))
                    .floor()
                    .max(0.0),
            );
            let mut row_y = body_y + (crate::numeric::to_i32(first) * timeline::ROW_HEIGHT)
                - crate::numeric::to_i32(view.scroll)
                + crate::numeric::to_i32(view.slide);
            for row in rows.iter().skip(first) {
                if row_y > body_y + body_height {
                    break;
                }
                self.draw_log_row(body_x, row_y, body_width, row);
                row_y += timeline::ROW_HEIGHT;
            }
            RestoreDC(self.device_context, saved);
        }
    }

    fn draw_log_row(&self, left: i32, top: i32, width: i32, row: &Row) {
        match row {
            Row::Fight(fight) => {
                self.fill(left, top + 12, width, 1, CARD_HIGHLIGHT);
                let name = boss_name(base_name(&fight.name));
                let label = format!("{name}  {}", &format_clock(fight.start_timestamp)[..5]);
                let label_width = crate::numeric::to_i32(label.chars().count()) * 7 + 16;
                self.fill(left, top, label_width, timeline::ROW_HEIGHT, BACKGROUND);
                self.text_in_bounds(
                    (left + 4, top, label_width, timeline::ROW_HEIGHT),
                    FONT_LABEL,
                    DIM,
                    DT_LEFT | DT_VCENTER,
                    &label,
                );
            }
            Row::Hit(hit) => {
                let (who, attack) = describe_source(&hit.source);
                let who_color = if is_generic_attacker(&who) { DIM } else { TEXT };
                self.log_row(
                    left,
                    top,
                    width,
                    &LogRow {
                        mark: DANGER,
                        timestamp: hit.timestamp,
                        tag: (&hit.amount.to_string(), FONT_BODY, DANGER),
                        who: (&who, who_color),
                        what: Some(&attack),
                    },
                );
            }
            Row::Target(target) => self.log_row(
                left,
                top,
                width,
                &LogRow {
                    mark: ACCENT,
                    timestamp: target.timestamp,
                    tag: ("aggro", FONT_TINY, ACCENT),
                    who: (&target.player, TEXT),
                    what: Some(&boss_name(base_name(&target.boss))),
                },
            ),
            Row::Death { timestamp, .. } => self.log_row(
                left,
                top,
                width,
                &LogRow {
                    mark: DANGER,
                    timestamp: *timestamp,
                    tag: ("death", FONT_TINY, DANGER),
                    who: ("you died", DANGER),
                    what: None,
                },
            ),
        }
    }

    fn log_row(&self, left: i32, top: i32, width: i32, row: &LogRow) {
        let middle_left = DT_LEFT | DT_VCENTER;
        let height = timeline::ROW_HEIGHT;
        self.fill_rounded(left, top + 5, 3, height - 10, 1, row.mark);
        self.text_in_bounds(
            (left + 12, top, 62, height),
            FONT_TINY,
            DIM,
            middle_left,
            &format_clock(row.timestamp),
        );
        let (tag, font, color) = row.tag;
        self.text_in_bounds(
            (left + 76, top, 44, height),
            font,
            color,
            DT_RIGHT | DT_VCENTER,
            tag,
        );
        let who_width = if row.what.is_some() { 120 } else { width - 130 };
        self.text_in_bounds(
            (left + 130, top, who_width, height),
            FONT_BODY,
            row.who.1,
            middle_left,
            row.who.0,
        );
        if let Some(what) = row.what {
            self.text_in_bounds(
                (left + 254, top, width - 254, height),
                FONT_BODY,
                DIM,
                middle_left,
                what,
            );
        }
    }
}
