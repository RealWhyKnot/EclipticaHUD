use super::{Hand, Place};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct VrConfig {
    pub hand: Hand,
    pub place: Place,
}

impl Default for VrConfig {
    fn default() -> Self {
        VrConfig {
            hand: Hand::Left,
            place: Place::Back,
        }
    }
}

fn apply(config: &mut VrConfig, key: &str, value: &str) {
    let lowered = value.trim().to_ascii_lowercase();
    match key.trim().to_ascii_lowercase().as_str() {
        "hand" => match lowered.as_str() {
            "left" | "l" => config.hand = Hand::Left,
            "right" | "r" => config.hand = Hand::Right,
            _ => {}
        },
        "place" => match lowered.as_str() {
            "old" => config.place = Place::Old,
            "back" => config.place = Place::Back,
            "inside" => config.place = Place::Inside,
            _ => {}
        },
        _ => {}
    }
}

fn config_from(text: &str, environment: &dyn Fn(&str) -> Option<String>) -> VrConfig {
    let mut config = VrConfig::default();
    for line in text.lines() {
        if let Some((file_key, value)) = line.split_once('=') {
            apply(&mut config, file_key, value);
        }
    }
    for key in ["hand", "place"] {
        if let Some(value) = environment(&format!("EHUD_VR_{}", key.to_ascii_uppercase())) {
            apply(&mut config, key, &value);
        }
    }
    config
}

fn config_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|base| PathBuf::from(base).join("EclipticaHUD").join("vr.txt"))
}

fn format_config(config: VrConfig) -> String {
    let hand = match config.hand {
        Hand::Left => "left",
        Hand::Right => "right",
    };
    let place = match config.place {
        Place::Back => "back",
        Place::Inside => "inside",
        Place::Old => "old",
    };
    format!("hand={hand}\nplace={place}\n")
}

fn save_config_to(path: &Path, config: VrConfig) -> std::io::Result<()> {
    crate::relay::write_atomic(path, format_config(config).as_bytes())
}

pub(crate) fn save_config(config: VrConfig) -> std::io::Result<()> {
    let Some(path) = config_path() else {
        return Ok(());
    };
    save_config_to(&path, config)
}

pub(crate) fn load_config() -> VrConfig {
    let text = config_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    config_from(&text, &|name| std::env::var(name).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_environment(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn config_defaults_to_left_back() {
        let config = config_from("", &no_environment);
        assert_eq!(config, VrConfig::default());
        assert_eq!((config.hand, config.place), (Hand::Left, Place::Back));
    }

    #[test]
    fn config_reads_the_file_and_environment_wins() {
        let text = "hand = Right\nplace=inside\nlook=bar\nbuzz=off\njunk\n=\nhand=sideways\n";
        let config = config_from(text, &no_environment);
        assert_eq!((config.hand, config.place), (Hand::Right, Place::Inside));
        let environment = |key: &str| match key {
            "EHUD_VR_PLACE" => Some("old".to_string()),
            _ => None,
        };
        let config = config_from(text, &environment);
        assert_eq!((config.hand, config.place), (Hand::Right, Place::Old));
    }

    #[test]
    fn oversized_config_text_is_ignored_safely() {
        let long = format!("hand={}\nplace={}\n", "x".repeat(100_000), "é".repeat(5000));
        assert_eq!(config_from(&long, &no_environment), VrConfig::default());
    }

    #[test]
    fn save_config_round_trips_through_vr_txt() {
        let directory = std::env::temp_dir().join(format!("ehud_vr_cfg_{}", std::process::id()));
        let path = directory.join("vr.txt");
        for config in [
            VrConfig {
                hand: Hand::Left,
                place: Place::Back,
            },
            VrConfig {
                hand: Hand::Right,
                place: Place::Inside,
            },
            VrConfig {
                hand: Hand::Left,
                place: Place::Old,
            },
        ] {
            save_config_to(&path, config).expect("write vr.txt");
            let text = std::fs::read_to_string(&path).expect("read vr.txt");
            assert_eq!(config_from(&text, &no_environment), config);
        }
        let _ = std::fs::remove_dir_all(&directory);
    }
}
