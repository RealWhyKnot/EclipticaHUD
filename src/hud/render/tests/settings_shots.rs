use super::*;
use std::fmt::Write as _;

struct Node {
    role: &'static str,
    rect: (i32, i32, i32, i32),
    text: Option<(String, usize, u32)>,
    is_interactive: bool,
}

fn node(role: &'static str, rect: (i32, i32, i32, i32), is_interactive: bool) -> Node {
    Node {
        role,
        rect,
        text: None,
        is_interactive,
    }
}

fn texted(
    role: &'static str,
    rect: (i32, i32, i32, i32),
    text: (&str, usize, u32),
    is_interactive: bool,
) -> Node {
    Node {
        role,
        rect,
        text: Some((text.0.to_string(), text.1, text.2)),
        is_interactive,
    }
}

fn luminance(c: u32) -> f32 {
    let channel = |shift: u32| {
        let v = crate::num::to_f32((c >> shift) & 0xff) / 255.0;
        if v <= 0.039_28 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(0) + 0.7152 * channel(8) + 0.0722 * channel(16)
}

fn contrast(a: u32, b: u32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

const FONT_PX: [i32; 6] = [11, 13, 11, 16, 26, 10];

fn settings_nodes(f: &Frame) -> Vec<Node> {
    let usable = !f.flags.has(Flag::PromptOpen);
    let label = |y: i32, text: &str| {
        texted(
            "label",
            (M + 12, y, SCALE_DOWN_HIT.0 - M - 20, 24),
            (text, F_LABEL, DIM),
            false,
        )
    };
    let mut nodes = vec![node("surface", SETTINGS_CARD, false)];
    let (vx, vw) = SETTING_VALUE;
    for (name, value, down, up) in [
        (
            "SIZE",
            format!("{}%", crate::num::to_i32((f.scale * 100.0).round())),
            SCALE_DOWN_HIT,
            SCALE_UP_HIT,
        ),
        (
            "OPACITY",
            format!("{}%", f.alpha),
            ALPHA_DOWN_HIT,
            ALPHA_UP_HIT,
        ),
        (
            "STAT WINDOW",
            format!("{} s", f.window),
            WINDOW_DOWN_HIT,
            WINDOW_UP_HIT,
        ),
    ] {
        nodes.push(label(down.1, name));
        nodes.push(node("button", down, usable));
        nodes.push(texted(
            "text",
            (vx, down.1, vw, 24),
            (&value, F_BOSS, TEXT),
            false,
        ));
        nodes.push(node("button", up, usable));
    }
    for (name, rect, on) in [
        ("AGGRO SOUND", SOUND_HIT, f.flags.has(Flag::Sound)),
        ("BOSS MUSIC", MUSIC_HIT, f.flags.has(Flag::Music)),
        ("DISCORD STATUS", DISCORD_HIT, f.flags.has(Flag::Discord)),
        ("SHARE FIGHT DATA", USAGE_HIT, f.flags.has(Flag::Usage)),
        ("LEADERBOARD", BOARD_HIT, f.flags.has(Flag::Board)),
    ] {
        nodes.push(label(rect.1, name));
        let (word, ink) = if on { ("On", BG) } else { ("Off", TEXT) };
        nodes.push(texted("toggle", rect, (word, F_LABEL, ink), usable));
    }
    let y = MUSIC_VOLUME_HIT.1;
    nodes.push(label(y, "MUSIC VOLUME"));
    let (tx, tw) = MUSIC_TRACK;
    nodes.push(node("slider", (tx, y, tw, 24), usable));
    let (mx, mw) = MUSIC_VALUE;
    let value = format!("{}%", f.music_volume);
    nodes.push(texted(
        "text",
        (mx, y, mw, 24),
        (&value, F_BOSS, TEXT),
        false,
    ));
    nodes.push(label(BOARD_DELETE_HIT.1, "BOARD KILLS"));
    nodes.push(texted(
        "button",
        BOARD_DELETE_HIT,
        ("Delete", F_LABEL, DANGER),
        usable,
    ));
    nodes
}

fn dump(r: &Renderer, f: &Frame, source: &str) -> String {
    let (cx, cy, cw, ch) = SETTINGS_CARD;
    let at = |x: i32, y: i32| (r.px(x - cx), r.px(y - cy));
    let mut out = format!(
        "{{\"source\":\"{source}\",\"viewport\":{{\"width\":{},\"height\":{}}},\"nodes\":[",
        r.px(cw),
        r.px(ch)
    );
    for (i, n) in settings_nodes(f).iter().enumerate() {
        let (left, top) = at(n.rect.0, n.rect.1);
        let (width, height) = (r.px(n.rect.2), r.px(n.rect.3));
        if i > 0 {
            out.push(',');
        }
        let parent = if i == 0 {
            String::new()
        } else {
            ",\"parent\":\"0\"".to_string()
        };
        write!(
            out,
            "{{\"id\":\"{i}\"{parent},\"role\":\"{}\",\"rect\":{{\"x\":{left},\"y\":{top},\"width\":{width},\"height\":{height}}},\"isInteractive\":{}",
            n.role, n.is_interactive
        )
        .unwrap();
        if let Some((text, font, ink)) = &n.text {
            let (tw, th) = (text_w(r, *font, text), r.px(FONT_PX[*font]));
            let tx = match n.role {
                "label" => left,
                "text" if n.rect.0 == MUSIC_VALUE.0 => left + width - tw,
                _ => left + (width - tw) / 2,
            };
            let back = if n.role == "toggle" && *ink == BG {
                ACCENT
            } else {
                CARD_HI
            };
            write!(
                out,
                ",\"text\":\"{text}\",\"textRect\":{{\"x\":{tx},\"y\":{},\"width\":{tw},\"height\":{th}}},\"fontSize\":{th},\"contrast\":{:.2},\"isUppercase\":{}",
                top + (height - th) / 2,
                contrast(*ink, back),
                text.chars().any(char::is_alphabetic) && text.chars().all(|c| !c.is_lowercase()),
            )
            .unwrap();
            if n.role != "label" && n.role != "text" {
                out.push_str(",\"context\":\"");
                out.push_str(n.role);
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
    let dir = std::env::var("EHUD_SHOTS").map_or_else(
        |_| std::env::temp_dir().join("ehud-settings"),
        std::path::PathBuf::from,
    );
    std::fs::create_dir_all(&dir).unwrap();
    let gs = smoke_gs();
    let open = frame()
        .flags
        .with(Flag::SettingsOpen, true)
        .with(Flag::Music, true);
    let states = [
        (
            "idle",
            Frame {
                flags: open,
                ..frame()
            },
        ),
        (
            "dragging",
            Frame {
                flags: open,
                music_volume: 70,
                hover: Some(Hit::MusicVolume),
                pressed: Some(Hit::MusicVolume),
                ..frame()
            },
        ),
        (
            "failing",
            Frame {
                flags: open.with(Flag::MusicFailing, true),
                music_volume: 0,
                ..frame()
            },
        ),
        (
            "off",
            Frame {
                flags: open.with(Flag::Music, false),
                music_volume: 100,
                ..frame()
            },
        ),
    ];
    for (size, dpi) in [("default", 96), ("smallest", 48)] {
        for (state, f) in &states {
            let mut r = Renderer::new(dpi, LOGICAL_W, LOGICAL_H);
            r.draw_main(&gs, f);
            let (cx, cy, cw, ch) = SETTINGS_CARD;
            let (w, h) = (r.px(cw).cast_unsigned(), r.px(ch).cast_unsigned());
            let mut sheet = Sheet::new(w, h);
            sheet.put(&r, 0, 0, (cx, cy + BODY_DY, cw, ch));
            let name = format!("settings-{size}-{state}");
            std::fs::write(
                dir.join(format!("{name}.png")),
                png(sheet.w, sheet.h, &sheet.rgb),
            )
            .unwrap();
            std::fs::write(dir.join(format!("{name}.json")), dump(&r, f, &name)).unwrap();
        }
    }
}
