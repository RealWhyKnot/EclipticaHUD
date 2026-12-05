use super::*;
use std::fmt::Write as _;

struct Node {
    role: &'static str,
    bounds: (i32, i32, i32, i32),
    text: Option<(String, usize, u32)>,
    is_interactive: bool,
}

fn node(role: &'static str, bounds: (i32, i32, i32, i32), is_interactive: bool) -> Node {
    Node {
        role,
        bounds,
        text: None,
        is_interactive,
    }
}

fn texted(
    role: &'static str,
    bounds: (i32, i32, i32, i32),
    text: (&str, usize, u32),
    is_interactive: bool,
) -> Node {
    Node {
        role,
        bounds,
        text: Some((text.0.to_string(), text.1, text.2)),
        is_interactive,
    }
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

fn approx_text_width(font: usize, text: &str) -> i32 {
    crate::numeric::to_i32(text.chars().count()) * FONT_PIXELS[font] * 6 / 10
}

fn settings_label(row_y: i32, text: &str) -> Node {
    texted(
        "label",
        (MARGIN + 12, row_y, SCALE_DOWN_HIT.0 - MARGIN - 20, 24),
        (text, FONT_LABEL, DIM),
        false,
    )
}

fn push_settings_extra_nodes(nodes: &mut Vec<Node>, frame: &Frame, is_usable: bool) {
    let (track_x, track_width) = VOLUME_TRACK;
    let (value_x, value_width) = VOLUME_VALUE;
    for (name, row_y, volume, is_parent_on) in [
        (
            "SOUND VOLUME",
            SOUND_VOLUME_HIT.1,
            frame.sound_volume,
            frame.flags.has(Flag::Sound),
        ),
        (
            "MUSIC VOLUME",
            MUSIC_VOLUME_HIT.1,
            frame.music_volume,
            frame.flags.has(Flag::Music),
        ),
    ] {
        nodes.push(settings_label(row_y, name));
        nodes.push(node("slider", (track_x, row_y, track_width, 24), is_usable));
        let value = format!("{}%", volume.min(100));
        let ink = if is_parent_on { TEXT } else { DIM };
        nodes.push(texted(
            "text",
            (value_x, row_y, value_width, 24),
            (&value, FONT_BOSS, ink),
            false,
        ));
    }
    nodes.push(settings_label(MUSIC_CACHE_CLEAR_HIT.1, "MUSIC CACHE"));
    let cache_text = super::super::format::format_cache_size(frame.music_cache_bytes);
    nodes.push(texted(
        "text",
        MUSIC_CACHE_SIZE,
        (
            &cache_text,
            FONT_BODY,
            if frame.music_cache_bytes > 0 {
                TEXT
            } else {
                DIM
            },
        ),
        false,
    ));
    nodes.push(texted(
        "button",
        MUSIC_CACHE_CLEAR_HIT,
        (
            "Clear",
            FONT_LABEL,
            if frame.music_cache_bytes > 0 {
                TEXT
            } else {
                INK_OFF
            },
        ),
        is_usable && frame.music_cache_bytes > 0,
    ));
    nodes.push(settings_label(VR_HAND_HIT.1, "VR OVERLAY"));
    let hand_text = match frame.vr_config.hand {
        crate::vr::Hand::Left => "Left",
        crate::vr::Hand::Right => "Right",
    };
    let place_text = match frame.vr_config.place {
        crate::vr::Place::Back => "Back",
        crate::vr::Place::Inside => "Inside",
        crate::vr::Place::Old => "Old",
    };
    nodes.push(texted(
        "button",
        VR_HAND_HIT,
        (hand_text, FONT_LABEL, TEXT),
        is_usable,
    ));
    nodes.push(texted(
        "button",
        VR_PLACE_HIT,
        (place_text, FONT_LABEL, TEXT),
        is_usable,
    ));
    nodes.push(settings_label(BOARD_DELETE_HIT.1, "BOARD KILLS"));
    nodes.push(texted(
        "button",
        BOARD_DELETE_HIT,
        ("Delete", FONT_LABEL, DANGER),
        is_usable,
    ));
}

fn settings_nodes(frame: &Frame) -> Vec<Node> {
    let is_usable = !frame.flags.has(Flag::PromptOpen);
    let mut nodes = vec![node("surface", SETTINGS_CARD, false)];
    let (value_x, value_width) = SETTING_VALUE;
    for (name, value, down, up) in [
        (
            "SIZE",
            format!("{}%", crate::numeric::to_i32((frame.scale * 100.0).round())),
            SCALE_DOWN_HIT,
            SCALE_UP_HIT,
        ),
        (
            "OPACITY",
            format!("{}%", frame.alpha),
            ALPHA_DOWN_HIT,
            ALPHA_UP_HIT,
        ),
        (
            "STAT WINDOW",
            format!("{} s", frame.window),
            WINDOW_DOWN_HIT,
            WINDOW_UP_HIT,
        ),
    ] {
        nodes.push(settings_label(down.1, name));
        nodes.push(node("button", down, is_usable));
        nodes.push(texted(
            "text",
            (value_x, down.1, value_width, 24),
            (&value, FONT_BOSS, TEXT),
            false,
        ));
        nodes.push(node("button", up, is_usable));
    }
    for (name, bounds, is_enabled) in [
        ("AGGRO SOUND", SOUND_HIT, frame.flags.has(Flag::Sound)),
        ("OLD MUSIC", MUSIC_HIT, frame.flags.has(Flag::Music)),
        (
            "DISCORD STATUS",
            DISCORD_HIT,
            frame.flags.has(Flag::Discord),
        ),
        ("SHARE FIGHT DATA", USAGE_HIT, frame.flags.has(Flag::Usage)),
        ("LEADERBOARD", BOARD_HIT, frame.flags.has(Flag::Board)),
    ] {
        nodes.push(settings_label(bounds.1, name));
        let (word, ink) = if is_enabled {
            ("On", BACKGROUND)
        } else {
            ("Off", TEXT)
        };
        nodes.push(texted("toggle", bounds, (word, FONT_LABEL, ink), is_usable));
    }
    push_settings_extra_nodes(&mut nodes, frame, is_usable);
    nodes
}

fn dump(renderer: &Renderer, frame: &Frame, source: &str) -> String {
    let (card_x, card_y, card_width, card_height) = SETTINGS_CARD;
    let at = |logical_x: i32, logical_y: i32| {
        (
            renderer.device_pixels(logical_x - card_x),
            renderer.device_pixels(logical_y - card_y),
        )
    };
    let mut out = format!(
        "{{\"source\":\"{source}\",\"viewport\":{{\"width\":{},\"height\":{}}},\"nodes\":[",
        renderer.device_pixels(card_width),
        renderer.device_pixels(card_height)
    );
    for (index, node_item) in settings_nodes(frame).iter().enumerate() {
        let (left, top) = at(node_item.bounds.0, node_item.bounds.1);
        let (width, height) = (
            renderer.device_pixels(node_item.bounds.2),
            renderer.device_pixels(node_item.bounds.3),
        );
        if index > 0 {
            out.push(',');
        }
        let parent = if index == 0 {
            String::new()
        } else {
            ",\"parent\":\"0\"".to_string()
        };
        write!(
            out,
            "{{\"id\":\"{index}\"{parent},\"role\":\"{}\",\"rect\":{{\"x\":{left},\"y\":{top},\"width\":{width},\"height\":{height}}},\"isInteractive\":{}",
            node_item.role, node_item.is_interactive
        )
        .unwrap();
        if let Some((text, font, ink)) = &node_item.text {
            let (text_width, text_height) = (
                renderer.device_pixels(approx_text_width(*font, text)),
                renderer.device_pixels(FONT_PIXELS[*font]),
            );
            let text_x = match node_item.role {
                "label" => left,
                "text" if node_item.bounds.0 == VOLUME_VALUE.0 => left + width - text_width,
                _ => left + (width - text_width) / 2,
            };
            let back = if node_item.role == "toggle" && *ink == BACKGROUND {
                ACCENT
            } else {
                CARD_HIGHLIGHT
            };
            write!(
                out,
                ",\"text\":\"{text}\",\"textRect\":{{\"x\":{text_x},\"y\":{},\"width\":{text_width},\"height\":{text_height}}},\"fontSize\":{text_height},\"contrast\":{:.2},\"isUppercase\":{}",
                top + (height - text_height) / 2,
                contrast(*ink, back),
                text.chars().any(char::is_alphabetic)
                    && text.chars().all(|character| !character.is_lowercase()),
            )
            .unwrap();
            if node_item.role != "label" && node_item.role != "text" {
                out.push_str(",\"context\":\"");
                out.push_str(node_item.role);
                out.push('"');
            }
        }
        out.push('}');
    }
    out.push_str("]}");
    out
}

#[test]
#[ignore = "writes settings images and layout dumps for review"]
fn write_settings_images() {
    let output_directory = std::env::var("EHUD_SHOTS").map_or_else(
        |_| std::env::temp_dir().join("ehud-settings"),
        std::path::PathBuf::from,
    );
    std::fs::create_dir_all(&output_directory).unwrap();
    let game_state = smoke_game_state();
    let open_flags = frame()
        .flags
        .with(Flag::SettingsOpen, true)
        .with(Flag::Music, true);
    let states = [
        (
            "idle",
            Frame {
                flags: open_flags,
                ..frame()
            },
        ),
        (
            "dragging",
            Frame {
                flags: open_flags,
                sound_volume: 65,
                music_volume: 70,
                hover: Some(Hit::MusicVolume),
                pressed: Some(Hit::MusicVolume),
                ..frame()
            },
        ),
        (
            "failing",
            Frame {
                flags: open_flags.with(Flag::MusicFailing, true),
                sound_volume: 0,
                music_volume: 0,
                ..frame()
            },
        ),
        (
            "off",
            Frame {
                flags: open_flags.with(Flag::Sound, false).with(Flag::Music, false),
                sound_volume: 100,
                music_volume: 100,
                ..frame()
            },
        ),
    ];
    for (size, dpi) in [("default", 96), ("smallest", 48)] {
        for (state, test_frame) in &states {
            let mut renderer = Renderer::new(dpi, LOGICAL_WIDTH, LOGICAL_HEIGHT);
            renderer.draw_main(&game_state, test_frame);
            let (card_x, card_y, card_width, card_height) = SETTINGS_CARD;
            let (sheet_width, sheet_height) = (
                renderer.device_pixels(card_width).cast_unsigned(),
                renderer.device_pixels(card_height).cast_unsigned(),
            );
            let mut sheet = Sheet::new(sheet_width, sheet_height);
            sheet.put(
                &renderer,
                0,
                0,
                (card_x, card_y + BODY_OFFSET_Y, card_width, card_height),
            );
            let name = format!("settings-{size}-{state}");
            std::fs::write(
                output_directory.join(format!("{name}.png")),
                png(sheet.width, sheet.height, &sheet.rgb),
            )
            .unwrap();
            std::fs::write(
                output_directory.join(format!("{name}.json")),
                dump(&renderer, test_frame, &name),
            )
            .unwrap();
        }
    }
}
