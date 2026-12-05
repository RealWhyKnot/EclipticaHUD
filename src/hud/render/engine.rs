use std::fmt::Write as _;
use std::sync::Arc;

#[cfg(test)]
use pageframe_dom::BaseDocument;
use pageframe_dom::{DocumentConfig, LocalName, Namespace, NodeId, QualName};
use pageframe_html::{HtmlDocument, HtmlProvider};
use pageframe_render::{ImageRenderer as _, VelloCpuImageRenderer};
use pageframe_traits::shell::{ColorScheme, Viewport};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HDC, SetDIBitsToDevice,
};

use super::style::HUD_CSS;
#[cfg(test)]
use super::theme::rgb;

fn physical_extent(logical: i32, scale: f32) -> i32 {
    crate::numeric::to_i32((crate::numeric::to_f32(logical.max(1)) * scale).round()).max(1)
}

fn byte_len(width: i32, height: i32) -> usize {
    crate::numeric::to_usize(width)
        .saturating_mul(crate::numeric::to_usize(height))
        .saturating_mul(4)
}

pub(crate) struct PageEngine {
    doc: HtmlDocument,
    root_id: NodeId,
    body_id: NodeId,
    tip_id: NodeId,
    vello: VelloCpuImageRenderer,
    rgba: Vec<u8>,
    bgra: Vec<u8>,
    dpi: u32,
    logical_width: i32,
    logical_height: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
    last_html: String,
    last_body_class: String,
    last_tip: Option<(String, String, bool)>,
    is_dirty: bool,
}

impl PageEngine {
    pub(crate) fn new(dpi: u32, logical_width: i32, logical_height: i32) -> Self {
        let dpi = dpi.max(1);
        let logical_width = logical_width.max(1);
        let logical_height = logical_height.max(1);
        let scale = crate::numeric::to_f32(dpi) / 96.0;
        let width = physical_extent(logical_width, scale);
        let height = physical_extent(logical_height, scale);
        let phys_width = crate::numeric::to_u32(width);
        let phys_height = crate::numeric::to_u32(height);

        let mut template = String::with_capacity(HUD_CSS.len() + 140);
        template.push_str("<!DOCTYPE html><html><head><style>");
        template.push_str(HUD_CSS);
        template.push_str(
            "</style></head><body id=\"hud-body\"><div id=\"hud-root\"></div><div id=\"hud-tip\"></div></body></html>",
        );

        let config = DocumentConfig {
            viewport: Some(Viewport::new(
                phys_width,
                phys_height,
                scale,
                ColorScheme::Dark,
            )),
            html_parser_provider: Some(Arc::new(HtmlProvider)),
            ..DocumentConfig::default()
        };
        let doc = HtmlDocument::from_html(&template, config);
        let body_id = doc
            .get_element_by_id("hud-body")
            .expect("hud-body element exists in initial template");
        let root_id = doc
            .get_element_by_id("hud-root")
            .expect("hud-root element exists in initial template");
        let tip_id = doc
            .get_element_by_id("hud-tip")
            .expect("hud-tip element exists in initial template");

        let vello = VelloCpuImageRenderer::new(phys_width, phys_height);
        let size = byte_len(width, height);

        Self {
            doc,
            root_id,
            body_id,
            tip_id,
            vello,
            rgba: vec![0; size],
            bgra: vec![0; size],
            dpi,
            logical_width,
            logical_height,
            width,
            height,
            last_html: String::new(),
            last_body_class: String::new(),
            last_tip: None,
            is_dirty: true,
        }
    }

    pub(crate) fn dpi(&self) -> u32 {
        self.dpi
    }

    pub(crate) fn logical_width(&self) -> i32 {
        self.logical_width
    }

    pub(crate) fn logical_height(&self) -> i32 {
        self.logical_height
    }

    pub(crate) fn scale_factor(&self) -> f32 {
        crate::numeric::to_f32(self.dpi) / 96.0
    }

