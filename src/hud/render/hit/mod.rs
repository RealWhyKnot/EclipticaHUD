mod panels;
mod tips;

pub(crate) use panels::{LogHit, PartyHit, PartyHitOptions, Pointer};
pub(crate) use tips::TooltipContext;

use super::Renderer;
use super::layout::VOLUME_TRACK;

const TIP_DELAY_MS: u128 = 450;

pub(crate) const DELETE_ARMED: u8 = 1;
pub(crate) const DELETE_BUSY: u8 = 2;
pub(crate) const SUPPORT_URL: &str = "https://ecliptica.whyknot.dev/supporters";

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
    RedoneStageMusic,
    MusicVolume,
    MusicCacheClear,
    MusicMute,
    MusicSkip,
    VrHand,
    VrPlace,
    Usage,
    Board,
    BoardDelete,
    Support,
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

impl Info {
    pub(crate) fn is_under_settings(self) -> bool {
        !matches!(
            self,
            Self::Status
                | Self::Progress
                | Self::RunRow
                | Self::MusicTrack
                | Self::Vr
                | Self::LogDot
                | Self::Discord
                | Self::Version
        )
    }

    pub(crate) fn is_live_only(self) -> bool {
        matches!(self, Self::LastHit | Self::Target | Self::TakenMore(2))
    }

    pub(crate) fn is_history_only(self) -> bool {
        matches!(self, Self::Result | Self::Pages | Self::Deaths)
    }

    pub(crate) const fn attr_name(self) -> &'static str {
        match self {
            Self::Status => "info-status",
            Self::Progress => "info-progress",
            Self::RunRow => "info-run-row",
            Self::Boss => "info-boss",
            Self::Result => "info-result",
            Self::Pages => "info-pages",
            Self::Dealt(1) => "info-dealt-1",
            Self::Dealt(2) => "info-dealt-2",
            Self::Dealt(_) => "info-dealt-0",
            Self::DealtGraph => "info-dealt-graph",
            Self::LastKill => "info-last-kill",
            Self::Taken(1) => "info-taken-1",
            Self::Taken(2) => "info-taken-2",
            Self::Taken(_) => "info-taken-0",
            Self::TakenGraph => "info-taken-graph",
            Self::LastHit => "info-last-hit",
            Self::Deaths => "info-deaths",
            Self::TakenMore(1) => "info-taken-more-1",
            Self::TakenMore(2) => "info-taken-more-2",
            Self::TakenMore(_) => "info-taken-more-0",
            Self::TopAttacks => "info-top-attacks",
            Self::Target => "info-target",
            Self::MusicTrack => "info-music-track",
            Self::Vr => "info-vr",
            Self::LogDot => "info-log-dot",
            Self::Discord => "info-discord",
            Self::Version => "info-version",
        }
    }

    pub(crate) fn from_attr(name: &str) -> Option<Self> {
        match name {
            "info-status" => Some(Self::Status),
            "info-progress" => Some(Self::Progress),
            "info-run-row" => Some(Self::RunRow),
            "info-boss" => Some(Self::Boss),
            "info-result" => Some(Self::Result),
            "info-pages" => Some(Self::Pages),
            "info-dealt-0" => Some(Self::Dealt(0)),
            "info-dealt-1" => Some(Self::Dealt(1)),
            "info-dealt-2" => Some(Self::Dealt(2)),
            "info-dealt-graph" => Some(Self::DealtGraph),
            "info-last-kill" => Some(Self::LastKill),
            "info-taken-0" => Some(Self::Taken(0)),
            "info-taken-1" => Some(Self::Taken(1)),
            "info-taken-2" => Some(Self::Taken(2)),
            "info-taken-graph" => Some(Self::TakenGraph),
            "info-last-hit" => Some(Self::LastHit),
            "info-deaths" => Some(Self::Deaths),
            "info-taken-more-0" => Some(Self::TakenMore(0)),
            "info-taken-more-1" => Some(Self::TakenMore(1)),
            "info-taken-more-2" => Some(Self::TakenMore(2)),
            "info-top-attacks" => Some(Self::TopAttacks),
            "info-target" => Some(Self::Target),
            "info-music-track" => Some(Self::MusicTrack),
            "info-vr" => Some(Self::Vr),
            "info-log-dot" => Some(Self::LogDot),
            "info-discord" => Some(Self::Discord),
            "info-version" => Some(Self::Version),
            _ => None,
        }
    }
}

impl Hit {
    pub(crate) fn is_clickable(self) -> bool {
        !matches!(self, Self::Info(_) | Self::Splits)
    }

