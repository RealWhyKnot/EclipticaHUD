use super::{MAX_ALPHA, MAX_SCALE, MIN_ALPHA, MIN_SCALE, PathBuf, WINDOW_STEPS};

pub(super) fn data_file(name: &str) -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(base).join("EclipticaHUD").join(name))
}

pub(super) fn write_data(name: &str, text: &str) {
    if let Some(path) = data_file(name) {
        let _ = crate::relay::write_atomic(&path, text.as_bytes());
    }
}

pub(super) fn load_text(name: &str) -> Option<String> {
    data_file(name).and_then(|path| std::fs::read_to_string(path).ok())
}

pub(super) fn is_sound_on_in(text: &str) -> bool {
    text.trim() != "0"
}

fn save_flag(name: &str, is_on: bool) {
    write_data(name, if is_on { "1" } else { "0" });
}

pub(super) fn load_sound() -> bool {
    load_text("sound.txt").is_none_or(|text| is_sound_on_in(&text))
}

pub(super) fn save_sound(is_on: bool) {
    save_flag("sound.txt", is_on);
}

pub(super) fn load_topmost() -> bool {
    load_text("top.txt").is_none_or(|text| is_sound_on_in(&text))
}

pub(super) fn save_topmost(is_on: bool) {
    save_flag("top.txt", is_on);
}

pub(super) fn is_discord_on_in(text: &str) -> bool {
    text.trim() == "1"
}

pub(super) fn load_discord() -> bool {
    load_text("discord.txt").is_some_and(|text| is_discord_on_in(&text))
}

pub(super) fn save_discord(is_on: bool) {
    save_flag("discord.txt", is_on);
}

pub(super) fn load_usage() -> bool {
    load_text("usage.txt").is_some_and(|text| is_discord_on_in(&text))
}

pub(super) fn is_usage_answered() -> bool {
    load_text("usage.txt").is_some()
}

pub(super) fn save_usage(is_on: bool) {
    save_flag("usage.txt", is_on);
}

pub(super) fn load_board() -> String {
    load_text("board.txt")
        .unwrap_or_default()
        .trim()
        .to_string()
}

pub(super) fn board_from(text: &str) -> (bool, bool) {
    match text.trim() {
        "1" => (true, false),
        "2" => (false, true),
        "3" => (true, true),
        _ => (false, false),
    }
}

pub(super) fn save_board(is_on: bool) {
    let is_deleting = crate::board::IS_DELETING.load(std::sync::atomic::Ordering::Relaxed);
    let state = match (is_on, is_deleting) {
        (false, false) => "0",
        (true, false) => "1",
        (false, true) => "2",
        (true, true) => "3",
    };
    write_data("board.txt", state);
}

pub(super) fn board_forgotten() {
    save_board(crate::board::IS_ENABLED.load(std::sync::atomic::Ordering::Relaxed));
}

pub(super) fn board_key() -> String {
    let saved = load_text("board-key.txt").unwrap_or_default();
    if crate::board::is_valid_key(saved.trim()) {
        return saved.trim().to_ascii_lowercase();
    }
    let key = crate::board::new_key();
    write_data("board-key.txt", &key);
    key
}

pub(super) fn is_party_on_in(text: &str) -> bool {
    text.trim() == "1"
}

pub(super) fn load_party() -> bool {
    load_text("party.txt").is_some_and(|text| is_party_on_in(&text))
}

pub(super) fn save_party(is_on: bool) {
    save_flag("party.txt", is_on);
}

pub(super) fn scale_from(text: &str) -> f32 {
    text.trim().parse::<u32>().map_or(1.0, |percent| {
        (crate::numeric::to_f32(percent) / 100.0).clamp(MIN_SCALE, MAX_SCALE)
    })
}

pub(super) fn save_scale(scale: f32) {
    write_data(
        "scale.txt",
        &crate::numeric::to_i32((scale * 100.0).round()).to_string(),
    );
}

pub(super) fn alpha_from(text: &str) -> u8 {
    text.trim().parse::<u32>().map_or(MAX_ALPHA, |percent| {
        crate::numeric::to_u8(percent.clamp(u32::from(MIN_ALPHA), u32::from(MAX_ALPHA)))
    })
}

pub(super) fn save_alpha(alpha: u8) {
    write_data("alpha.txt", &alpha.to_string());
}

pub(super) fn window_from(text: &str) -> u64 {
    text.trim()
        .parse::<u64>()
        .map_or(crate::game::state::DEFAULT_WINDOW, |window| {
            window.clamp(WINDOW_STEPS[0], WINDOW_STEPS[WINDOW_STEPS.len() - 1])
        })
}

pub(super) fn save_window(window: u64) {
    write_data("window.txt", &window.to_string());
}

pub(super) fn is_music_on_in(text: &str) -> bool {
    text.trim() == "1"
}

pub(super) fn load_music() -> bool {
    load_text("music.txt").is_some_and(|text| is_music_on_in(&text))
}

pub(super) fn save_music(is_on: bool) {
    save_flag("music.txt", is_on);
}

pub(super) fn volume_from_with_default(text: &str, default: u8) -> u8 {
    text.trim()
        .parse::<u32>()
        .map_or(default, |volume| crate::numeric::to_u8(volume.min(100)))
}

pub(super) fn volume_from(text: &str) -> u8 {
    volume_from_with_default(text, crate::music::DEFAULT_VOLUME)
}

fn volume_text(volume: u8) -> String {
    volume.min(100).to_string()
}

pub(super) fn load_music_volume() -> u8 {
    load_text("music-volume.txt").map_or(crate::music::DEFAULT_VOLUME, |text| volume_from(&text))
}

pub(super) fn save_music_volume(volume: u8) {
    write_data("music-volume.txt", &volume_text(volume));
}