    pub(crate) fn resize(&mut self, dpi: u32, logical_width: i32, logical_height: i32) {
        let dpi = dpi.max(1);
        let logical_width = logical_width.max(1);
        let logical_height = logical_height.max(1);
        if dpi == self.dpi
            && logical_width == self.logical_width
            && logical_height == self.logical_height
        {
            return;
        }
        self.dpi = dpi;
        self.logical_width = logical_width;
        self.logical_height = logical_height;
        let scale = self.scale_factor();
        self.width = physical_extent(logical_width, scale);
        self.height = physical_extent(logical_height, scale);
        let phys_width = crate::numeric::to_u32(self.width);
        let phys_height = crate::numeric::to_u32(self.height);
        self.doc.set_viewport(Viewport::new(
            phys_width,
            phys_height,
            scale,
            ColorScheme::Dark,
        ));
        self.vello.resize(phys_width, phys_height);
        let size = byte_len(self.width, self.height);
        self.rgba.resize(size, 0);
        self.bgra.resize(size, 0);
        self.is_dirty = true;
    }

    pub(crate) fn render(&mut self, body_class: &str, inner_html: &str) -> bool {
        self.render_with_tooltip(body_class, inner_html, None, None, false)
    }

    pub(crate) fn render_with_tooltip(
        &mut self,
        body_class: &str,
        inner_html: &str,
        tip_target_id: Option<&str>,
        tip_text: Option<&str>,
        tip_left_align: bool,
    ) -> bool {
        let wanted_tip = tip_target_id
            .zip(tip_text)
            .filter(|(_, text)| !text.is_empty());
        let same_tip = match (&self.last_tip, wanted_tip) {
            (None, None) => true,
            (Some((last_target, last_text, last_left)), Some((target, text))) => {
                last_target == target && last_text == text && *last_left == tip_left_align
            }
            _ => false,
        };
        let same_body = body_class == self.last_body_class;
        let same_html = inner_html == self.last_html;
        if !self.is_dirty && same_body && same_html && same_tip {
            return false;
        }

        let mut needs_layout = self.is_dirty;
        if !same_body || !same_html {
            let mut mutator = self.doc.mutate();
            if !same_body {
                let class_attr = QualName::new(None, Namespace::from(""), LocalName::from("class"));
                if body_class.is_empty() {
                    mutator.clear_attribute(self.body_id, class_attr);
                } else {
                    mutator.set_attribute(self.body_id, class_attr, body_class);
                }
            }
            if !same_html {
                mutator.set_inner_html(self.root_id, inner_html);
            }
            drop(mutator);
            needs_layout = true;
        }

        if let Some((target_id, text)) = wanted_tip {
            if needs_layout {
                self.doc.resolve(0.0);
            }
            if let Some(target_rect) = self.element_rect_logical(target_id) {
                self.place_tooltip(target_rect, text, tip_left_align);
            } else if self.last_tip.is_some() {
                self.clear_tooltip();
            }
        } else if self.last_tip.is_some() {
            self.clear_tooltip();
        } else if needs_layout {
            self.doc.resolve(0.0);
        }

        self.paint_frame();

        self.last_body_class.clear();
        self.last_body_class.push_str(body_class);
        self.last_html.clear();
        self.last_html.push_str(inner_html);
        self.last_tip =
            wanted_tip.map(|(target, text)| (target.to_owned(), text.to_owned(), tip_left_align));
        self.is_dirty = false;
        true
    }

    fn clear_tooltip(&mut self) {
        let mut mutator = self.doc.mutate();
        mutator.remove_and_drop_all_children(self.tip_id);
        drop(mutator);
        self.doc.resolve(0.0);
    }