    pub(crate) const fn attr_name(self) -> &'static str {
        match self {
            Self::Pin => "pin",
            Self::Settings => "settings",
            Self::ScaleDown => "scale-down",
            Self::ScaleUp => "scale-up",
            Self::AlphaDown => "alpha-down",
            Self::AlphaUp => "alpha-up",
            Self::WindowDown => "window-down",
            Self::WindowUp => "window-up",
            Self::Party => "party",
            Self::Discord => "discord",
            Self::Music => "music",
            Self::RedoneStageMusic => "redone-stage-music",
            Self::MusicVolume => "music-volume",
            Self::MusicCacheClear => "music-cache-clear",
            Self::MusicMute => "music-mute",
            Self::MusicSkip => "music-skip",
            Self::VrHand => "vr-hand",
            Self::VrPlace => "vr-place",
            Self::Usage => "usage",
            Self::Board => "board",
            Self::BoardDelete => "board-delete",
            Self::Support => "support",
            Self::Log => "log",
            Self::Close => "close",
            Self::Update => "update",
            Self::UpdateNow => "update-now",
            Self::UpdateLater => "update-later",
            Self::UpdateSkip => "update-skip",
            Self::UsageYes => "usage-yes",
            Self::UsageNo => "usage-no",
            Self::Mute => "mute",
            Self::Sound => "sound",
            Self::SoundVolume => "sound-volume",
            Self::RunPrevious => "run-prev",
            Self::RunNext => "run-next",
            Self::FightPrevious => "fight-prev",
            Self::FightNext => "fight-next",
            Self::Stages => "stages",
            Self::Splits => "splits",
            Self::Info(info) => info.attr_name(),
        }
    }

    pub(crate) fn from_attr(name: &str) -> Option<Self> {
        match name {
            "pin" => Some(Self::Pin),
            "settings" => Some(Self::Settings),
            "scale-down" => Some(Self::ScaleDown),
            "scale-up" => Some(Self::ScaleUp),
            "alpha-down" => Some(Self::AlphaDown),
            "alpha-up" => Some(Self::AlphaUp),
            "window-down" => Some(Self::WindowDown),
            "window-up" => Some(Self::WindowUp),
            "party" => Some(Self::Party),
            "discord" => Some(Self::Discord),
            "music" => Some(Self::Music),
            "redone-stage-music" => Some(Self::RedoneStageMusic),
            "music-volume" => Some(Self::MusicVolume),
            "music-cache-clear" => Some(Self::MusicCacheClear),
            "music-mute" => Some(Self::MusicMute),
            "music-skip" => Some(Self::MusicSkip),
            "vr-hand" => Some(Self::VrHand),
            "vr-place" => Some(Self::VrPlace),
            "usage" => Some(Self::Usage),
            "board" => Some(Self::Board),
            "board-delete" => Some(Self::BoardDelete),
            "support" => Some(Self::Support),
            "log" => Some(Self::Log),
            "close" => Some(Self::Close),
            "update" => Some(Self::Update),
            "update-now" => Some(Self::UpdateNow),
            "update-later" => Some(Self::UpdateLater),
            "update-skip" => Some(Self::UpdateSkip),
            "usage-yes" => Some(Self::UsageYes),
            "usage-no" => Some(Self::UsageNo),
            "mute" => Some(Self::Mute),
            "sound" => Some(Self::Sound),
            "sound-volume" => Some(Self::SoundVolume),
            "run-prev" => Some(Self::RunPrevious),
            "run-next" => Some(Self::RunNext),
            "fight-prev" => Some(Self::FightPrevious),
            "fight-next" => Some(Self::FightNext),
            "stages" => Some(Self::Stages),
            "splits" => Some(Self::Splits),
            _ => Info::from_attr(name).map(Self::Info),
        }
    }
}

pub(crate) fn is_tip_ready(since: Option<std::time::Instant>) -> bool {
    since.is_some_and(|instant| instant.elapsed().as_millis() >= TIP_DELAY_MS)
}

impl Renderer {
    fn slider_track(&self, element_id: &str) -> (i32, i32) {
        if let Some((left, _, width, _)) = self.engine.element_rect_px(element_id)
            && width > 0
        {
            return (left, width);
        }
        let (track_x, width) = VOLUME_TRACK;
        (
            self.device_pixels(track_x),
            self.device_pixels(track_x + width) - self.device_pixels(track_x),
        )
    }

    pub(crate) fn sound_slider(&self) -> (i32, i32) {
        self.slider_track("sound-slider-track")
    }

    pub(crate) fn music_slider(&self) -> (i32, i32) {
        self.slider_track("music-slider-track")
    }

    pub(crate) fn hit_test_where(
        &self,
        point_x: i32,
        point_y: i32,
        is_allowed: impl Fn(Hit) -> bool,
    ) -> Option<Hit> {
        self.engine
            .hit_stack(point_x, point_y)
            .into_iter()
            .filter_map(|name| Hit::from_attr(&name))
            .find(|&hit| is_allowed(hit))
    }
}
