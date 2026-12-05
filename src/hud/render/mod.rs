mod breakdown;
mod enemies;
#[cfg(test)]
mod enemies_tests;
mod engine;
mod format;
mod frame;
mod graph;
mod hit;
mod icons;
mod layout;
mod log_panel;
mod main_panel;
mod party_board;
mod party_panel;
#[cfg(test)]
mod party_tests;
mod prompt;
mod style;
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
pub(crate) use main_panel::splits_visible_rows;
pub(crate) use theme::ease_out_cubic;

use crate::game::state::GameState;
use crate::hud::timeline;
use windows_sys::Win32::Graphics::Gdi::HDC;

pub(crate) struct Renderer {
    engine: engine::PageEngine,
    pub width: i32,
    pub height: i32,
    pub dpi: u32,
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
    pub(super) const fn rest(is_hovered: bool) -> Self {
        if is_hovered { Self::Hover } else { Self::Rest }
    }

    pub(super) const fn lit(self, is_on: bool) -> Self {
        match (self, is_on) {
            (Self::Rest, true) => Self::On,
            (Self::Hover, true) => Self::OnHover,
            _ => self,
        }
    }

    pub(super) const fn held(self, is_pressed: bool) -> Self {
        if is_pressed { Self::Pressed } else { self }
    }

    pub(super) const fn usable(self, is_enabled: bool) -> Self {
        if is_enabled { self } else { Self::Off }
    }

    pub(super) const fn class_name(self) -> &'static str {
        match self {
            Self::Off => "ctrl-off",
            Self::Rest => "ctrl-rest",
            Self::Hover => "ctrl-hover",
            Self::Pressed => "ctrl-pressed",
            Self::On => "ctrl-on",
            Self::OnHover => "ctrl-on-hover",
        }
    }
}

pub(super) fn css_hex(color: u32) -> String {
    let red = color & 0xff;
    let green = (color >> 8) & 0xff;
    let blue = (color >> 16) & 0xff;
    format!("#{red:02x}{green:02x}{blue:02x}")
}

impl Renderer {
    pub(crate) fn new(dpi: u32, logical_width: i32, logical_height: i32) -> Self {
        let engine = engine::PageEngine::new(dpi, logical_width, logical_height);
        Self {
            width: engine.width,
            height: engine.height,
            dpi: engine.dpi(),
            engine,
        }
    }

    pub(crate) fn for_main(dpi: u32, is_music_on: bool) -> Self {
        Self::new(dpi, LOGICAL_WIDTH, main_logical_height(is_music_on))
    }

    pub(crate) fn resize(&mut self, dpi: u32, logical_width: i32, logical_height: i32) {
        self.engine.resize(dpi, logical_width, logical_height);
        self.width = self.engine.width;
        self.height = self.engine.height;
        self.dpi = self.engine.dpi();
    }

    pub(crate) fn logical_width(&self) -> i32 {
        self.engine.logical_width()
    }

    pub(crate) fn logical_height(&self) -> i32 {
        self.engine.logical_height()
    }

    pub(crate) fn log_body_height(&self) -> i32 {
        (self.logical_height() - 56).max(120)
    }

    #[cfg(test)]
    pub(crate) fn body_height() -> i32 {
        LOG_BODY.3
    }

    pub(crate) fn device_pixels(&self, logical: i32) -> i32 {
        crate::numeric::to_i32(
            (crate::numeric::to_f32(logical) * self.engine.scale_factor()).round(),
        )
    }

    pub(crate) fn unscale(&self, pixels: i32) -> i32 {
        crate::numeric::to_i32(
            (crate::numeric::to_f32(pixels) / self.engine.scale_factor()).round(),
        )
    }

    pub(crate) fn blit_to(&self, hdc: HDC) {
        self.engine.blit_to(hdc);
    }

    pub(crate) fn rgba(&self, out: &mut Vec<u8>) {
        self.engine.copy_straight_rgba(out);
    }

