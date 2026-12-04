use crate::hud::timeline::Filter;

pub(crate) const LOGICAL_WIDTH: i32 = 360;
pub(crate) const LOGICAL_HEIGHT: i32 = 640;
pub(crate) const GRAPH_OFFSET_Y: i32 = 40;
pub(crate) const BODY_OFFSET_Y: i32 = 6;
pub(crate) const TAKEN_CARD_TOP: i32 = 286;
pub(crate) const TAKEN_CARD_HEIGHT: i32 = 270;
pub(crate) const MUSIC_STRIP_HEIGHT: i32 = 32;
pub(crate) const MUSIC_STRIP_GAP: i32 = 8;
pub(crate) const MUSIC_STRIP_EXTRA: i32 = MUSIC_STRIP_HEIGHT + MUSIC_STRIP_GAP;
pub(crate) const MUSIC_STRIP_TOP: i32 =
    TAKEN_CARD_TOP + GRAPH_OFFSET_Y + BODY_OFFSET_Y + TAKEN_CARD_HEIGHT + MUSIC_STRIP_GAP;
pub(crate) const GRAPH_BOUNDS: (i32, i32, i32, i32) = (26, 240, 308, 40);
pub(crate) const LOG_WIDTH: i32 = 420;
pub(crate) const TIP_INSET: i32 = 8;
pub(crate) const TIP_PADDING: i32 = 16;
pub(crate) const TIP_LINE_HEIGHT: i32 = 16;
pub(crate) const LOG_HEIGHT: i32 = 560;
pub(crate) const MARGIN: i32 = 14;
pub(crate) const CONTENT_WIDTH: i32 = LOGICAL_WIDTH - 2 * MARGIN;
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
pub(crate) const MUSIC_TRACK_BOUNDS: (i32, i32, i32, i32) = (
    MARGIN,
    MUSIC_STRIP_TOP,
    MUSIC_MUTE_HIT.0 - MARGIN,
    MUSIC_STRIP_HEIGHT,
);

pub(crate) const fn main_logical_height(is_music_on: bool) -> i32 {
    if is_music_on {
        LOGICAL_HEIGHT + MUSIC_STRIP_EXTRA
    } else {
        LOGICAL_HEIGHT
    }
}

pub(crate) const fn footer_top(is_music_on: bool) -> i32 {
    main_logical_height(is_music_on) - 32
}

pub(crate) const CLOSE_HIT: (i32, i32, i32, i32) = (324, 0, 36, 36);
pub(crate) const CLOSE_BUTTON: (i32, i32, i32, i32) = (328, 8, 24, 24);
pub(crate) const LOG_HIT: (i32, i32, i32, i32) = (292, 0, 32, 36);
pub(crate) const LOG_BUTTON: (i32, i32, i32, i32) = (296, 8, 24, 24);
pub(crate) const PIN_HIT: (i32, i32, i32, i32) = (260, 0, 32, 36);
pub(crate) const PIN_BUTTON: (i32, i32, i32, i32) = (264, 8, 24, 24);
pub(crate) const SETTINGS_HIT: (i32, i32, i32, i32) = (228, 0, 32, 36);
pub(crate) const SETTINGS_BUTTON: (i32, i32, i32, i32) = (232, 8, 24, 24);
pub(crate) const PARTY_HIT: (i32, i32, i32, i32) = (196, 0, 32, 36);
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
pub(crate) const VOLUME_TRACK: (i32, i32) = (194, 82);
pub(crate) const VOLUME_VALUE: (i32, i32) = (286, 48);
pub(crate) const DISCORD_HIT: (i32, i32, i32, i32) = (226, 404, 80, 24);
pub(crate) const USAGE_HIT: (i32, i32, i32, i32) = (226, 438, 80, 24);
pub(crate) const BOARD_HIT: (i32, i32, i32, i32) = (226, 472, 80, 24);
pub(crate) const BOARD_DELETE_HIT: (i32, i32, i32, i32) = (226, 506, 80, 24);
pub(crate) const SETTING_VALUE: (i32, i32) = (226, 80);
pub(crate) const UPDATE_HIT: (i32, i32) = (230, LOGICAL_HEIGHT - 32);
pub(crate) const PROMPT_AREA: (i32, i32) =
    (54 + BODY_OFFSET_Y, LOGICAL_HEIGHT - 88 - BODY_OFFSET_Y);