pub(super) fn load_sound_volume() -> u8 {
    load_text("sound-volume.txt").map_or(crate::hud::app::DEFAULT_SOUND_VOLUME, |text| {
        volume_from_with_default(&text, crate::hud::app::DEFAULT_SOUND_VOLUME)
    })
}

pub(super) fn save_sound_volume(volume: u8) {
    write_data("sound-volume.txt", &volume_text(volume));
}

pub(super) fn skipped_from(text: &str) -> Option<String> {
    Some(text.trim())
        .filter(|version| !version.is_empty())
        .map(str::to_string)
}

pub(super) fn load_skipped() -> Option<String> {
    load_text("skip_update.txt").and_then(|text| skipped_from(&text))
}

pub(super) fn save_skipped(tag: &str) {
    write_data("skip_update.txt", tag);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skipped_version_parse() {
        assert_eq!(
            skipped_from("v2026.10.29.0\r\n").as_deref(),
            Some("v2026.10.29.0")
        );
        assert_eq!(skipped_from("  \n"), None);
        assert_eq!(skipped_from(""), None);
    }

    #[test]
    fn sound_default_and_parse() {
        assert!(!is_sound_on_in("0"));
        assert!(!is_sound_on_in("0\n"));
        assert!(is_sound_on_in("1"));
        assert!(is_sound_on_in(""));
        assert!(is_sound_on_in("garbage"));
    }

    #[test]
    fn scale_and_alpha_parse() {
        assert_eq!(scale_from("150"), 1.5);
        assert_eq!(scale_from("garbage"), 1.0);
        assert_eq!(scale_from("10"), MIN_SCALE);
        assert_eq!(scale_from("900"), MAX_SCALE);
        assert_eq!(alpha_from("70\n"), 70);
        assert_eq!(alpha_from(""), MAX_ALPHA);
        assert_eq!(alpha_from("5"), MIN_ALPHA);
        assert_eq!(alpha_from("300"), MAX_ALPHA);
        assert_eq!(window_from("15"), 15);
        assert_eq!(window_from("x"), 10);
        assert_eq!(window_from("1"), 3);
        assert_eq!(window_from("99"), 30);
    }

    #[test]
    fn party_sharing_defaults_off() {
        assert!(data_file("party.txt").is_some_and(|path| path.ends_with("party.txt")));
        for (text, is_on) in [
            ("", false),
            ("0", false),
            ("0\n", false),
            ("on", false),
            ("true", false),
            ("11", false),
            ("1", true),
            ("1\r\n", true),
            (" 1 ", true),
        ] {
            assert_eq!(is_party_on_in(text), is_on, "{text:?}");
        }
    }

    #[test]
    fn board_state_reads_both_flags() {
        for (text, want) in [
            ("", (false, false)),
            ("0", (false, false)),
            ("1", (true, false)),
            ("1\r\n", (true, false)),
            ("2", (false, true)),
            ("3", (true, true)),
            (" 3 ", (true, true)),
            ("4", (false, false)),
            ("on", (false, false)),
        ] {
            assert_eq!(board_from(text), want, "{text:?}");
        }
    }

    #[test]
    fn music_defaults_off_at_a_low_volume_and_round_trips() {
        assert!(data_file("music.txt").is_some_and(|path| path.ends_with("music.txt")));
        for (text, is_on) in [
            ("", false),
            ("0", false),
            ("0\n", false),
            ("garbage", false),
            ("1", true),
            (" 1\r\n", true),
        ] {
            assert_eq!(is_music_on_in(text), is_on, "{text:?}");
        }
        assert_eq!(volume_from(""), 25);
        assert_eq!(volume_from("garbage"), 25);
        assert_eq!(volume_from("-3"), 25);
        assert_eq!(volume_from("250"), 100);
        assert_eq!(volume_from(" 40\r\n"), 40);
        for volume in [0, 1, 25, 99, 100] {
            assert_eq!(volume_from(&volume_text(volume)), volume);
        }
        assert_eq!(volume_text(200), "100");
        assert!(
            data_file("music-volume.txt").is_some_and(|path| path.ends_with("music-volume.txt"))
        );
    }

    #[test]
    fn sound_volume_defaults_full_and_round_trips() {
        let default = crate::hud::app::DEFAULT_SOUND_VOLUME;
        assert_eq!(default, 100);
        assert!(
            data_file("sound-volume.txt").is_some_and(|path| path.ends_with("sound-volume.txt"))
        );
        assert_eq!(volume_from_with_default("", default), 100);
        assert_eq!(volume_from_with_default("abc", default), 100);
        assert_eq!(volume_from_with_default("40", default), 40);
        assert_eq!(volume_from_with_default(" 40\r\n", default), 40);
        assert_eq!(volume_from_with_default("0", default), 0);
        assert_eq!(volume_from_with_default("250", default), 100);
    }

    #[test]
    fn discord_defaults_off() {
        assert!(!is_discord_on_in(""));
        assert!(!is_discord_on_in("0"));
        assert!(!is_discord_on_in("garbage"));
        assert!(is_discord_on_in(
            "1
"
        ));
    }

    #[test]
    fn atomic_write_creates_replaces_and_leaves_no_temp_files() {
        let dir =
            std::env::temp_dir().join(format!("ecliptica-hud-atomic-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let target = dir.join("flag.txt");
        crate::relay::write_atomic(&target, b"1").expect("initial atomic write");
        assert_eq!(std::fs::read_to_string(&target).expect("read initial"), "1");
        crate::relay::write_atomic(&target, b"0").expect("replace atomic write");
        assert_eq!(
            std::fs::read_to_string(&target).expect("read replaced"),
            "0"
        );
        let remaining: Vec<_> = std::fs::read_dir(&dir)
            .expect("list dir")
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(remaining.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