    fn place_tooltip(&mut self, target: (f32, f32, f32, f32), text: &str, left_align: bool) {
        let view_width = crate::numeric::to_f32(self.logical_width);
        let view_height = crate::numeric::to_f32(self.logical_height);
        let max_width = (view_width - 16.0).max(80.0);
        let align_class = if left_align {
            "tooltip left"
        } else {
            "tooltip"
        };
        let mut tip_html = String::with_capacity(text.len() + 128);
        let _ = write!(
            tip_html,
            "<div id=\"hud-tip-box\" class=\"{align_class}\" style=\"left:0px;top:0px;max-width:{max_width:.1}px;\">"
        );
        escape_html(text, &mut tip_html);
        tip_html.push_str("</div>");

        let mut mutator = self.doc.mutate();
        mutator.set_inner_html(self.tip_id, &tip_html);
        drop(mutator);
        self.doc.resolve(0.0);

        let (tip_width, tip_height) = self
            .element_rect_logical("hud-tip-box")
            .map_or((max_width, 24.0), |(_, _, width, height)| (width, height));

        let (target_left, target_top, _, target_height) = target;
        let max_left = (view_width - 8.0 - tip_width).max(8.0);
        let clamped_left = target_left.clamp(8.0, max_left);
        let below = target_top + target_height + 6.0;
        let clamped_top = if below + tip_height <= view_height - 8.0 {
            below
        } else {
            (target_top - tip_height - 6.0).max(8.0)
        };

        if let Some(tip_node_id) = self.doc.get_element_by_id("hud-tip-box") {
            let left_px = format!("{clamped_left:.1}px");
            let top_px = format!("{clamped_top:.1}px");
            let mut mutator = self.doc.mutate();
            mutator.set_style_property(tip_node_id, "left", &left_px);
            mutator.set_style_property(tip_node_id, "top", &top_px);
            drop(mutator);
            self.doc.resolve(0.0);
        }
    }

    fn paint_frame(&mut self) {
        let scale = f64::from(self.scale_factor());
        let phys_width = crate::numeric::to_u32(self.width);
        let phys_height = crate::numeric::to_u32(self.height);
        let doc = &mut self.doc;
        self.vello.reset();
        self.vello.render_to_vec(
            |scene| {
                pageframe_paint::paint_scene(scene, doc, scale, phys_width, phys_height, 0, 0);
            },
            &mut self.rgba,
        );
        self.bgra.resize(self.rgba.len(), 0);
        let (src_chunks, _) = self.rgba.as_chunks::<4>();
        let (dst_chunks, _) = self.bgra.as_chunks_mut::<4>();
        for (src_px, dst_px) in src_chunks.iter().zip(dst_chunks.iter_mut()) {
            dst_px[0] = src_px[2];
            dst_px[1] = src_px[1];
            dst_px[2] = src_px[0];
            dst_px[3] = src_px[3];
        }
    }

    pub(crate) fn blit_to(&self, hdc: HDC) {
        let phys_width = crate::numeric::to_u32(self.width);
        let phys_height = crate::numeric::to_u32(self.height);
        let expected_bytes = byte_len(self.width, self.height);
        if phys_width == 0 || phys_height == 0 || self.bgra.len() < expected_bytes {
            return;
        }
        // SAFETY: BITMAPINFO is a plain Win32 C struct where all-zero is a valid initial state.
        let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
        info.bmiHeader.biSize = crate::numeric::to_u32(std::mem::size_of::<BITMAPINFOHEADER>());
        info.bmiHeader.biWidth = self.width;
        info.bmiHeader.biHeight = -self.height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        // SAFETY: `self.bgra` holds at least `width * height * 4` bytes matching `info`, and `hdc` is a live caller DC.
        unsafe {
            SetDIBitsToDevice(
                hdc,
                0,
                0,
                phys_width,
                phys_height,
                0,
                0,
                0,
                phys_height,
                self.bgra.as_ptr().cast(),
                &raw const info,
                DIB_RGB_COLORS,
            );
        }
    }

