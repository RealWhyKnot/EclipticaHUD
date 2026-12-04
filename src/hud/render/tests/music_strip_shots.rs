use super::*;
use std::fmt::Write as _;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Interactive {
    No,
    Enabled,
    Disabled,
}

struct NodeText {
    text: String,
    font: usize,
    ink: u32,
    back: u32,
    is_data: bool,
    is_truncated: bool,
    has_full_text: bool,
}

struct Node {
    id: &'static str,
    parent: Option<&'static str>,
    role: &'static str,
    bounds: (i32, i32, i32, i32),
    text: Option<NodeText>,
    interactive: Interactive,
}

fn luminance(color: u32) -> f32 {
    let channel = |shift: u32| {
        let channel_value = crate::numeric::to_f32((color >> shift) & 0xff) / 255.0;
        if channel_value <= 0.039_28 {
            channel_value / 12.92
        } else {
            ((channel_value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(0) + 0.7152 * channel(8) + 0.0722 * channel(16)
}

fn contrast(foreground: u32, background: u32) -> f32 {
    let (foreground_luminance, background_luminance) =
        (luminance(foreground), luminance(background));
    (foreground_luminance.max(background_luminance) + 0.05)
        / (foreground_luminance.min(background_luminance) + 0.05)
}

const FONT_PIXELS: [i32; 6] = [11, 13, 11, 16, 26, 10];

fn plain_node(
    id: &'static str,
    parent: Option<&'static str>,
    role: &'static str,
    bounds: (i32, i32, i32, i32),
    interactive: Interactive,
) -> Node {
    Node {
        id,
        parent,
        role,
        bounds,
        text: None,
        interactive,
    }
}

fn text_node(
    id: &'static str,
    parent: Option<&'static str>,
    role: &'static str,
    bounds: (i32, i32, i32, i32),
    text: (&str, usize, u32, u32),
    is_data: bool,
) -> Node {
    Node {
        id,
        parent,
        role,
        bounds,
        text: Some(NodeText {
            text: text.0.to_string(),
            font: text.1,
            ink: text.2,
            back: text.3,
            is_data,
            is_truncated: false,
            has_full_text: false,
        }),
        interactive: Interactive::No,
    }
}

fn append_settings_nodes(nodes: &mut Vec<Node>) {
    let card = (
        SETTINGS_CARD.0,
        SETTINGS_CARD.1 + BODY_OFFSET_Y,
        SETTINGS_CARD.2,
        SETTINGS_CARD.3,
    );
    nodes.push(plain_node(
        "settings_card",
        None,
        "surface",
        card,
        Interactive::No,
    ));
    let (value_x, value_width) = SETTING_VALUE;
    for (index, (name, value, down, up)) in [
        ("SIZE", "100%", SCALE_DOWN_HIT, SCALE_UP_HIT),
        ("OPACITY", "100%", ALPHA_DOWN_HIT, ALPHA_UP_HIT),
        ("STAT WINDOW", "10 s", WINDOW_DOWN_HIT, WINDOW_UP_HIT),
    ]
    .into_iter()
    .enumerate()
    {
        let row_y = down.1 + BODY_OFFSET_Y;
        let (label_id, down_id, val_id, up_id) = match index {
            0 => ("s_lbl_0", "s_dn_0", "s_val_0", "s_up_0"),
            1 => ("s_lbl_1", "s_dn_1", "s_val_1", "s_up_1"),
            _ => ("s_lbl_2", "s_dn_2", "s_val_2", "s_up_2"),
        };
        nodes.push(text_node(
            label_id,
            Some("settings_card"),
            "label",
            (MARGIN + 12, row_y, SCALE_DOWN_HIT.0 - MARGIN - 20, 24),
            (name, FONT_LABEL, DIM, CARD_HIGHLIGHT),
            false,
        ));
        nodes.push(plain_node(
            down_id,
            Some("settings_card"),
            "button",
            (down.0, row_y, down.2, down.3),
            Interactive::Enabled,
        ));
        nodes.push(text_node(
            val_id,
            Some("settings_card"),
            "text",
            (value_x, row_y, value_width, 24),
            (value, FONT_BOSS, TEXT, CARD_HIGHLIGHT),
            true,
        ));
        nodes.push(plain_node(
            up_id,
            Some("settings_card"),
            "button",
            (up.0, row_y, up.2, up.3),
            Interactive::Enabled,
        ));
    }
}

fn append_live_card_nodes(nodes: &mut Vec<Node>) {
    nodes.push(plain_node(
        "boss_card",
        None,
        "surface",
        (MARGIN, 82 + BODY_OFFSET_Y, CONTENT_WIDTH, 96),
        Interactive::No,
    ));
    nodes.push(text_node(
        "boss_name",
        Some("boss_card"),
        "heading",
        (MARGIN + 12, 88 + BODY_OFFSET_Y, 210, 24),
        ("Kakarot", FONT_BOSS, TEXT, CARD),
        true,
    ));
    nodes.push(plain_node(
        "mute_btn",
        Some("boss_card"),
        "button",
        (
            MUTE_HIT.0,
            MUTE_HIT.1 + BODY_OFFSET_Y,
            MUTE_HIT.2,
            MUTE_HIT.3,
        ),
        Interactive::Enabled,
    ));
    nodes.push(plain_node(
        "dealt_card",
        None,
        "surface",
        (
            MARGIN,
            186 + BODY_OFFSET_Y,
            CONTENT_WIDTH,
            92 + GRAPH_OFFSET_Y,
        ),
        Interactive::No,
    ));
    nodes.push(text_node(
        "dealt_stat",
        Some("dealt_card"),
        "label",
        (MARGIN + 12, 192 + BODY_OFFSET_Y, 96, 16),
        ("DPS 10s", FONT_LABEL, DIM, CARD),
        false,
    ));
    nodes.push(text_node(
        "dealt_note",
        Some("dealt_card"),
        "text",
        (MARGIN + 12, 288 + BODY_OFFSET_Y, CONTENT_WIDTH - 24, 18),
        ("no kills yet", FONT_BODY, DIM, CARD),
        false,
    ));
    let taken_top = TAKEN_CARD_TOP + GRAPH_OFFSET_Y + BODY_OFFSET_Y;
    nodes.push(plain_node(
        "taken_card",
        None,
        "surface",
        (MARGIN, taken_top, CONTENT_WIDTH, TAKEN_CARD_HEIGHT),
        Interactive::No,
    ));
    nodes.push(text_node(
        "taken_stat",
        Some("taken_card"),
        "label",
        (MARGIN + 12, taken_top + 6, 96, 16),
        ("DTPS 10s", FONT_LABEL, DIM, CARD),
        false,
    ));
    nodes.push(text_node(
        "taken_list",
        Some("taken_card"),
        "label",
        (MARGIN + 12, taken_top + 170, CONTENT_WIDTH - 24, 18),
        ("TOP ATTACKS", FONT_LABEL, DIM, CARD),
        false,
    ));
}

fn append_music_strip_nodes(nodes: &mut Vec<Node>, renderer: &Renderer, frame: &Frame) {
    nodes.push(plain_node(
        "music_strip",
        None,
        "surface",
        MUSIC_STRIP_BOUNDS,
        Interactive::No,
    ));
    let (label, color) = if frame.flags.has(Flag::MusicDeviceFailing) {
        ("Audio device error", DANGER)
    } else if frame.flags.has(Flag::MusicFailing) {
        ("Track unavailable", DANGER)
    } else if frame.flags.has(Flag::MusicMuted) {
        ("Muted", DIM)
    } else if frame.flags.has(Flag::MusicLoading) {
        ("Loading\u{2026}", DIM)
    } else if let Some(info) = frame.music_track.and_then(crate::music::track_info) {
        (info.title, TEXT)
    } else {
        ("Silent", DIM)
    };
    let text_left = MUSIC_STRIP_BOUNDS.0 + 12 + 16 + 8;
    let text_width = MUSIC_MUTE_HIT.0 - 8 - text_left;
    let is_truncated =
        text_width_of(renderer, FONT_BODY, label) > renderer.device_pixels(text_width);
    let mut strip_text = text_node(
        "music_title",
        Some("music_strip"),
        "text",
        (text_left, MUSIC_STRIP_TOP, text_width, MUSIC_STRIP_HEIGHT),
        (label, FONT_BODY, color, CARD),
        true,
    );
    if let Some(node_text) = &mut strip_text.text {
        node_text.is_truncated = is_truncated;
        node_text.has_full_text = true;
    }
    nodes.push(strip_text);
    nodes.push(plain_node(
        "music_mute",
        Some("music_strip"),
        "button",
        MUSIC_MUTE_HIT,
        Interactive::Enabled,
    ));
    let skip_state = if frame.flags.has(Flag::MusicReroll) {
        Interactive::Enabled
    } else {
        Interactive::Disabled
    };
    nodes.push(plain_node(
        "music_skip",
        Some("music_strip"),
        "button",
        MUSIC_SKIP_HIT,
        skip_state,
    ));
}

fn build_nodes(renderer: &Renderer, frame: &Frame) -> Vec<Node> {
    let is_music_on = frame.flags.has(Flag::Music);
    let mut nodes = vec![
        text_node(
            "title",
            None,
            "label",
            (MARGIN, 8, 120, 24),
            ("ECLIPTICA HUD", FONT_LABEL, ACCENT, BACKGROUND),
            false,
        ),
        plain_node(
            "party_btn",
            None,
            "button",
            PARTY_BUTTON,
            Interactive::Enabled,
        ),
        plain_node(
            "settings_btn",
            None,
            "button",
            SETTINGS_BUTTON,
            Interactive::Enabled,
        ),
        plain_node("pin_btn", None, "button", PIN_BUTTON, Interactive::Enabled),
        plain_node("log_btn", None, "button", LOG_BUTTON, Interactive::Enabled),
        plain_node(
            "close_btn",
            None,
            "button",
            CLOSE_BUTTON,
            Interactive::Enabled,
        ),
        text_node(
            "status",
            None,
            "text",
            (MARGIN, 28 + BODY_OFFSET_Y, CONTENT_WIDTH, 18),
            ("Test   Antumbral   Blade", FONT_BODY, GOOD, BACKGROUND),
            true,
        ),
        text_node(
            "run_pager",
            None,
            "label",
            (44, 54 + BODY_OFFSET_Y, LOGICAL_WIDTH - 88, 24),
            ("RUN 1/1", FONT_LABEL, DIM, BACKGROUND),
            true,
        ),
    ];
    if frame.flags.has(Flag::SettingsOpen) {
        append_settings_nodes(&mut nodes);
    } else {
        append_live_card_nodes(&mut nodes);
    }
    if is_music_on {
        append_music_strip_nodes(&mut nodes, renderer, frame);
    }
    let footer = footer_top(is_music_on) + 6;
    for (id, left, width, label) in [
        ("footer_vr", MARGIN + 14, 56, "STEAMVR"),
        ("footer_log", MARGIN + 90, 36, "LOG"),
        ("footer_discord", DISCORD_DOT.0 + 18, 54, "DISCORD"),
        (
            "footer_version",
            UPDATE_HIT.0,
            LOGICAL_WIDTH - MARGIN - UPDATE_HIT.0,
            crate::update::VERSION,
        ),
    ] {
        nodes.push(text_node(
            id,
            None,
            "label",
            (left, footer, width, 14),
            (label, FONT_TINY, DIM, BACKGROUND),
            false,
        ));
    }
    nodes
}

fn dump_json(renderer: &Renderer, frame: &Frame, source: &str) -> String {
    let is_music_on = frame.flags.has(Flag::Music);
    let logical_height = main_logical_height(is_music_on);
    let mut out = format!(
        "{{\"source\":\"{source}\",\"viewport\":{{\"width\":{LOGICAL_WIDTH},\"height\":{logical_height}}},\"nodes\":[",
    );
    let nodes = build_nodes(renderer, frame);
    for (index, node_item) in nodes.iter().enumerate() {
        let (left, top, width, height) = node_item.bounds;
        if index > 0 {
            out.push(',');
        }
        let parent = node_item.parent.map_or_else(String::new, |parent_id| {
            format!(",\"parent\":\"{parent_id}\"")
        });
        let is_interactive = node_item.interactive != Interactive::No;
        let is_disabled = node_item.interactive == Interactive::Disabled;
        write!(
            out,
            "{{\"id\":\"{}\"{parent},\"role\":\"{}\",\"rect\":{{\"x\":{left},\"y\":{top},\"width\":{width},\"height\":{height}}},\"isInteractive\":{is_interactive},\"isDisabled\":{is_disabled}",
            node_item.id, node_item.role
        )
        .unwrap();
        if let Some(node_text) = &node_item.text {
            if node_text.is_data {
                out.push_str(",\"isData\":true");
            }
            if node_text.is_truncated {
                out.push_str(",\"isTruncated\":true");
            }
            if node_text.has_full_text {
                out.push_str(",\"hasFullText\":true");
            }
            let text_width = renderer
                .unscale(text_width_of(renderer, node_text.font, &node_text.text))
                .min(width);
            let text_height = FONT_PIXELS[node_text.font];
            write!(
                out,
                ",\"text\":\"{}\",\"textRect\":{{\"x\":{left},\"y\":{},\"width\":{text_width},\"height\":{text_height}}},\"fontSize\":{text_height},\"contrast\":{:.2},\"isUppercase\":{}",
                node_text.text,
                top + (height - text_height) / 2,
                contrast(node_text.ink, node_text.back),
                node_text.text.chars().any(char::is_alphabetic)
                    && node_text
                        .text
                        .chars()
                        .all(|character| !character.is_lowercase()),
            )
            .unwrap();
        }
        out.push('}');
    }
    out.push_str("]}");
    out
}

fn preview_states() -> Vec<(&'static str, Frame)> {
    let base_flags = frame().flags;
    vec![
        (
            "off",
            Frame {
                flags: base_flags.with(Flag::Music, false),
                ..frame()
            },
        ),
        (
            "stage-reroll",
            Frame {
                flags: base_flags
                    .with(Flag::Music, true)
                    .with(Flag::MusicReroll, true),
                music_track: Some("Okh-AFhiMaY"),
                ..frame()
            },
        ),
        (
            "long-title",
            Frame {
                flags: base_flags
                    .with(Flag::Music, true)
                    .with(Flag::MusicReroll, false),
                music_track: Some("VKfyq_hOL0c"),
                ..frame()
            },
        ),
        (
            "non-latin",
            Frame {
                flags: base_flags
                    .with(Flag::Music, true)
                    .with(Flag::MusicReroll, false),
                music_track: Some("MeZ6ECW4tWk"),
                ..frame()
            },
        ),
        (
            "silent",
            Frame {
                flags: base_flags
                    .with(Flag::Music, true)
                    .with(Flag::MusicReroll, false),
                music_track: None,
                ..frame()
            },
        ),
        (
            "failing",
            Frame {
                flags: base_flags
                    .with(Flag::Music, true)
                    .with(Flag::MusicFailing, true)
                    .with(Flag::MusicReroll, true),
                music_track: Some("Okh-AFhiMaY"),
                ..frame()
            },
        ),
        (
            "settings-open",
            Frame {
                flags: base_flags
                    .with(Flag::Music, true)
                    .with(Flag::MusicReroll, true)
                    .with(Flag::SettingsOpen, true),
                music_track: Some("Okh-AFhiMaY"),
                ..frame()
            },
        ),
    ]
}

#[test]
#[ignore = "writes music strip preview images and layout dumps for review"]
fn write_music_strip_preview() {
    let output_directory = std::env::var("EHUD_MUSIC_SHOTS").map_or_else(
        |_| std::env::temp_dir().join("ehud-music-strip"),
        std::path::PathBuf::from,
    );
    std::fs::create_dir_all(&output_directory).unwrap();
    let game_state = smoke_game_state();
    let states = preview_states();
    for (size, dpi) in [("default", 96), ("small", 48)] {
        for (state, test_frame) in &states {
            let is_music_on = test_frame.flags.has(Flag::Music);
            let mut renderer = Renderer::for_main(dpi, is_music_on);
            renderer.draw_main(&game_state, test_frame);
            let (width, height) = (
                renderer.width.cast_unsigned(),
                renderer.height.cast_unsigned(),
            );
            // SAFETY: `bits` points at the DIB section's width * height * 4 bytes, which live as long as the renderer.
            let pixels = unsafe {
                std::slice::from_raw_parts(
                    renderer.bits,
                    crate::numeric::to_usize(width * height * 4),
                )
            };
            let mut rgb = Vec::with_capacity(crate::numeric::to_usize(width * height * 3));
            for pixel in pixels.chunks(4) {
                rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
            }
            let name = format!("{state}-{size}");
            std::fs::write(
                output_directory.join(format!("{name}.png")),
                png(width, height, &rgb),
            )
            .unwrap();
            std::fs::write(
                output_directory.join(format!("{name}.json")),
                dump_json(&renderer, test_frame, &name),
            )
            .unwrap();
        }
    }
}
