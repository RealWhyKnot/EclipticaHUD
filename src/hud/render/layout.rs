pub(crate) const LOGICAL_WIDTH: i32 = 360;
pub(crate) const LOGICAL_HEIGHT: i32 = 640;
pub(crate) const MUSIC_STRIP_HEIGHT: i32 = 32;
pub(crate) const MUSIC_STRIP_GAP: i32 = 8;
pub(crate) const MUSIC_STRIP_EXTRA: i32 = MUSIC_STRIP_HEIGHT + MUSIC_STRIP_GAP;
pub(crate) const LOG_WIDTH: i32 = 420;
pub(crate) const LOG_HEIGHT: i32 = 560;

pub(crate) const fn main_logical_height(is_music_on: bool) -> i32 {
    if is_music_on {
        LOGICAL_HEIGHT + MUSIC_STRIP_EXTRA
    } else {
        LOGICAL_HEIGHT
    }
}

pub(crate) const VOLUME_TRACK: (i32, i32) = (194, 82);
pub(crate) const ASK_LINES: [&str; 3] = [
    "Help improve the HUD by sending boss",
    "and damage data from your log. Player",
    "names and IDs are taken out first.",
];
pub(crate) const MIN_SCALE: f32 = 0.5;
pub(crate) const MAX_SCALE: f32 = 2.0;
pub(crate) const MIN_ALPHA: u8 = 30;
pub(crate) const MAX_ALPHA: u8 = 100;
pub(crate) const MIN_WINDOW: u64 = 3;
pub(crate) const MAX_WINDOW: u64 = 30;

pub(crate) const LOG_BODY: (i32, i32, i32, i32) = (14, 44, LOG_WIDTH - 40, LOG_HEIGHT - 56);

pub(crate) const PARTY_WIDTH: i32 = 360;
pub(crate) const PARTY_HEIGHT: i32 = 420;
pub(crate) const PARTY_ROW_HEIGHT: i32 = 22;

pub(crate) const MAIN_MIN_WIDTH: i32 = 300;
pub(crate) const MAIN_MIN_HEIGHT: i32 = 480;
pub(crate) const MAIN_MAX_WIDTH: i32 = 760;
pub(crate) const MAIN_MAX_HEIGHT: i32 = 1080;
pub(crate) const PARTY_MIN_WIDTH: i32 = 280;
pub(crate) const PARTY_MIN_HEIGHT: i32 = 300;
pub(crate) const PARTY_MAX_WIDTH: i32 = 720;
pub(crate) const PARTY_MAX_HEIGHT: i32 = 960;
pub(crate) const LOG_MIN_WIDTH: i32 = 320;
pub(crate) const LOG_MIN_HEIGHT: i32 = 320;
pub(crate) const LOG_MAX_WIDTH: i32 = 960;
pub(crate) const LOG_MAX_HEIGHT: i32 = 1080;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SizeBounds {
    pub min_width: i32,
    pub min_height: i32,
    pub max_width: i32,
    pub max_height: i32,
}

const fn clamp_i32(value: i32, minimum: i32, maximum: i32) -> i32 {
    if value < minimum {
        minimum
    } else if value > maximum {
        maximum
    } else {
        value
    }
}

impl SizeBounds {
    pub(crate) const fn clamp(self, width: i32, height: i32) -> (i32, i32) {
        (
            clamp_i32(width, self.min_width, self.max_width),
            clamp_i32(height, self.min_height, self.max_height),
        )
    }
}

pub(crate) const fn main_size_bounds(is_music_on: bool) -> SizeBounds {
    SizeBounds {
        min_width: MAIN_MIN_WIDTH,
        min_height: if is_music_on {
            MAIN_MIN_HEIGHT + MUSIC_STRIP_EXTRA
        } else {
            MAIN_MIN_HEIGHT
        },
        max_width: MAIN_MAX_WIDTH,
        max_height: MAIN_MAX_HEIGHT,
    }
}

pub(crate) const PARTY_SIZE_BOUNDS: SizeBounds = SizeBounds {
    min_width: PARTY_MIN_WIDTH,
    min_height: PARTY_MIN_HEIGHT,
    max_width: PARTY_MAX_WIDTH,
    max_height: PARTY_MAX_HEIGHT,
};

