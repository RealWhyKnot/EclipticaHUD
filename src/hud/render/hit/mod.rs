mod panels;
mod tips;

pub(crate) use panels::{LogHit, PartyHit, PartyHitOptions, Pointer};
pub(crate) use tips::TooltipContext;

use super::Renderer;
use super::layout::{
    ALPHA_DOWN_HIT, ALPHA_UP_HIT, BOARD_DELETE_HIT, BOARD_HIT, BODY_OFFSET_Y, CLOSE_BUTTON,
    CLOSE_HIT, DISCORD_DOT, DISCORD_HIT, FIGHT_NEXT_HIT, FIGHT_PREVIOUS_HIT, GRAPH_OFFSET_Y,
    LOG_BUTTON, LOG_HIT, LOGICAL_WIDTH, MUSIC_CACHE_CLEAR_HIT, MUSIC_HIT, MUSIC_MUTE_HIT,
    MUSIC_SKIP_HIT, MUSIC_TRACK_BOUNDS, MUSIC_VOLUME_HIT, MUTE_HIT, PARTY_BUTTON, PARTY_HIT,
    PIN_BUTTON, PIN_HIT, RUN_NEXT_HIT, RUN_PREVIOUS_HIT, SCALE_DOWN_HIT, SCALE_UP_HIT,
    SETTINGS_BUTTON, SETTINGS_CARD, SETTINGS_HIT, SOUND_HIT, SOUND_VOLUME_HIT, SPLITS_CARD,
    STAGES_BUTTON, TAKEN_CARD_TOP, UPDATE_HIT, UPDATE_LATER_HIT, UPDATE_NOW_HIT, UPDATE_SKIP_HIT,
    USAGE_HIT, USAGE_NO_HIT, USAGE_YES_HIT, VOLUME_TRACK, VR_HAND_HIT, VR_PLACE_HIT,
    WINDOW_DOWN_HIT, WINDOW_UP_HIT, footer_top,
};

const TIP_DELAY_MS: u128 = 450;

pub(crate) const DELETE_ARMED: u8 = 1;
pub(crate) const DELETE_BUSY: u8 = 2;

const fn update_bounds(is_music_on: bool) -> (i32, i32, i32, i32) {
    (
        UPDATE_HIT.0,
        footer_top(is_music_on),
        LOGICAL_WIDTH - UPDATE_HIT.0,
        32,
    )
}

const fn version_bounds(is_music_on: bool) -> (i32, i32, i32, i32) {
    let bounds = update_bounds(is_music_on);
    (bounds.0, bounds.1, bounds.2 - 14, bounds.3)
}