    pub(crate) fn copy_straight_rgba(&self, out: &mut Vec<u8>) {
        out.resize(self.rgba.len(), 0);
        let (src_chunks, _) = self.rgba.as_chunks::<4>();
        let (dst_chunks, _) = out.as_chunks_mut::<4>();
        for (src_px, dst_px) in src_chunks.iter().zip(dst_chunks.iter_mut()) {
            let [red, green, blue, alpha] = *src_px;
            match alpha {
                0 => *dst_px = [0, 0, 0, 0],
                255 => *dst_px = [red, green, blue, 255],
                _ => {
                    let denom = u32::from(alpha);
                    let half = denom / 2;
                    let unpremul = |channel: u8| {
                        crate::numeric::to_u8(((u32::from(channel) * 255 + half) / denom).min(255))
                    };
                    dst_px[0] = unpremul(red);
                    dst_px[1] = unpremul(green);
                    dst_px[2] = unpremul(blue);
                    dst_px[3] = alpha;
                }
            }
        }
    }

    pub(crate) fn hit_stack(&self, px_x: i32, px_y: i32) -> Vec<String> {
        let scale = self.scale_factor();
        let logical_x = crate::numeric::to_f32(px_x) / scale;
        let logical_y = crate::numeric::to_f32(px_y) / scale;
        let mut hits = Vec::new();
        let mut current = self.doc.element_from_point(logical_x, logical_y);
        while let Some(node_id) = current {
            let Some(node) = self.doc.get_node(node_id) else {
                break;
            };
            if let Some(value) = node
                .attrs()
                .and_then(|attrs| {
                    attrs
                        .iter()
                        .find(|attr| AsRef::<str>::as_ref(&attr.name.local) == "data-hit")
                })
                .map(|attr| attr.value.as_str())
                && !value.is_empty()
            {
                hits.push(value.to_owned());
            }
            current = node.parent;
        }
        hits
    }

    pub(crate) fn element_rect_logical(&self, id: &str) -> Option<(f32, f32, f32, f32)> {
        let node_id = self.doc.get_element_by_id(id)?;
        let rect = self.doc.get_client_bounding_rect(node_id)?;
        Some((
            crate::numeric::to_f32(rect.x),
            crate::numeric::to_f32(rect.y),
            crate::numeric::to_f32(rect.width),
            crate::numeric::to_f32(rect.height),
        ))
    }

    pub(crate) fn element_rect_px(&self, id: &str) -> Option<(i32, i32, i32, i32)> {
        let (left, top, width, height) = self.element_rect_logical(id)?;
        let scale = self.scale_factor();
        Some((
            crate::numeric::to_i32((left * scale).round()),
            crate::numeric::to_i32((top * scale).round()),
            crate::numeric::to_i32((width * scale).round()),
            crate::numeric::to_i32((height * scale).round()),
        ))
    }

    #[cfg(test)]
    pub(crate) fn pixel_at(&self, px_x: i32, px_y: i32) -> u32 {
        if px_x < 0 || px_y < 0 || px_x >= self.width || px_y >= self.height {
            return 0;
        }
        let offset = crate::numeric::to_usize(px_y)
            .saturating_mul(crate::numeric::to_usize(self.width))
            .saturating_add(crate::numeric::to_usize(px_x))
            .saturating_mul(4);
        let Some(end) = offset.checked_add(4) else {
            return 0;
        };
        if let Some(&[red, green, blue, _]) = self.rgba.get(offset..end) {
            rgb(u32::from(red), u32::from(green), u32::from(blue))
        } else {
            0
        }
    }

    #[cfg(test)]
    pub(crate) fn doc(&self) -> &BaseDocument {
        &self.doc
    }

    #[cfg(test)]
    pub(crate) fn bgra_bytes(&self) -> &[u8] {
        &self.bgra
    }

    #[cfg(test)]
    pub(crate) fn rgba_bytes(&self) -> &[u8] {
        &self.rgba
    }
}

pub(crate) fn escape_html(text: &str, out: &mut String) {
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(character),
        }
    }
}
