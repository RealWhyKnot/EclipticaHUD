use std::fmt::Write as _;

use super::super::css_hex;
use super::super::format::format_cache_size;
use super::super::frame::Frame;
use super::super::hit::{DELETE_ARMED, DELETE_BUSY, Hit};
use super::super::icons::{ICON_MINUS, ICON_PLUS};
use super::super::layout::{MAX_ALPHA, MAX_WINDOW, MIN_ALPHA, MIN_SCALE, MIN_WINDOW};
use super::super::theme::{ACCENT, DIM, INK_OFF, TEXT, mix};
use crate::hud::flags::Flag;
use crate::vr::{Hand, Place};

struct StepperSpec {
    label: &'static str,
    value: String,
    down_hit: Hit,
    down_name: &'static str,
    can_down: bool,
    up_hit: Hit,
    up_name: &'static str,
    can_up: bool,
}

struct ToggleSpec {
    label: &'static str,
    hit: Hit,
    hit_name: &'static str,
    dot_class: Option<&'static str>,
    is_on: bool,
}

struct SliderSpec {
    label: &'static str,
    hit: Hit,
    hit_name: &'static str,
    track_id: &'static str,
    volume: u8,
    is_parent_on: bool,
}

pub(super) fn write_settings_html(out: &mut String, frame: &Frame) {
    out.push_str("<div class=\"settings-overlay desktop-only\"><div class=\"settings-card\">");
    write_steppers_html(out, frame);
    write_audio_settings_html(out, frame);
    write_music_cache_row(out, frame);
    write_vr_overlay_row(out, frame);
    write_sharing_settings_html(out, frame);
    write_delete_row(out, frame);
    out.push_str("</div></div>");
}

fn write_steppers_html(out: &mut String, frame: &Frame) {
    write_stepper_row(
        out,
        frame,
        &StepperSpec {
            label: "SIZE",
            value: format!("{}%", crate::numeric::to_i32((frame.scale * 100.0).round())),
            down_hit: Hit::ScaleDown,
            down_name: "scale-down",
            can_down: frame.scale > MIN_SCALE + 0.001,
            up_hit: Hit::ScaleUp,
            up_name: "scale-up",
            can_up: frame.scale < frame.scale_max - 0.001,
        },
    );
    write_stepper_row(
        out,
        frame,
        &StepperSpec {
            label: "OPACITY",
            value: format!("{}%", frame.alpha),
            down_hit: Hit::AlphaDown,
            down_name: "alpha-down",
            can_down: frame.alpha > MIN_ALPHA,
            up_hit: Hit::AlphaUp,
            up_name: "alpha-up",
            can_up: frame.alpha < MAX_ALPHA,
        },
    );
    write_stepper_row(
        out,
        frame,
        &StepperSpec {
            label: "STAT WINDOW",
            value: format!("{} s", frame.window),
            down_hit: Hit::WindowDown,
            down_name: "window-down",
            can_down: frame.window > MIN_WINDOW,
            up_hit: Hit::WindowUp,
            up_name: "window-up",
            can_up: frame.window < MAX_WINDOW,
        },
    );
}

fn write_audio_settings_html(out: &mut String, frame: &Frame) {
    write_toggle_row(
        out,
        frame,
        &ToggleSpec {
            label: "AGGRO SOUND",
            hit: Hit::Sound,
            hit_name: "sound",
            dot_class: None,
            is_on: frame.flags.has(Flag::Sound),
        },
    );
    write_volume_slider_row(
        out,
        frame,
        &SliderSpec {
            label: "SOUND VOLUME",
            hit: Hit::SoundVolume,
            hit_name: "sound-volume",
            track_id: "sound-slider-track",
            volume: frame.sound_volume,
            is_parent_on: frame.flags.has(Flag::Sound),
        },
    );
    let music_dot = if frame.flags.has(Flag::MusicDeviceFailing) {
        Some("dot-danger")
    } else if frame.flags.has(Flag::MusicFailing) {
        Some("dot-amber")
    } else {
        None
    };
    write_toggle_row(
        out,
        frame,
        &ToggleSpec {
            label: "OLD MUSIC",
            hit: Hit::Music,
            hit_name: "music",
            dot_class: music_dot,
            is_on: frame.flags.has(Flag::Music),
        },
    );
    write_volume_slider_row(
        out,
        frame,
        &SliderSpec {
            label: "MUSIC VOLUME",
            hit: Hit::MusicVolume,
            hit_name: "music-volume",
            track_id: "music-slider-track",
            volume: frame.music_volume,
            is_parent_on: frame.flags.has(Flag::Music),
        },
    );
}

