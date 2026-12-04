mod breakdown;
mod enemies;
#[cfg(test)]
mod enemies_tests;
mod format;
mod frame;
mod graph;
mod hit;
mod layout;
mod log_panel;
mod main_panel;
mod party_board;
mod party_panel;
#[cfg(test)]
mod party_tests;
mod prompt;
#[cfg(test)]
mod tests;
mod theme;
#[cfg(test)]
mod tour;

pub(crate) use format::group_digits;
pub(crate) use frame::{
    DamageMode, Environment, Frame, LogView, PartyFight, PartyPane, PartyView, RunSync,
};
pub(crate) use hit::{
    DELETE_ARMED, DELETE_BUSY, Hit, Info, LogHit, PartyHit, PartyHitOptions, Pointer, is_tip_ready,
};
pub(crate) use layout::*;
pub(crate) use theme::ease_out_cubic;

use theme::{
    ACCENT, BACKGROUND, CARD, CARD_HIGHLIGHT, CONTROL_HOVER, EDGE, FONT_GLYPH, FONT_LABEL,
    FONT_TINY, INK_OFF, TEXT, mix,
};
use windows_sys::Win32::Foundation::{RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen, CreateSolidBrush,
    DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT,
    DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW,
    FF_DONTCARE, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, FillRect, GetStockObject, GetTextExtentPoint32W,
    GetTextMetricsW, HBITMAP, HDC, HFONT, NULL_BRUSH, NULL_PEN, OUT_DEFAULT_PRECIS, PS_INSIDEFRAME,
    RoundRect, SelectObject, SetBkMode, SetTextColor, SetViewportOrgEx, TEXTMETRICW, TRANSPARENT,
};

pub(crate) struct Renderer {
    pub width: i32,
    pub height: i32,
    logical_height: i32,
    is_music_on: bool,
    pub device_context: HDC,
    bitmap: HBITMAP,
    pub bits: *mut u8,
    scale: f32,
    fonts: [HFONT; 6],
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Control {
    Off,
    Rest,
    Hover,
    Pressed,
    On,
    OnHover,
}

impl Control {
    pub(super) const fn rest(is_hovered: bool) -> Control {
        if is_hovered {
            Control::Hover
        } else {
            Control::Rest
        }
    }

    pub(super) const fn lit(self, is_on: bool) -> Control {
        match (self, is_on) {
            (Control::Rest, true) => Control::On,
            (Control::Hover, true) => Control::OnHover,
            _ => self,
        }
    }

    pub(super) const fn held(self, is_pressed: bool) -> Control {
        if is_pressed { Control::Pressed } else { self }
    }

    pub(super) const fn usable(self, is_enabled: bool) -> Control {
        if is_enabled { self } else { Control::Off }
    }
}

impl Renderer {
    pub(crate) fn new(dpi: u32, logical_width: i32, logical_height: i32) -> Self {
        let scale = crate::numeric::to_f32(dpi) / 96.0;
        let width = crate::numeric::to_i32(crate::numeric::to_f32(logical_width) * scale);
        let height = crate::numeric::to_i32(crate::numeric::to_f32(logical_height) * scale);
        // SAFETY: the DC, bitmap and fonts created here are owned by the returned Renderer and freed in Drop.
        unsafe {
            let device_context = CreateCompatibleDC(std::ptr::null_mut());
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = crate::numeric::to_u32(std::mem::size_of::<BITMAPINFOHEADER>());
            info.bmiHeader.biWidth = width;
            info.bmiHeader.biHeight = -height;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(
                device_context,
                &raw const info,
                DIB_RGB_COLORS,
                &raw mut bits,
                std::ptr::null_mut(),
                0,
            );
            SelectObject(device_context, bitmap.cast());
            SetBkMode(device_context, crate::numeric::to_i32(TRANSPARENT));
            let font = |points: i32, weight: i32, face: &str| {
                let name = wide(face);
                CreateFontW(
                    -crate::numeric::to_i32(crate::numeric::to_f32(points) * scale),
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    u32::from(DEFAULT_CHARSET),
                    u32::from(OUT_DEFAULT_PRECIS),
                    u32::from(CLIP_DEFAULT_PRECIS),
                    u32::from(CLEARTYPE_QUALITY),
                    u32::from(DEFAULT_PITCH | FF_DONTCARE),
                    name.as_ptr(),
                )
            };
            let fonts = [
                font(11, FW_NORMAL.cast_signed(), "Segoe UI\0"),
                font(13, FW_NORMAL.cast_signed(), "Segoe UI\0"),
                font(11, FW_SEMIBOLD.cast_signed(), "Segoe UI\0"),
                font(16, FW_SEMIBOLD.cast_signed(), "Segoe UI\0"),
                font(26, FW_BOLD.cast_signed(), "Segoe UI\0"),
                font(10, FW_NORMAL.cast_signed(), "Segoe MDL2 Assets\0"),
            ];
            Renderer {
                width,
                height,
                logical_height,
                is_music_on: false,
                device_context,
                bitmap,
                bits: bits.cast::<u8>(),
                scale,
                fonts,
            }
        }
    }