pub(crate) const LOG_SIZE_BOUNDS: SizeBounds = SizeBounds {
    min_width: LOG_MIN_WIDTH,
    min_height: LOG_MIN_HEIGHT,
    max_width: LOG_MAX_WIDTH,
    max_height: LOG_MAX_HEIGHT,
};

pub(crate) const fn adjust_main_height_for_music(current_height: i32, is_music_on: bool) -> i32 {
    let bounds = main_size_bounds(is_music_on);
    let adjusted = if is_music_on {
        current_height.saturating_add(MUSIC_STRIP_EXTRA)
    } else {
        current_height.saturating_sub(MUSIC_STRIP_EXTRA)
    };
    clamp_i32(adjusted, bounds.min_height, bounds.max_height)
}

#[cfg(test)]
mod test_layout {
    use super::{
        LOGICAL_HEIGHT, LOGICAL_WIDTH, MUSIC_STRIP_GAP, MUSIC_STRIP_HEIGHT, main_logical_height,
    };

    pub(crate) const GRAPH_OFFSET_Y: i32 = 40;
    pub(crate) const BODY_OFFSET_Y: i32 = 6;
    pub(crate) const TAKEN_CARD_TOP: i32 = 286;
    pub(crate) const TAKEN_CARD_HEIGHT: i32 = 270;
    pub(crate) const MUSIC_STRIP_TOP: i32 =
        TAKEN_CARD_TOP + GRAPH_OFFSET_Y + BODY_OFFSET_Y + TAKEN_CARD_HEIGHT + MUSIC_STRIP_GAP;
    pub(crate) const MUSIC_STRIP_BOUNDS: (i32, i32, i32, i32) =
        (MARGIN, MUSIC_STRIP_TOP, CONTENT_WIDTH, MUSIC_STRIP_HEIGHT);
    pub(crate) const MUSIC_SKIP_HIT: (i32, i32, i32, i32) = (
        MARGIN + CONTENT_WIDTH - 12 - 28,
        MUSIC_STRIP_TOP + (MUSIC_STRIP_HEIGHT - 24) / 2,
        28,
        24,
    );
    pub(crate) const MUSIC_MUTE_HIT: (i32, i32, i32, i32) =
        (MUSIC_SKIP_HIT.0 - 4 - 28, MUSIC_SKIP_HIT.1, 28, 24);

    pub(crate) const MARGIN: i32 = 14;
    pub(crate) const CONTENT_WIDTH: i32 = LOGICAL_WIDTH - 2 * MARGIN;
    pub(crate) const SPLIT_ROWS: usize = 14;
    pub(crate) const PARTY_ROWS: usize = 10;

    pub(crate) const fn footer_top(is_music_on: bool) -> i32 {
        main_logical_height(is_music_on) - 32
    }