const fn discord_dot_bounds(is_music_on: bool) -> (i32, i32, i32, i32) {
    (
        DISCORD_DOT.0,
        footer_top(is_music_on) + 2,
        DISCORD_DOT.2,
        DISCORD_DOT.3,
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hit {
    Pin,
    Settings,
    ScaleDown,
    ScaleUp,
    AlphaDown,
    AlphaUp,
    WindowDown,
    WindowUp,
    Party,
    Discord,
    Music,
    MusicVolume,
    MusicCacheClear,
    MusicMute,
    MusicSkip,
    VrHand,
    VrPlace,
    Usage,
    Board,
    BoardDelete,
    Log,
    Close,
    Update,
    UpdateNow,
    UpdateLater,
    UpdateSkip,
    UsageYes,
    UsageNo,
    Mute,
    Sound,
    SoundVolume,
    RunPrevious,
    RunNext,
    FightPrevious,
    FightNext,
    Stages,
    Splits,
    Info(Info),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Info {
    Status,
    Progress,
    RunRow,
    Boss,
    Result,
    Pages,
    Dealt(u8),
    DealtGraph,
    LastKill,
    Taken(u8),
    TakenGraph,
    LastHit,
    Deaths,
    TakenMore(u8),
    TopAttacks,
    Target,
    MusicTrack,
    Vr,
    LogDot,
    Discord,
    Version,
}

const BODY_OFFSET: i32 = BODY_OFFSET_Y;
const TAKEN_OFFSET: i32 = TAKEN_CARD_TOP + GRAPH_OFFSET_Y + BODY_OFFSET_Y;

macro_rules! with_base_info_regions {
    ($($extra:expr),* $(,)?) => {
        [
            (Info::Status, (14, 26 + BODY_OFFSET, 332, 20)),
            (Info::Progress, (14, 46 + BODY_OFFSET, 332, 8)),
            (Info::RunRow, (44, 54 + BODY_OFFSET, 272, 24)),
            (Info::Boss, (24, 84 + BODY_OFFSET, 210, 26)),
            (Info::Result, (26, 126 + BODY_OFFSET, 308, 28)),
            (Info::Pages, (26, 154 + BODY_OFFSET, 308, 20)),
            (Info::Target, (26, 126 + BODY_OFFSET, 308, 40)),
            (Info::Dealt(0), (26, 190 + BODY_OFFSET, 102, 40)),
            (Info::Dealt(1), (128, 190 + BODY_OFFSET, 102, 40)),
            (Info::Dealt(2), (230, 190 + BODY_OFFSET, 102, 40)),
            (Info::DealtGraph, (14, 232 + BODY_OFFSET, 332, 52)),
            (Info::LastKill, (14, 284 + BODY_OFFSET, 332, 30)),
            (Info::Taken(0), (26, TAKEN_OFFSET + 4, 102, 40)),
            (Info::Taken(1), (128, TAKEN_OFFSET + 4, 102, 40)),
            (Info::Taken(2), (230, TAKEN_OFFSET + 4, 102, 40)),
            (Info::TakenGraph, (14, TAKEN_OFFSET + 46, 332, 52)),
            (Info::LastHit, (14, TAKEN_OFFSET + 98, 332, 24)),
            (Info::Deaths, (14, TAKEN_OFFSET + 98, 332, 24)),
            (Info::TakenMore(0), (26, TAKEN_OFFSET + 124, 102, 38)),
            (Info::TakenMore(1), (128, TAKEN_OFFSET + 124, 102, 38)),
            (Info::TakenMore(2), (230, TAKEN_OFFSET + 124, 102, 38)),
            (Info::TopAttacks, (14, TAKEN_OFFSET + 166, 332, 92)),
            $($extra),*
        ]
    };
}

pub(in super::super) type InfoRegion = (Info, (i32, i32, i32, i32));

const INFO_REGIONS_OFF: [InfoRegion; 26] = with_base_info_regions!(
    (Info::Vr, (14, footer_top(false) + 2, 72, 24)),
    (Info::LogDot, (86, footer_top(false) + 2, 50, 24)),
    (Info::Discord, discord_dot_bounds(false)),
    (Info::Version, version_bounds(false)),
);

const INFO_REGIONS_ON: [InfoRegion; 27] = with_base_info_regions!(
    (Info::MusicTrack, MUSIC_TRACK_BOUNDS),
    (Info::Vr, (14, footer_top(true) + 2, 72, 24)),
    (Info::LogDot, (86, footer_top(true) + 2, 50, 24)),
    (Info::Discord, discord_dot_bounds(true)),
    (Info::Version, version_bounds(true)),
);

pub(in super::super) fn info_regions(is_music_on: bool) -> &'static [InfoRegion] {
    if is_music_on {
        &INFO_REGIONS_ON
    } else {
        &INFO_REGIONS_OFF
    }
}

impl Info {
    pub(crate) fn is_under_settings(self) -> bool {
        let (_, region_y, _, region_height) = self.bounds(false);
        let (_, card_y, _, card_height) = SETTINGS_CARD;
        region_y + region_height > card_y + BODY_OFFSET_Y
            && region_y < card_y + card_height + BODY_OFFSET_Y
    }

    pub(crate) fn is_live_only(self) -> bool {
        matches!(self, Info::LastHit | Info::Target | Info::TakenMore(2))
    }

    pub(crate) fn is_history_only(self) -> bool {
        matches!(self, Info::Result | Info::Pages | Info::Deaths)
    }

    pub(in super::super) fn bounds(self, is_music_on: bool) -> (i32, i32, i32, i32) {
        info_regions(is_music_on)
            .iter()
            .find(|(info, _)| *info == self)
            .map_or((0, 0, 0, 0), |(_, bounds)| *bounds)
    }
}

impl Hit {
    pub(crate) fn is_clickable(self) -> bool {
        !matches!(self, Hit::Info(_) | Hit::Splits)
    }

    #[cfg(test)]
    pub(in super::super) fn bounds(self) -> (i32, i32, i32, i32) {
        self.bounds_for(matches!(self, Hit::MusicSkip | Hit::MusicMute))
    }

    pub(in super::super) fn bounds_for(self, is_music_on: bool) -> (i32, i32, i32, i32) {
        if let Hit::Info(info) = self {
            return info.bounds(is_music_on);
        }
        if self == Hit::Update {
            return update_bounds(is_music_on);
        }
        if self == Hit::MusicMute {
            return MUSIC_MUTE_HIT;
        }
        if self == Hit::MusicSkip {
            return MUSIC_SKIP_HIT;
        }
        CONTROL_BOUNDS
            .iter()
            .chain(OVERLAY_BOUNDS.iter())
            .chain(CHROME_BOUNDS.iter())
            .find(|(hit, _)| *hit == self)
            .map_or((0, 0, 0, 0), |(_, bounds)| *bounds)
    }
}

const CONTROL_BOUNDS: [(Hit, (i32, i32, i32, i32)); 23] = [
    (Hit::ScaleDown, body(SCALE_DOWN_HIT)),
    (Hit::ScaleUp, body(SCALE_UP_HIT)),
    (Hit::AlphaDown, body(ALPHA_DOWN_HIT)),
    (Hit::AlphaUp, body(ALPHA_UP_HIT)),
    (Hit::WindowDown, body(WINDOW_DOWN_HIT)),
    (Hit::WindowUp, body(WINDOW_UP_HIT)),
    (Hit::Sound, body(SOUND_HIT)),
    (Hit::SoundVolume, body(SOUND_VOLUME_HIT)),
    (Hit::Music, body(MUSIC_HIT)),
    (Hit::MusicVolume, body(MUSIC_VOLUME_HIT)),
    (Hit::MusicCacheClear, body(MUSIC_CACHE_CLEAR_HIT)),
    (Hit::VrHand, body(VR_HAND_HIT)),
    (Hit::VrPlace, body(VR_PLACE_HIT)),
    (Hit::Discord, body(DISCORD_HIT)),
    (Hit::Usage, body(USAGE_HIT)),
    (Hit::Board, body(BOARD_HIT)),
    (Hit::BoardDelete, body(BOARD_DELETE_HIT)),
    (Hit::Mute, body(MUTE_HIT)),
    (Hit::RunPrevious, body(RUN_PREVIOUS_HIT)),
    (Hit::RunNext, body(RUN_NEXT_HIT)),
    (Hit::FightPrevious, body(FIGHT_PREVIOUS_HIT)),
    (Hit::FightNext, body(FIGHT_NEXT_HIT)),
    (Hit::Stages, body(STAGES_BUTTON)),
];

const OVERLAY_BOUNDS: [(Hit, (i32, i32, i32, i32)); 6] = [
    (Hit::Splits, body(SPLITS_CARD)),
    (Hit::UpdateNow, UPDATE_NOW_HIT),
    (Hit::UpdateLater, UPDATE_LATER_HIT),
    (Hit::UpdateSkip, UPDATE_SKIP_HIT),
    (Hit::UsageYes, USAGE_YES_HIT),
    (Hit::UsageNo, USAGE_NO_HIT),
];

const CHROME_BOUNDS: [(Hit, (i32, i32, i32, i32)); 5] = [
    (Hit::Pin, PIN_BUTTON),
    (Hit::Settings, SETTINGS_BUTTON),
    (Hit::Party, PARTY_BUTTON),
    (Hit::Log, LOG_BUTTON),
    (Hit::Close, CLOSE_BUTTON),
];

const fn body((left, top, width, height): (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    (left, top + BODY_OFFSET_Y, width, height)
}

pub(crate) fn is_tip_ready(since: Option<std::time::Instant>) -> bool {
    since.is_some_and(|instant| instant.elapsed().as_millis() >= TIP_DELAY_MS)
}

impl Renderer {
    fn is_in_bounds(&self, bounds: (i32, i32, i32, i32), point_x: i32, point_y: i32) -> bool {
        point_x >= self.device_pixels(bounds.0)
            && point_x < self.device_pixels(bounds.0 + bounds.2)
            && point_y >= self.device_pixels(bounds.1)
            && point_y < self.device_pixels(bounds.1 + bounds.3)
    }

    fn slider_track(&self) -> (i32, i32) {
        let (track_x, width) = VOLUME_TRACK;
        (
            self.device_pixels(track_x),
            self.device_pixels(track_x + width) - self.device_pixels(track_x),
        )
    }

    pub(crate) fn sound_slider(&self) -> (i32, i32) {
        self.slider_track()
    }

    pub(crate) fn music_slider(&self) -> (i32, i32) {
        self.slider_track()
    }

    #[cfg(test)]
    pub(crate) fn hit_test(&self, point_x: i32, point_y: i32) -> Option<Hit> {
        self.hit_test_where(point_x, point_y, |_| true)
    }

    pub(crate) fn hit_test_where(
        &self,
        point_x: i32,
        point_y: i32,
        is_allowed: impl Fn(Hit) -> bool,
    ) -> Option<Hit> {
        if point_y < self.device_pixels(CLOSE_HIT.1 + CLOSE_HIT.3) {
            for (left, right, hit) in [
                (CLOSE_HIT.0, None, Hit::Close),
                (LOG_HIT.0, Some(CLOSE_HIT.0), Hit::Log),
                (PIN_HIT.0, Some(LOG_HIT.0), Hit::Pin),
                (SETTINGS_HIT.0, Some(PIN_HIT.0), Hit::Settings),
                (PARTY_HIT.0, Some(SETTINGS_HIT.0), Hit::Party),
            ] {
                let is_in_right = right.is_none_or(|edge| point_x < self.device_pixels(edge));
                if point_x >= self.device_pixels(left) && is_in_right && is_allowed(hit) {
                    return Some(hit);
                }
            }
        }
        let is_music_on = self.is_music_on();
        let update = update_bounds(is_music_on);
        if point_x >= self.device_pixels(update.0)
            && point_y >= self.device_pixels(update.1)
            && is_allowed(Hit::Update)
        {
            return Some(Hit::Update);
        }
        CONTROL_BOUNDS
            .iter()
            .map(|(hit, bounds)| (*bounds, *hit))
            .chain(is_music_on.then_some((MUSIC_MUTE_HIT, Hit::MusicMute)))
            .chain(is_music_on.then_some((MUSIC_SKIP_HIT, Hit::MusicSkip)))
            .chain(
                info_regions(is_music_on)
                    .iter()
                    .map(|(info, bounds)| (*bounds, Hit::Info(*info))),
            )
            .chain(OVERLAY_BOUNDS.iter().map(|(hit, bounds)| (*bounds, *hit)))
            .find(|(bounds, hit)| is_allowed(*hit) && self.is_in_bounds(*bounds, point_x, point_y))
            .map(|(_, hit)| hit)
    }
}