    pub(crate) fn for_main(dpi: u32, is_music_on: bool) -> Self {
        let mut renderer = Self::new(dpi, LOGICAL_WIDTH, main_logical_height(is_music_on));
        renderer.is_music_on = is_music_on;
        renderer
    }

    pub(super) fn is_music_on(&self) -> bool {
        self.is_music_on
    }

    fn device_pixels(&self, logical: i32) -> i32 {
        crate::numeric::to_i32(crate::numeric::to_f32(logical) * self.scale)
    }

    fn fill(&self, left: i32, top: i32, width: i32, height: i32, color: u32) {
        // SAFETY: `self.device_context` is this renderer's live DC, and the brush made here is deleted before returning.
        unsafe {
            let brush = CreateSolidBrush(color);
            let bounds = RECT {
                left: self.device_pixels(left),
                top: self.device_pixels(top),
                right: self.device_pixels(left + width),
                bottom: self.device_pixels(top + height),
            };
            FillRect(self.device_context, &raw const bounds, brush);
            DeleteObject(brush.cast());
        }
    }

    fn fill_rounded(&self, left: i32, top: i32, width: i32, height: i32, radius: i32, color: u32) {
        // SAFETY: `self.device_context` is this renderer's live DC, and the objects selected here are restored and deleted before returning.
        unsafe {
            let old_pen = SelectObject(self.device_context, GetStockObject(NULL_PEN).cast());
            let brush = CreateSolidBrush(color);
            let old_brush = SelectObject(self.device_context, brush.cast());
            RoundRect(
                self.device_context,
                self.device_pixels(left),
                self.device_pixels(top),
                self.device_pixels(left + width) + 1,
                self.device_pixels(top + height) + 1,
                self.device_pixels(radius * 2),
                self.device_pixels(radius * 2),
            );
            SelectObject(self.device_context, old_brush);
            SelectObject(self.device_context, old_pen);
            DeleteObject(brush.cast());
        }
    }

    fn shifted(&self, offset_y: i32, draw: impl FnOnce()) {
        // SAFETY: `self.device_context` is this renderer's live DC, and a null old-origin pointer is allowed.
        unsafe {
            SetViewportOrgEx(
                self.device_context,
                0,
                self.device_pixels(offset_y),
                std::ptr::null_mut(),
            )
        };
        draw();
        // SAFETY: `self.device_context` is this renderer's live DC, and a null old-origin pointer is allowed.
        unsafe { SetViewportOrgEx(self.device_context, 0, 0, std::ptr::null_mut()) };
    }

    fn bar(&self, left: i32, top: i32, width: i32, height: i32, fraction: f32, color: u32) {
        self.bar_on((left, top, width, height), fraction, color, CARD);
    }