    pub(crate) const CLOSE_BUTTON: (i32, i32, i32, i32) = (328, 8, 24, 24);
    pub(crate) const LOG_BUTTON: (i32, i32, i32, i32) = (296, 8, 24, 24);
    pub(crate) const PIN_BUTTON: (i32, i32, i32, i32) = (264, 8, 24, 24);
    pub(crate) const SETTINGS_BUTTON: (i32, i32, i32, i32) = (232, 8, 24, 24);
    pub(crate) const PARTY_BUTTON: (i32, i32, i32, i32) = (200, 8, 24, 24);
    pub(crate) const SETTINGS_CARD: (i32, i32, i32, i32) = (MARGIN, 82, CONTENT_WIDTH, 464);
    pub(crate) const SCALE_DOWN_HIT: (i32, i32, i32, i32) = (194, 98, 28, 24);
    pub(crate) const SCALE_UP_HIT: (i32, i32, i32, i32) = (306, 98, 28, 24);
    pub(crate) const ALPHA_DOWN_HIT: (i32, i32, i32, i32) = (194, 132, 28, 24);
    pub(crate) const ALPHA_UP_HIT: (i32, i32, i32, i32) = (306, 132, 28, 24);
    pub(crate) const WINDOW_DOWN_HIT: (i32, i32, i32, i32) = (194, 166, 28, 24);
    pub(crate) const WINDOW_UP_HIT: (i32, i32, i32, i32) = (306, 166, 28, 24);
    pub(crate) const SOUND_HIT: (i32, i32, i32, i32) = (226, 200, 80, 24);
    pub(crate) const SOUND_VOLUME_HIT: (i32, i32, i32, i32) = (186, 234, 98, 24);
    pub(crate) const MUSIC_HIT: (i32, i32, i32, i32) = (226, 268, 80, 24);
    pub(crate) const MUSIC_VOLUME_HIT: (i32, i32, i32, i32) = (186, 302, 98, 24);
    pub(crate) const MUSIC_CACHE_SIZE: (i32, i32, i32, i32) = (194, 336, 76, 24);
    pub(crate) const MUSIC_CACHE_CLEAR_HIT: (i32, i32, i32, i32) = (278, 336, 56, 24);
    pub(crate) const VR_HAND_HIT: (i32, i32, i32, i32) = (194, 370, 67, 24);
    pub(crate) const VR_PLACE_HIT: (i32, i32, i32, i32) = (267, 370, 67, 24);
    pub(crate) const VOLUME_VALUE: (i32, i32) = (286, 48);
    pub(crate) const DISCORD_HIT: (i32, i32, i32, i32) = (226, 404, 80, 24);
    pub(crate) const USAGE_HIT: (i32, i32, i32, i32) = (226, 438, 80, 24);
    pub(crate) const BOARD_HIT: (i32, i32, i32, i32) = (226, 472, 80, 24);
    pub(crate) const BOARD_DELETE_HIT: (i32, i32, i32, i32) = (226, 506, 80, 24);
    pub(crate) const SETTING_VALUE: (i32, i32) = (226, 80);
    pub(crate) const UPDATE_HIT: (i32, i32) = (230, LOGICAL_HEIGHT - 32);
    pub(crate) const DISCORD_DOT: (i32, i32, i32, i32) = (136, LOGICAL_HEIGHT - 30, 72, 24);
    pub(crate) const MUTE_HIT: (i32, i32, i32, i32) = (306, 108, 28, 22);
}

#[cfg(test)]
pub(crate) use test_layout::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_bounds_clamp_within_limits() {
        let bounds = main_size_bounds(false);
        assert_eq!(bounds.clamp(360, 640), (360, 640));
        assert_eq!(bounds.clamp(100, 200), (MAIN_MIN_WIDTH, MAIN_MIN_HEIGHT));
        assert_eq!(bounds.clamp(1200, 2000), (MAIN_MAX_WIDTH, MAIN_MAX_HEIGHT));
        assert_eq!(
            PARTY_SIZE_BOUNDS.clamp(100, 1000),
            (PARTY_MIN_WIDTH, PARTY_MAX_HEIGHT)
        );
        assert_eq!(
            LOG_SIZE_BOUNDS.clamp(2000, 100),
            (LOG_MAX_WIDTH, LOG_MIN_HEIGHT)
        );
    }

    #[test]
    fn main_music_height_adjusts_and_clamps() {
        assert_eq!(
            main_size_bounds(true).min_height,
            MAIN_MIN_HEIGHT + MUSIC_STRIP_EXTRA
        );
        assert_eq!(
            adjust_main_height_for_music(LOGICAL_HEIGHT, true),
            LOGICAL_HEIGHT + MUSIC_STRIP_EXTRA
        );
        assert_eq!(
            adjust_main_height_for_music(LOGICAL_HEIGHT + MUSIC_STRIP_EXTRA, false),
            LOGICAL_HEIGHT
        );
        assert_eq!(
            adjust_main_height_for_music(MAIN_MAX_HEIGHT - 10, true),
            MAIN_MAX_HEIGHT
        );
        assert_eq!(
            adjust_main_height_for_music(MAIN_MIN_HEIGHT + 10, false),
            MAIN_MIN_HEIGHT
        );
    }
}