pub(crate) const PROMPT_TOP: i32 = 250;
pub(crate) const UPDATE_NOW_HIT: (i32, i32, i32, i32) = (50, PROMPT_TOP + 100, 168, 36);
pub(crate) const UPDATE_LATER_HIT: (i32, i32, i32, i32) = (222, PROMPT_TOP + 100, 88, 36);
pub(crate) const UPDATE_SKIP_HIT: (i32, i32, i32, i32) = (120, PROMPT_TOP + 142, 120, 20);
pub(crate) const ASK_TOP: i32 = 240;
pub(crate) const USAGE_YES_HIT: (i32, i32, i32, i32) = (50, ASK_TOP + 120, 168, 36);
pub(crate) const USAGE_NO_HIT: (i32, i32, i32, i32) = (222, ASK_TOP + 120, 88, 36);
pub(crate) const ASK_LINES: [&str; 3] = [
    "Help improve the HUD by sending boss",
    "and damage data from your log. Player",
    "names and IDs are taken out first.",
];
pub(crate) const DISCORD_DOT: (i32, i32, i32, i32) = (136, LOGICAL_HEIGHT - 30, 72, 24);
pub(crate) const MUTE_HIT: (i32, i32, i32, i32) = (306, 108, 28, 22);
pub(crate) const RUN_PREVIOUS_HIT: (i32, i32, i32, i32) = (14, 54, 26, 24);
pub(crate) const RUN_NEXT_HIT: (i32, i32, i32, i32) = (320, 54, 26, 24);
pub(crate) const FIGHT_PREVIOUS_HIT: (i32, i32, i32, i32) = (240, 86, 26, 20);
pub(crate) const FIGHT_NEXT_HIT: (i32, i32, i32, i32) = (308, 86, 26, 20);
pub(crate) const STAGES_BUTTON: (i32, i32, i32, i32) = (308, 191, 26, 18);
pub(crate) const SPLITS_CARD: (i32, i32, i32, i32) = (
    MARGIN,
    186,
    CONTENT_WIDTH,
    TAKEN_CARD_TOP + GRAPH_OFFSET_Y + TAKEN_CARD_HEIGHT - 186,
);
pub(crate) const SPLIT_ROWS: usize = 14;
pub(crate) const SPLIT_ROW_HEIGHT: i32 = 22;
pub(crate) const MIN_SCALE: f32 = 0.5;
pub(crate) const MAX_SCALE: f32 = 2.0;
pub(crate) const MIN_ALPHA: u8 = 30;
pub(crate) const MAX_ALPHA: u8 = 100;
pub(crate) const MIN_WINDOW: u64 = 3;
pub(crate) const MAX_WINDOW: u64 = 30;

pub(crate) const LOG_CLOSE_HIT: (i32, i32, i32, i32) = (380, 0, 40, 36);
pub(crate) const LOG_CLOSE_BUTTON: (i32, i32, i32, i32) = (388, 8, 24, 24);
pub(crate) const LOG_TABS: [(Filter, &str, i32, i32); 3] = [
    (Filter::All, "All", 214, 30),
    (Filter::Damage, "Damage", 248, 62),
    (Filter::Targets, "Targets", 314, 58),
];
pub(crate) const LOG_TAB_TOP: i32 = 8;
pub(crate) const LOG_TAB_HEIGHT: i32 = 24;
pub(crate) const LOG_BODY: (i32, i32, i32, i32) = (14, 44, LOG_WIDTH - 40, LOG_HEIGHT - 54);
pub(crate) const LOG_TRACK: (i32, i32, i32, i32) = (LOG_WIDTH - 20, 44, 6, LOG_HEIGHT - 54);

pub(crate) const LOG_TITLE: (i32, i32, i32, i32) = (14, LOG_TAB_TOP, 74, LOG_TAB_HEIGHT);
pub(crate) const LOG_COUNT: (i32, i32, i32, i32) = (88, LOG_TAB_TOP, 120, LOG_TAB_HEIGHT);

pub(crate) const PARTY_WIDTH: i32 = 360;
pub(crate) const PARTY_HEIGHT: i32 = 420;
pub(crate) const PARTY_CLOSE_HIT: (i32, i32, i32, i32) = (324, 0, 36, 36);
pub(crate) const PARTY_CLOSE_BUTTON: (i32, i32, i32, i32) = (328, 8, 24, 24);
pub(crate) const PARTY_TOGGLE: (i32, i32, i32, i32) = (264, 8, 56, 24);
pub(crate) const PARTY_CARD1: (i32, i32, i32, i32) = (MARGIN, 44, CONTENT_WIDTH, 72);
pub(crate) const PARTY_CARD2: (i32, i32, i32, i32) = (MARGIN, 124, CONTENT_WIDTH, 254);
pub(crate) const PARTY_ROW_TOP: i32 = 154;
pub(crate) const PARTY_ROW_HEIGHT: i32 = 22;
pub(crate) const PARTY_ROWS: usize = 10;
pub(crate) const PARTY_RANK: (i32, i32) = (26, 22);
pub(crate) const PARTY_NAME: (i32, i32) = (54, 108);
pub(crate) const PARTY_BAR: (i32, i32) = (168, 38);
pub(crate) const PARTY_DAMAGE: (i32, i32) = (212, 64);
pub(crate) const PARTY_TAKEN: (i32, i32) = (282, 52);
const PAGE_WIDTH: i32 = 72;
pub(crate) const PARTY_OLDER: (i32, i32, i32, i32) =
    ((PARTY_WIDTH - 52 - PAGE_WIDTH) / 2, 386, 26, 20);
pub(crate) const PARTY_PAGE: (i32, i32, i32, i32) =
    (PARTY_OLDER.0 + 26, PARTY_OLDER.1, PAGE_WIDTH, 20);
pub(crate) const PARTY_NEWER: (i32, i32, i32, i32) =
    (PARTY_OLDER.0 + 26 + PAGE_WIDTH, PARTY_OLDER.1, 26, 20);
pub(crate) const PARTY_MODE_HIT: (i32, i32, i32, i32) = (MARGIN, 386, 84, 20);
pub(crate) const PARTY_COPY_HIT: (i32, i32, i32, i32) = (292, 386, 54, 20);
pub(crate) const ATTACK_BAR: (i32, i32) = (194, 64);
pub(crate) const ATTACK_DAMAGE: (i32, i32) = (266, 68);
