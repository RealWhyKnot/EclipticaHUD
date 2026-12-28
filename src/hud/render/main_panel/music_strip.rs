use std::borrow::Cow;
use std::fmt::Write as _;

use super::super::engine::escape_html;
use super::super::frame::Frame;
use super::super::hit::Hit;
use super::super::icons::{ICON_MUSIC_NOTE, ICON_MUSIC_SKIP, ICON_MUTE, ICON_VOLUME};
use crate::hud::flags::Flag;
use crate::music::TrackOrigin;

pub(super) fn write_music_strip_html(out: &mut String, frame: &Frame) {
    let is_device_failing = frame.flags.has(Flag::MusicDeviceFailing);
    let is_track_failing = frame.flags.has(Flag::MusicFailing);
    let is_muted = frame.flags.has(Flag::MusicMuted);
    let is_loading = frame.flags.has(Flag::MusicLoading);
    let track_info = frame
        .music_track
        .and_then(|id| crate::music::track_info(id.as_str()));
    let (note_class, label, label_class, shown_origin) = if is_device_failing {
        (
            "ink-danger",
            Cow::Borrowed("Audio device error"),
            "ink-danger",
            None,
        )
    } else if is_track_failing {
        (
            "ink-danger",
            Cow::Borrowed("Track unavailable"),
            "ink-danger",
            None,
        )
    } else if is_muted {
        ("ink-dim", Cow::Borrowed("Muted"), "ink-dim", None)
    } else if is_loading {
        match track_info.as_ref() {
            Some(info) => (
                "ink-accent",
                Cow::Owned(format!("{}\u{2026}", info.title)),
                "ink-dim",
                Some(info.origin),
            ),
            None => ("ink-dim", Cow::Borrowed("Loading\u{2026}"), "ink-dim", None),
        }
    } else if let Some(info) = track_info.as_ref() {
        (
            "ink-accent",
            Cow::Borrowed(info.title.as_ref()),
            "ink-text",
            Some(info.origin),
        )
    } else {
        ("ink-dim", Cow::Borrowed("Silent"), "ink-dim", None)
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
        "<div class=\"music-strip\"><div id=\"hit-info-music-track\" data-hit=\"info-music-track\" class=\"music-track-info\"><span class=\"{note_class}\" style=\"display:inline-flex;flex-shrink:0;\">{ICON_MUSIC_NOTE}</span><span class=\"music-track {label_class}\">"
    );
    escape_html(&label, out);
    out.push_str("</span>");
    if let Some(origin) = shown_origin {
        let (origin_class, origin_label) = match origin {
            TrackOrigin::Original => ("music-origin-ost", "OST"),
            TrackOrigin::Added => ("music-origin-added", "ADDED"),
        };
        let loading_suffix = if is_loading { " is-loading" } else { "" };
        let _ = write!(
            out,
            "<span class=\"music-origin {origin_class}{loading_suffix}\">{origin_label}</span>"
        );
    }
    let _ = write!(
        out,
        "</div><div id=\"hit-music-mute\" data-hit=\"music-mute\" class=\"btn btn-icon desktop-only {mute_class}\" aria-label=\"{mute_aria}\">{mute_icon}</div><div id=\"hit-music-skip\" data-hit=\"music-skip\" class=\"btn btn-icon desktop-only {skip_class}\" aria-label=\"Skip track\">{ICON_MUSIC_SKIP}</div></div>"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discord::Link;
    use crate::hud::flags::Flags;
    use crate::hud::render::{Environment, RunSync};
    use crate::update::Badge;
    use crate::vr::{VrConfig, VrStatus};

    fn test_frame(flags: Flags, track: Option<&'static str>) -> Frame {
        Frame {
            flags,
            now: 0,
            environment: Environment::InWorld,
            pages: 1,
            view_page: 0,
            scale: 1.0,
            scale_max: 2.0,
            alpha: 100,
            sound_volume: 100,
            music_volume: 50,
            window: 10,
            flash_progress: 0.0,
            taken_flash_progress: 0.0,
            warning_progress: 0.0,
            dead_pulse: 0.0,
            hover: None,
            pressed: None,
            tip: None,
            vr: VrStatus::Off,
            progress_shown: 0.0,
            dps_shown: 0.0,
            fight_dps_shown: 0.0,
            taken_shown: 0.0,
            taken_rate_shown: 0.0,
            update: Badge::None,
            discord: Link::Off,
            board_status: 0,
            board_name: None,
            board_delete: 0,
            view_run: None,
            view_group: None,
            group_pages: 0,
            split_top: 0,
            sync: RunSync::Idle,
            music_track: track.map(crate::music::VideoId::new),
            music_cache_bytes: 0,
            vr_config: VrConfig::default(),
            fight_strike: 0,
            fight_non_strike: 0,
        }
    }

    #[test]
    fn renders_ost_and_added_provenance_badges_only_when_track_shown() {
        let mut original = String::new();
        write_music_strip_html(
            &mut original,
            &test_frame(
                Flags::default().with(Flag::Music, true),
                Some("Okh-AFhiMaY"),
            ),
        );
        assert!(original.contains("class=\"music-origin music-origin-ost\">OST</span>"));

        let mut added_stage = String::new();
        write_music_strip_html(
            &mut added_stage,
            &test_frame(
                Flags::default().with(Flag::Music, true),
                Some("bwsRRx69mOE"),
            ),
        );
        assert!(added_stage.contains("class=\"music-origin music-origin-added\">ADDED</span>"));

        let mut added_boss = String::new();
        write_music_strip_html(
            &mut added_boss,
            &test_frame(
                Flags::default().with(Flag::Music, true),
                Some("aCu93MKq7ec"),
            ),
        );
        assert!(added_boss.contains("class=\"music-origin music-origin-added\">ADDED</span>"));

        let mut loading = String::new();
        write_music_strip_html(
            &mut loading,
            &test_frame(
                Flags::default()
                    .with(Flag::Music, true)
                    .with(Flag::MusicLoading, true),
                Some("bwsRRx69mOE"),
            ),
        );
        assert!(
            loading.contains("class=\"music-origin music-origin-added is-loading\">ADDED</span>")
        );

        let mut muted = String::new();
        write_music_strip_html(
            &mut muted,
            &test_frame(
                Flags::default()
                    .with(Flag::Music, true)
                    .with(Flag::MusicMuted, true),
                Some("bwsRRx69mOE"),
            ),
        );
        assert!(!muted.contains("music-origin"));

        let mut silent = String::new();
        write_music_strip_html(
            &mut silent,
            &test_frame(Flags::default().with(Flag::Music, true), None),
        );
        assert!(!silent.contains("music-origin"));
    }
}