fn write_sharing_settings_html(out: &mut String, frame: &Frame) {
    write_toggle_row(
        out,
        frame,
        &ToggleSpec {
            label: "DISCORD STATUS",
            hit: Hit::Discord,
            hit_name: "discord",
            dot_class: None,
            is_on: frame.flags.has(Flag::Discord),
        },
    );
    let usage_dot = frame.flags.has(Flag::UsageFailing).then_some("dot-amber");
    write_toggle_row(
        out,
        frame,
        &ToggleSpec {
            label: "SHARE FIGHT DATA",
            hit: Hit::Usage,
            hit_name: "usage",
            dot_class: usage_dot,
            is_on: frame.flags.has(Flag::Usage),
        },
    );
    let board_dot = (frame.flags.has(Flag::Board) && frame.board_status != crate::board::OK)
        .then_some(if frame.board_status == crate::board::TAKEN {
            "dot-danger"
        } else {
            "dot-amber"
        });
    write_toggle_row(
        out,
        frame,
        &ToggleSpec {
            label: "LEADERBOARD",
            hit: Hit::Board,
            hit_name: "board",
            dot_class: board_dot,
            is_on: frame.flags.has(Flag::Board),
        },
    );
}

fn write_stepper_row(out: &mut String, frame: &Frame, spec: &StepperSpec) {
    let is_usable = !frame.flags.has(Flag::PromptOpen);
    let down_class = frame
        .control(spec.down_hit)
        .usable(spec.can_down && is_usable)
        .class_name();
    let up_class = frame
        .control(spec.up_hit)
        .usable(spec.can_up && is_usable)
        .class_name();
    let label = spec.label;
    let value = &spec.value;
    let down_name = spec.down_name;
    let up_name = spec.up_name;
    let _ = write!(
        out,
        "<div class=\"setting-row\"><span class=\"setting-label\">{label}</span><div class=\"setting-controls\"><div id=\"hit-{down_name}\" data-hit=\"{down_name}\" class=\"btn btn-icon {down_class}\" aria-label=\"Decrease {label}\">{ICON_MINUS}</div><span class=\"setting-value\">{value}</span><div id=\"hit-{up_name}\" data-hit=\"{up_name}\" class=\"btn btn-icon {up_class}\" aria-label=\"Increase {label}\">{ICON_PLUS}</div></div></div>"
    );
}

fn write_toggle_row(out: &mut String, frame: &Frame, spec: &ToggleSpec) {
    let is_usable = !frame.flags.has(Flag::PromptOpen);
    let ctrl_class = frame
        .control(spec.hit)
        .lit(spec.is_on)
        .usable(is_usable)
        .class_name();
    let word = if spec.is_on { "On" } else { "Off" };
    let label = spec.label;
    let hit_name = spec.hit_name;
    let _ = write!(
        out,
        "<div class=\"setting-row\"><span class=\"setting-label\">{label}</span><div class=\"setting-controls\">"
    );
    if let Some(dot_class) = spec.dot_class {
        let _ = write!(out, "<span class=\"dot {dot_class}\"></span>");
    }
    let _ = write!(
        out,
        "<div id=\"hit-{hit_name}\" data-hit=\"{hit_name}\" class=\"btn btn-md {ctrl_class}\" style=\"min-width:80px;\">{word}</div></div></div>"
    );
}