    fn bar_on(
        &self,
        (left, top, width, height): (i32, i32, i32, i32),
        fraction: f32,
        color: u32,
        track: u32,
    ) {
        self.fill_rounded(left, top, width, height, height / 2, track);
        let filled_width =
            crate::numeric::to_i32(crate::numeric::to_f32(width) * fraction.clamp(0.0, 1.0));
        if filled_width >= height {
            self.fill_rounded(left, top, filled_width, height, height / 2, color);
        }
    }

    fn dot(&self, left: i32, top: i32, diameter: i32, color: u32) {
        self.fill_rounded(left, top, diameter, diameter, diameter / 2, color);
    }

    fn text(
        &self,
        (left, top, width): (i32, i32, i32),
        font: usize,
        color: u32,
        flags: u32,
        label: &str,
    ) {
        self.text_in_bounds((left, top, width, 40), font, color, flags, label);
    }

    fn text_in_bounds(
        &self,
        (left, top, width, height): (i32, i32, i32, i32),
        font: usize,
        color: u32,
        flags: u32,
        text: &str,
    ) {
        if text.is_empty() {
            return;
        }
        // SAFETY: `self.device_context` and the font are owned by this renderer, and the text buffer outlives the call.
        unsafe {
            SelectObject(self.device_context, self.fonts[font].cast());
            SetTextColor(self.device_context, color);
            let mut bounds = RECT {
                left: self.device_pixels(left),
                top: self.device_pixels(top),
                right: self.device_pixels(left + width),
                bottom: self.device_pixels(top) + self.device_pixels(height),
            };
            let mut buf = wide(text);
            DrawTextW(
                self.device_context,
                buf.as_mut_ptr(),
                crate::numeric::to_i32(buf.len()),
                &raw mut bounds,
                flags | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
            );
        }
    }

    pub(super) fn text_width(&self, font: usize, text: &str) -> i32 {
        let buf: Vec<u16> = text.encode_utf16().collect();
        let mut size = SIZE { cx: 0, cy: 0 };
        // SAFETY: `self.device_context` and the font are owned by this renderer, and the pointer and length describe `buf`.
        unsafe {
            SelectObject(self.device_context, self.fonts[font].cast());
            GetTextExtentPoint32W(
                self.device_context,
                buf.as_ptr(),
                crate::numeric::to_i32(buf.len()),
                &raw mut size,
            );
        }
        size.cx
    }

    fn outline(&self, left: i32, top: i32, width: i32, height: i32, radius: i32, color: u32) {
        // SAFETY: `self.device_context` is this renderer's live DC, and the pen made here is deselected and deleted before returning.
        unsafe {
            let pen = CreatePen(PS_INSIDEFRAME, self.device_pixels(1).max(1), color);
            let old_pen = SelectObject(self.device_context, pen.cast());
            let old_brush = SelectObject(self.device_context, GetStockObject(NULL_BRUSH).cast());
            RoundRect(
                self.device_context,
                self.device_pixels(left),
                self.device_pixels(top),
                self.device_pixels(left + width),
                self.device_pixels(top + height),
                self.device_pixels(radius * 2),
                self.device_pixels(radius * 2),
            );
            SelectObject(self.device_context, old_brush);
            SelectObject(self.device_context, old_pen);
            DeleteObject(pen.cast());
        }
    }

    fn control(&self, bounds: (i32, i32, i32, i32), control: Control) -> u32 {
        let (left, top, width, height) = bounds;
        match control {
            Control::Off => INK_OFF,
            Control::Rest => {
                self.outline(left, top, width, height, 6, EDGE);
                TEXT
            }
            Control::Hover => {
                self.fill_rounded(left, top, width, height, 6, CONTROL_HOVER);
                self.outline(left, top, width, height, 6, EDGE);
                TEXT
            }
            Control::Pressed | Control::On => {
                self.fill_rounded(left, top, width, height, 6, ACCENT);
                BACKGROUND
            }
            Control::OnHover => {
                self.fill_rounded(left, top, width, height, 6, mix(ACCENT, TEXT, 0.2));
                BACKGROUND
            }
        }
    }

