use std::borrow::Cow;
use std::fmt::Write as _;

use super::super::engine::escape_html;
use super::super::frame::Frame;
use super::super::hit::Hit;
use super::super::icons::{ICON_MUSIC_NOTE, ICON_MUSIC_SKIP, ICON_MUTE, ICON_VOLUME};
use crate::hud::flags::Flag;

pub(super) fn write_music_strip_html(out: &mut String, frame: &Frame) {
    let is_device_failing = frame.flags.has(Flag::MusicDeviceFailing);
    let is_track_failing = frame.flags.has(Flag::MusicFailing);
    let is_muted = frame.flags.has(Flag::MusicMuted);
    let is_loading = frame.flags.has(Flag::MusicLoading);
    let track_info = frame.music_track.and_then(crate::music::track_info);
    let (note_class, label, label_class) = if is_device_failing {
        (
            "ink-danger",
            Cow::Borrowed("Audio device error"),
            "ink-danger",
        )
    } else if is_track_failing {
        (
            "ink-danger",
            Cow::Borrowed("Track unavailable"),
            "ink-danger",
        )
    } else if is_muted {
        ("ink-dim", Cow::Borrowed("Muted"), "ink-dim")
    } else if is_loading {
        match track_info {
            Some(info) => (
                "ink-accent",
                Cow::Owned(format!("{}\u{2026}", info.title)),
                "ink-dim",
            ),
            None => ("ink-dim", Cow::Borrowed("Loading\u{2026}"), "ink-dim"),
        }
    } else if let Some(info) = track_info {
        ("ink-accent", Cow::Borrowed(info.title), "ink-text")
    } else {
        ("ink-dim", Cow::Borrowed("Silent"), "ink-dim")
    };
    let is_free = !frame.flags.has(Flag::PromptOpen) && !frame.flags.has(Flag::UsageAsk);
    let mute_class = frame
        .control(Hit::MusicMute)
        .lit(is_muted)
        .usable(is_free)
        .class_name();
    let mute_icon = if is_muted { ICON_MUTE } else { ICON_VOLUME };
    let mute_aria = if is_muted {
        "Unmute old music"
    } else {
        "Mute old music"
    };
    let can_reroll = frame.flags.has(Flag::MusicReroll) && is_free;
    let skip_class = frame
        .control(Hit::MusicSkip)
        .usable(can_reroll)
        .class_name();
    let _ = write!(
        out,
        "<div class=\"music-strip\"><div id=\"hit-info-music-track\" data-hit=\"info-music-track\" style=\"display:flex;align-items:center;gap:8px;flex:1;min-width:0;height:100%;\"><span class=\"{note_class}\" style=\"display:inline-flex;flex-shrink:0;\">{ICON_MUSIC_NOTE}</span><span class=\"music-track {label_class}\">"
    );
    escape_html(&label, out);
    let _ = write!(
        out,
        "</span></div><div id=\"hit-music-mute\" data-hit=\"music-mute\" class=\"btn btn-icon desktop-only {mute_class}\" aria-label=\"{mute_aria}\">{mute_icon}</div><div id=\"hit-music-skip\" data-hit=\"music-skip\" class=\"btn btn-icon desktop-only {skip_class}\" aria-label=\"Skip track\">{ICON_MUSIC_SKIP}</div></div>"
    );
}
