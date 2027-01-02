use super::{MAX_ALPHA, MAX_SCALE, MIN_ALPHA, MIN_SCALE, PathBuf, WINDOW_STEPS};
use crate::hud::render::{LOG_SIZE_BOUNDS, PARTY_SIZE_BOUNDS, SizeBounds, main_size_bounds};

pub(crate) fn data_file(name: &str) -> Option<PathBuf> {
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

static BOARD_FILE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn save_board_locked() {
    let _guard = BOARD_FILE_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let is_on = crate::board::IS_ENABLED.load(std::sync::atomic::Ordering::SeqCst);
    let is_deleting = crate::board::IS_DELETING.load(std::sync::atomic::Ordering::SeqCst);
    let state = match (is_on, is_deleting) {
        (false, false) => "0",
        (true, false) => "1",
        (false, true) => "2",
        (true, true) => "3",
    };
    write_data("board.txt", state);
}

pub(super) fn save_board(is_on: bool) {
    crate::board::IS_ENABLED.store(is_on, std::sync::atomic::Ordering::SeqCst);
    save_board_locked();
}

pub(super) fn board_forgotten() {
    save_board_locked();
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

fn redone_stage_music_from(redone: Option<&str>, legacy: Option<&str>) -> bool {
    redone.or(legacy).is_none_or(is_sound_on_in)
}

pub(super) fn load_redone_stage_music() -> bool {
    let redone = load_text("redone-stage-music.txt");
    let legacy = load_text("more-stage-music.txt");
    redone_stage_music_from(redone.as_deref(), legacy.as_deref())
}

pub(super) fn save_redone_stage_music(is_on: bool) {
    save_flag("redone-stage-music.txt", is_on);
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

pub(super) fn parse_window_size(text: &str, bounds: SizeBounds) -> Option<(i32, i32)> {
    let mut parts = text.split_whitespace();
    let width = parts.next()?.parse::<i32>().ok()?;
    let height = parts.next()?.parse::<i32>().ok()?;
    if parts.next().is_some() || width <= 0 || height <= 0 {
        return None;
    }
    Some(bounds.clamp(width, height))
}

pub(super) fn format_window_size(width: i32, height: i32) -> String {
    format!("{width} {height}")
}

fn load_window_size(name: &str, bounds: SizeBounds) -> Option<(i32, i32)> {
    load_text(name).and_then(|text| parse_window_size(&text, bounds))
}

fn save_window_size(name: &str, width: i32, height: i32) {
    write_data(name, &format_window_size(width, height));
}

pub(super) fn load_main_size(is_music_on: bool) -> Option<(i32, i32)> {
    load_window_size("size.txt", main_size_bounds(is_music_on))
}

pub(super) fn save_main_size(width: i32, height: i32) {
    save_window_size("size.txt", width, height);
}

pub(super) fn load_party_size() -> Option<(i32, i32)> {
    load_window_size("partysize.txt", PARTY_SIZE_BOUNDS)
}

pub(super) fn save_party_size(width: i32, height: i32) {
    save_window_size("partysize.txt", width, height);
}

pub(super) fn load_log_size() -> Option<(i32, i32)> {
    load_window_size("logsize.txt", LOG_SIZE_BOUNDS)
}

pub(super) fn save_log_size(width: i32, height: i32) {
    save_window_size("logsize.txt", width, height);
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
    fn redone_stage_music_migrates_legacy_setting_and_defaults_on() {
        assert!(redone_stage_music_from(None, None));
        assert!(!redone_stage_music_from(None, Some("0")));
        assert!(redone_stage_music_from(None, Some("1")));
        assert!(redone_stage_music_from(Some("1"), Some("0")));
        assert!(!redone_stage_music_from(Some("0"), Some("1")));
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
        assert!(
            data_file("redone-stage-music.txt")
                .is_some_and(|path| path.ends_with("redone-stage-music.txt"))
        );
        assert!(
            data_file("more-stage-music.txt")
                .is_some_and(|path| path.ends_with("more-stage-music.txt"))
        );
        assert!(is_sound_on_in(""));
        assert!(is_sound_on_in("1"));
        assert!(!is_sound_on_in("0"));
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

    #[test]
    fn window_size_parse_clamps_and_rejects_invalid() {
        let main_bounds = main_size_bounds(false);
        assert_eq!(parse_window_size("420 700", main_bounds), Some((420, 700)));
        assert_eq!(
            parse_window_size(" 540   800\r\n", main_bounds),
            Some((540, 800))
        );
        assert_eq!(
            parse_window_size("100 200", main_bounds),
            Some((main_bounds.min_width, main_bounds.min_height))
        );
        assert_eq!(
            parse_window_size("2000 3000", main_bounds),
            Some((main_bounds.max_width, main_bounds.max_height))
        );
        assert_eq!(
            parse_window_size("300 480", main_size_bounds(true)),
            Some((
                main_size_bounds(true).min_width,
                main_size_bounds(true).min_height
            ))
        );
        assert_eq!(parse_window_size("", main_bounds), None);
        assert_eq!(parse_window_size("   \n", main_bounds), None);
        assert_eq!(parse_window_size("400", main_bounds), None);
        assert_eq!(parse_window_size("400 600 extra", main_bounds), None);
        assert_eq!(parse_window_size("abc 600", main_bounds), None);
        assert_eq!(parse_window_size("0 600", main_bounds), None);
        assert_eq!(parse_window_size("-10 600", main_bounds), None);
        assert_eq!(format_window_size(420, 700), "420 700");
        assert_eq!(
            parse_window_size(&format_window_size(400, 500), PARTY_SIZE_BOUNDS),
            Some((400, 500))
        );
        assert_eq!(
            parse_window_size(&format_window_size(500, 600), LOG_SIZE_BOUNDS),
            Some((500, 600))
        );
    }
}
