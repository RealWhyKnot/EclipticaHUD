pub(super) const BACKGROUND: u32 = rgb(0x14, 0x14, 0x1c);
pub(super) const CARD: u32 = rgb(0x1d, 0x1d, 0x29);
pub(super) const CARD_HIGHLIGHT: u32 = rgb(0x2a, 0x2a, 0x3c);
pub(super) const TEXT: u32 = rgb(0xe9, 0xe9, 0xf2);
pub(super) const DIM: u32 = rgb(0x94, 0x94, 0xac);
pub(super) const ACCENT: u32 = rgb(0x8a, 0x6c, 0xff);
pub(super) const DANGER: u32 = rgb(0xff, 0x5c, 0x7c);
pub(super) const AMBER: u32 = rgb(0xff, 0xc8, 0x57);
pub(super) const GOOD: u32 = rgb(0x57, 0xd9, 0x9a);
pub(super) const EDGE: u32 = rgb(0x74, 0x74, 0x8f);
pub(super) const CONTROL_HOVER: u32 = rgb(0x3a, 0x3a, 0x52);
pub(super) const INK_OFF: u32 = rgb(0x55, 0x55, 0x6b);

pub(super) const fn rgb(red: u32, green: u32, blue: u32) -> u32 {
    red | (green << 8) | (blue << 16)
}

pub(super) fn interpolate(start: f32, end: f32, progress: f32) -> f32 {
    start + (end - start) * progress
}

pub(crate) fn ease_out_cubic(progress: f32) -> f32 {
    let remaining = 1.0 - progress.clamp(0.0, 1.0);
    1.0 - remaining * remaining * remaining
}

pub(super) fn mix(start: u32, end: u32, progress: f32) -> u32 {
    let channel = |shift: u32| {
        let start_channel = crate::numeric::to_f32((start >> shift) & 0xff);
        let end_channel = crate::numeric::to_f32((end >> shift) & 0xff);
        crate::numeric::to_u32(interpolate(
            start_channel,
            end_channel,
            progress.clamp(0.0, 1.0),
        )) << shift
    };
    channel(0) | channel(8) | channel(16)
}

pub(super) const FONT_TINY: usize = 0;
pub(super) const FONT_BODY: usize = 1;
pub(super) const FONT_LABEL: usize = 2;
pub(super) const FONT_BOSS: usize = 3;
pub(super) const FONT_BIG: usize = 4;
pub(super) const FONT_GLYPH: usize = 5;

pub(super) const GLYPH_CLOSE: &str = "\u{E8BB}";
pub(super) const GLYPH_MUTE: &str = "\u{E74F}";
pub(super) const GLYPH_VOLUME: &str = "\u{E767}";
pub(super) const GLYPH_PARTY: &str = "\u{E716}";
pub(super) const GLYPH_PREVIOUS: &str = "\u{E76B}";
pub(super) const GLYPH_NEXT: &str = "\u{E76C}";
pub(super) const GLYPH_LOG: &str = "\u{E8FD}";
pub(super) const GLYPH_PIN: &str = "\u{E718}";
pub(super) const GLYPH_UNPIN: &str = "\u{E77A}";
pub(super) const GLYPH_SETTINGS: &str = "\u{E713}";
pub(super) const GLYPH_MINUS: &str = "\u{E738}";
pub(super) const GLYPH_PLUS: &str = "\u{E710}";
pub(super) const GLYPH_TABLE: &str = "\u{E80A}";
pub(super) const GLYPH_MUSIC_NOTE: &str = "\u{E8D6}";
pub(super) const GLYPH_MUSIC_SKIP: &str = "\u{E893}";