    pub(crate) fn draw_main(&mut self, state: &GameState, frame: &Frame) {
        let (html, tip) =
            main_panel::render_main_html(state, frame, self.logical_width(), self.logical_height());
        let (tip_target, tip_text): (Option<&str>, Option<&str>) = match tip.as_ref() {
            Some((target, text)) => (Some(target.as_ref()), Some(text.as_ref())),
            None => (None, None),
        };
        self.engine
            .render_with_tooltip("", &html, tip_target, tip_text, false);
    }

    pub(crate) fn draw_main_vr(&mut self, state: &GameState, frame: &Frame) -> bool {
        let (html, _) =
            main_panel::render_main_html(state, frame, self.logical_width(), self.logical_height());
        self.engine.render("vr-mode", &html)
    }

    pub(crate) fn draw_party(&mut self, view: &PartyView<'_>) {
        let logical_width = self.logical_width();
        let logical_height = self.logical_height();
        let html = party_panel::render_party_html(view, logical_width, logical_height);
        let body_class = if view.is_vr { "vr-mode" } else { "" };
        let visible_rows = party_panel::visible_rows(logical_height);
        let tip = view.tip.filter(|_| !view.is_vr).map(|hit| {
            (
                format!("hit-{}", hit.attr_name()),
                view.pane.tip_for(hit, visible_rows),
            )
        });
        let (tip_target, tip_text): (Option<&str>, Option<&str>) = match tip.as_ref() {
            Some((target, text)) => (Some(target.as_ref()), Some(text.as_ref())),
            None => (None, None),
        };
        let tip_left_align = matches!(view.tip, Some(PartyHit::Row(_)));
        self.engine
            .render_with_tooltip(body_class, &html, tip_target, tip_text, tip_left_align);
    }

    pub(crate) fn draw_log(&mut self, source: Option<timeline::Source<'_>>, view: &LogView) {
        let html =
            log_panel::render_log_html(source, view, self.logical_width(), self.logical_height());
        let tip = view
            .tip
            .map(|hit| (format!("hit-{}", hit.attr_name()), hit.tip()));
        let (tip_target, tip_text) = match tip.as_ref() {
            Some((target, text)) => (Some(target.as_str()), Some(*text)),
            None => (None, None),
        };
        self.engine
            .render_with_tooltip("", &html, tip_target, tip_text, false);
    }

    #[cfg(test)]
    pub(crate) fn pixel_at(&self, px_x: i32, px_y: i32) -> u32 {
        self.engine.pixel_at(px_x, px_y)
    }

    #[cfg(test)]
    pub(crate) fn doc(&self) -> &pageframe_dom::BaseDocument {
        self.engine.doc()
    }

    #[cfg(test)]
    pub(crate) fn bgra_bytes(&self) -> &[u8] {
        self.engine.bgra_bytes()
    }

    #[cfg(test)]
    pub(crate) fn rgba_bytes(&self) -> &[u8] {
        self.engine.rgba_bytes()
    }

    #[cfg(test)]
    pub(crate) fn hit_rect_px(&self, hit_attr: &str) -> Option<(i32, i32, i32, i32)> {
        self.element_rect_px(&format!("hit-{hit_attr}"))
    }

    #[cfg(test)]
    pub(crate) fn hit_center_px(&self, hit_attr: &str) -> Option<(i32, i32)> {
        let (left, top, width, height) = self.hit_rect_px(hit_attr)?;
        if width <= 0 || height <= 0 {
            return None;
        }
        Some((left + width / 2, top + height / 2))
    }

    #[cfg(test)]
    pub(crate) fn element_rect_px(&self, id: &str) -> Option<(i32, i32, i32, i32)> {
        self.engine.element_rect_px(id)
    }

    #[cfg(test)]
    pub(crate) fn element_rect_logical(&self, id: &str) -> Option<(f32, f32, f32, f32)> {
        self.engine.element_rect_logical(id)
    }
}