fn write_volume_slider_row(out: &mut String, frame: &Frame, spec: &SliderSpec) {
    let is_usable = !frame.flags.has(Flag::PromptOpen);
    let is_active = is_usable && (frame.hover == Some(spec.hit) || frame.pressed == Some(spec.hit));
    let clamped = spec.volume.min(100);
    let pct = f32::from(clamped);
    let (fill, knob, ink) = match (is_usable, spec.is_parent_on, is_active) {
        (false, _, _) => (INK_OFF, INK_OFF, INK_OFF),
        (true, false, false) => (INK_OFF, DIM, DIM),
        (true, false, true) => (mix(INK_OFF, ACCENT, 0.35), mix(DIM, TEXT, 0.25), DIM),
        (true, true, false) => (ACCENT, TEXT, TEXT),
        (true, true, true) => (mix(ACCENT, TEXT, 0.2), TEXT, TEXT),
    };
    let fill_hex = css_hex(fill);
    let knob_hex = css_hex(knob);
    let ink_hex = css_hex(ink);
    let knob_class = if is_active {
        "slider-knob active"
    } else {
        "slider-knob"
    };
    let label = spec.label;
    let hit_name = spec.hit_name;
    let track_id = spec.track_id;
    let _ = write!(
        out,
        "<div class=\"setting-row\"><span class=\"setting-label\">{label}</span><div class=\"setting-controls\"><div id=\"hit-{hit_name}\" data-hit=\"{hit_name}\" class=\"slider-wrap\" style=\"height:24px;padding:0 6px;\"><div id=\"{track_id}\" class=\"slider-track\"><div class=\"slider-fill\" style=\"width:{pct:.0}%;background:{fill_hex};\"></div><div class=\"{knob_class}\" style=\"left:{pct:.0}%;background:{knob_hex};\"></div></div></div><span class=\"t-boss num\" style=\"min-width:44px;text-align:right;color:{ink_hex};\">{clamped}%</span></div></div>"
    );
}

fn write_music_cache_row(out: &mut String, frame: &Frame) {
    let size = format_cache_size(frame.music_cache_bytes);
    let ink_class = if frame.music_cache_bytes > 0 {
        "ink-text"
    } else {
        "ink-dim"
    };
    let is_usable = !frame.flags.has(Flag::PromptOpen) && frame.music_cache_bytes > 0;
    let clear_class = frame
        .control(Hit::MusicCacheClear)
        .usable(is_usable)
        .class_name();
    let _ = write!(
        out,
        "<div class=\"setting-row\"><span class=\"setting-label\">MUSIC CACHE</span><div class=\"setting-controls\"><span class=\"t-body num {ink_class}\">{size}</span><div id=\"hit-music-cache-clear\" data-hit=\"music-cache-clear\" class=\"btn btn-md {clear_class}\" style=\"min-width:56px;\">Clear</div></div></div>"
    );
}

fn write_vr_overlay_row(out: &mut String, frame: &Frame) {
    let is_usable = !frame.flags.has(Flag::PromptOpen);
    let hand_label = match frame.vr_config.hand {
        Hand::Left => "Left",
        Hand::Right => "Right",
    };
    let place_label = match frame.vr_config.place {
        Place::Back => "Back",
        Place::Inside => "Inside",
        Place::Old => "Old",
    };
    let hand_class = frame.control(Hit::VrHand).usable(is_usable).class_name();
    let place_class = frame.control(Hit::VrPlace).usable(is_usable).class_name();
    let _ = write!(
        out,
        "<div class=\"setting-row\"><span class=\"setting-label\">VR OVERLAY</span><div class=\"setting-controls\"><div id=\"hit-vr-hand\" data-hit=\"vr-hand\" class=\"btn btn-md {hand_class}\" style=\"min-width:64px;\">{hand_label}</div><div id=\"hit-vr-place\" data-hit=\"vr-place\" class=\"btn btn-md {place_class}\" style=\"min-width:64px;\">{place_label}</div></div></div>"
    );
}

fn write_delete_row(out: &mut String, frame: &Frame) {
    let is_hovered = frame.hover == Some(Hit::BoardDelete) && !frame.flags.has(Flag::PromptOpen);
    let (word, del_class) = match frame.board_delete {
        DELETE_BUSY => ("Deleting", "ctrl-off"),
        DELETE_ARMED => (
            "Sure?",
            if is_hovered {
                "ctrl-danger-armed ctrl-hover"
            } else {
                "ctrl-danger-armed"
            },
        ),
        _ if frame.flags.has(Flag::PromptOpen) => ("Delete", "ctrl-off"),
        _ => (
            "Delete",
            if is_hovered {
                "ctrl-danger ctrl-hover"
            } else {
                "ctrl-danger"
            },
        ),
    };
    let _ = write!(
        out,
        "<div class=\"setting-row\"><span class=\"setting-label\">BOARD KILLS</span><div class=\"setting-controls\"><div id=\"hit-board-delete\" data-hit=\"board-delete\" class=\"btn btn-md {del_class}\" style=\"min-width:80px;\">{word}</div></div></div>"
    );
}