    fn glyph_button(&self, button: (i32, i32, i32, i32), control: Control, glyph: &str) {
        let ink = self.control(button, control);
        let (left, top, width, height) = button;
        self.text_in_bounds(
            (left, top, width, height),
            FONT_GLYPH,
            ink,
            DT_CENTER | DT_VCENTER,
            glyph,
        );
    }

    fn text_button(&self, button: (i32, i32, i32, i32), control: Control, label: &str) {
        let ink = self.control(button, control);
        let (left, top, width, height) = button;
        self.text_in_bounds(
            (left, top, width, height),
            FONT_LABEL,
            ink,
            DT_CENTER | DT_VCENTER,
            label,
        );
    }

    fn link(
        &self,
        (left, top, width, height): (i32, i32, i32, i32),
        font: usize,
        color: u32,
        flags: u32,
        label: &str,
    ) {
        self.text_in_bounds(
            (left, top, width, height),
            font,
            color,
            flags | DT_VCENTER,
            label,
        );
        let label_width = self.unscale(self.text_width(font, label)).min(width);
        let label_x = if flags & DT_RIGHT != 0 {
            left + width - label_width
        } else if flags & DT_CENTER != 0 {
            left + (width - label_width) / 2
        } else {
            left
        };
        let (cell, ascent) = self.font_metrics(font);
        let text_top = self.device_pixels(top) + (self.device_pixels(height) - cell) / 2;
        let base = text_top + ascent + self.device_pixels(1).max(1);
        let thick = self.device_pixels(1).max(1);
        // SAFETY: `self.device_context` is this renderer's live DC, and the brush made here is deleted before returning.
        unsafe {
            let brush = CreateSolidBrush(color);
            let bounds = RECT {
                left: self.device_pixels(label_x),
                top: base,
                right: self.device_pixels(label_x + label_width),
                bottom: base + thick,
            };
            FillRect(self.device_context, &raw const bounds, brush);
            DeleteObject(brush.cast());
        }
    }

    pub(super) fn font_metrics(&self, font: usize) -> (i32, i32) {
        // SAFETY: `self.device_context` and the font are owned by this renderer, and `metrics` is a live TEXTMETRICW.
        unsafe {
            SelectObject(self.device_context, self.fonts[font].cast());
            let mut metrics: TEXTMETRICW = std::mem::zeroed();
            GetTextMetricsW(self.device_context, &raw mut metrics);
            (metrics.tmHeight, metrics.tmAscent)
        }
    }

    pub(super) fn tip_lines<'text>(
        &self,
        text: &'text str,
        window_width: i32,
    ) -> (i32, Vec<&'text str>) {
        let max = window_width - 16;
        if text.contains('\n') {
            let mut lines = Vec::new();
            let mut widest_px = 0;
            for segment in text.split('\n') {
                if self.text_width(FONT_TINY, segment) + self.device_pixels(TIP_PADDING)
                    <= self.device_pixels(max)
                {
                    widest_px = widest_px.max(self.text_width(FONT_TINY, segment));
                    lines.push(segment);
                } else if let Some((first, second)) = segment
                    .match_indices(' ')
                    .map(|(split, _)| (&segment[..split], &segment[split + 1..]))
                    .min_by_key(|(first, second)| {
                        self.text_width(FONT_TINY, first)
                            .max(self.text_width(FONT_TINY, second))
                    })
                {
                    widest_px = widest_px
                        .max(self.text_width(FONT_TINY, first))
                        .max(self.text_width(FONT_TINY, second));
                    lines.push(first);
                    lines.push(second);
                } else {
                    widest_px = widest_px.max(self.text_width(FONT_TINY, segment));
                    lines.push(segment);
                }
            }
            let width = (self.unscale(widest_px) + 1 + TIP_PADDING).min(max);
            return (width, lines);
        }
        let width = (crate::numeric::to_i32(text.chars().count()) * 6 + 20).min(max);
        if self.text_width(FONT_TINY, text) + self.device_pixels(TIP_INSET)
            <= self.device_pixels(width)
        {
            return (width, vec![text]);
        }
        let widest = |first: &str, second: &str| {
            self.text_width(FONT_TINY, first)
                .max(self.text_width(FONT_TINY, second))
        };
        let Some((first, second)) = text
            .match_indices(' ')
            .map(|(split, _)| (&text[..split], &text[split + 1..]))
            .min_by_key(|(first, second)| widest(first, second))
        else {
            return (width, vec![text]);
        };
        let width = (self.unscale(widest(first, second)) + 1 + TIP_PADDING).min(max);
        (width, vec![first, second])
    }

    fn tooltip(
        &self,
        near: (i32, i32, i32, i32),
        text: &str,
        window_width: i32,
        window_height: i32,
    ) {
        let (width, lines) = self.tip_lines(text, window_width);
        let height = if lines.len() == 1 {
            24
        } else {
            8 + TIP_LINE_HEIGHT * crate::numeric::to_i32(lines.len())
        };
        let left = near.0.clamp(8, window_width - 8 - width);
        let below = near.1 + near.3 + 6;
        let top = if below + height <= window_height - 8 {
            below
        } else {
            (near.1 - height - 6).max(8)
        };
        self.fill_rounded(left, top, width, height, 6, ACCENT);
        self.fill_rounded(left + 1, top + 1, width - 2, height - 2, 5, CARD_HIGHLIGHT);
        if let [line] = lines[..] {
            self.text_in_bounds(
                (left, top, width, 24),
                FONT_TINY,
                TEXT,
                DT_CENTER | DT_VCENTER,
                line,
            );
            return;
        }
        let is_structured = text.contains('\n');
        let (text_left, text_width, align) = if is_structured {
            (left + 8, width - 16, DT_LEFT)
        } else {
            (left, width, DT_CENTER)
        };
        for (index, line) in lines.iter().enumerate() {
            let line_y = top + 4 + TIP_LINE_HEIGHT * crate::numeric::to_i32(index);
            self.text_in_bounds(
                (text_left, line_y, text_width, TIP_LINE_HEIGHT),
                FONT_TINY,
                TEXT,
                align | DT_VCENTER,
                line,
            );
        }
    }

    pub(crate) fn body_height() -> i32 {
        LOG_BODY.3
    }

    pub(crate) fn unscale(&self, value: i32) -> i32 {
        crate::numeric::to_i32(crate::numeric::to_f32(value) / self.scale)
    }

    pub(crate) fn rgba(&self, out: &mut Vec<u8>) {
        let size = crate::numeric::to_usize(self.width * self.height * 4);
        out.resize(size, 0);
        // SAFETY: `bits` points at the DIB section's width * height * 4 bytes, which live as long as `self`.
        let source = unsafe { std::slice::from_raw_parts(self.bits, size) };
        let (target, _) = out.as_chunks_mut::<4>();
        let (source_pixels, _) = source.as_chunks::<4>();
        for (target_pixel, source_pixel) in target.iter_mut().zip(source_pixels) {
            target_pixel[0] = source_pixel[2];
            target_pixel[1] = source_pixel[1];
            target_pixel[2] = source_pixel[0];
            target_pixel[3] = 255;
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        // SAFETY: the fonts, bitmap and DC were created in `new` and are freed exactly once here.
        unsafe {
            for font in self.fonts {
                DeleteObject(font.cast());
            }
            DeleteObject(self.bitmap.cast());
            DeleteDC(self.device_context);
        }
    }
}
