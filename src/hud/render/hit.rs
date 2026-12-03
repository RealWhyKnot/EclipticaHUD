use super::Renderer;
use super::layout::{
    ALPHA_DOWN_HIT, ALPHA_UP_HIT, BOARD_DELETE_HIT, BOARD_HIT, BODY_OFFSET_Y, CLOSE_BUTTON,
    CLOSE_HIT, DISCORD_DOT, DISCORD_HIT, FIGHT_NEXT_HIT, FIGHT_PREVIOUS_HIT, GRAPH_OFFSET_Y,
    LOG_BUTTON, LOG_CLOSE_BUTTON, LOG_CLOSE_HIT, LOG_COUNT, LOG_HIT, LOG_TAB_HEIGHT, LOG_TAB_TOP,
    LOG_TABS, LOG_TITLE, LOG_TRACK, LOGICAL_HEIGHT, LOGICAL_WIDTH, MUSIC_HIT, MUSIC_TRACK,
    MUSIC_VOLUME_HIT, MUTE_HIT, PARTY_BUTTON, PARTY_CARD2, PARTY_CLOSE_BUTTON, PARTY_CLOSE_HIT,
    PARTY_HIT, PARTY_NEWER, PARTY_OLDER, PARTY_TOGGLE, PIN_BUTTON, PIN_HIT, RUN_NEXT_HIT,
    RUN_PREVIOUS_HIT, SCALE_DOWN_HIT, SCALE_UP_HIT, SETTINGS_BUTTON, SETTINGS_CARD, SETTINGS_HIT,
    SOUND_HIT, SPLITS_CARD, STAGES_BUTTON, TAKEN_CARD_TOP, UPDATE_HIT, UPDATE_LATER_HIT,
    UPDATE_NOW_HIT, UPDATE_SKIP_HIT, USAGE_HIT, USAGE_NO_HIT, USAGE_YES_HIT, WINDOW_DOWN_HIT,
    WINDOW_UP_HIT,
};
use crate::hud::flags::{Flag, Flags};
use crate::hud::timeline::Filter;

const UPDATE_BOUNDS: (i32, i32, i32, i32) =
    (UPDATE_HIT.0, UPDATE_HIT.1, LOGICAL_WIDTH - UPDATE_HIT.0, 32);
const VERSION_BOUNDS: (i32, i32, i32, i32) =
    (UPDATE_BOUNDS.0, UPDATE_BOUNDS.1, UPDATE_BOUNDS.2 - 14, 32);
const TIP_DELAY_MS: u128 = 450;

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
    Vr,
    LogDot,
    Discord,
    Version,
}

const BODY_OFFSET: i32 = BODY_OFFSET_Y;
const TAKEN_OFFSET: i32 = TAKEN_CARD_TOP + GRAPH_OFFSET_Y + BODY_OFFSET_Y;

pub(super) const INFO_REGIONS: [(Info, (i32, i32, i32, i32)); 26] = [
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
    (Info::Vr, (14, LOGICAL_HEIGHT - 30, 72, 24)),
    (Info::LogDot, (86, LOGICAL_HEIGHT - 30, 50, 24)),
    (Info::Discord, DISCORD_DOT),
    (Info::Version, VERSION_BOUNDS),
];

impl Info {
    pub(crate) fn is_under_settings(self) -> bool {
        let (_, region_y, _, region_height) = self.bounds();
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

    pub(super) fn bounds(self) -> (i32, i32, i32, i32) {
        INFO_REGIONS
            .iter()
            .find(|(info, _)| *info == self)
            .map_or((0, 0, 0, 0), |(_, bounds)| *bounds)
    }

    pub(super) fn tip(self, is_live: bool) -> &'static str {
        match (self, is_live) {
            (Info::Status, _) => "Stage, run phase and class, plus tokens picked up this stage",
            (Info::Progress, _) => "How far the run has progressed through this stage",
            (Info::RunRow, true) => "Run number and the stage counter of the live run",
            (Info::RunRow, false) => {
                "Run number, start time, stage and deaths; LOST means a boss survived"
            }
            (Info::Boss, true) => {
                "Stage you are clearing or boss you are fighting, numbered by stage"
            }
            (Info::Boss, false) => {
                "Purple STAGE 2 is the clearing on stage 2, red BOSS 2 is its boss"
            }
            (Info::Pages, _) => "Every page of this run in order, S for a stage, B for its boss",
            (Info::Result, _) => {
                "Killed, lost (run ended with it alive) or unfinished, plus fight time"
            }
            (Info::Dealt(0), true) => "Damage per second over the stat window, or across the run",
            (Info::Dealt(0), false) => "All damage you dealt in this fight, across phases",
            (Info::Dealt(1), true) => {
                "Your DPS this fight or stage; between bosses, all run damage"
            }
            (Info::Dealt(1), false) => "Your fight damage divided by the fight time",
            (Info::Dealt(2), true) => {
                "Your damage this fight or stage; between bosses, kills out of fights"
            }
            (Info::Dealt(2), false) => "How long the fight lasted",
            (Info::DealtGraph, _) => {
                "Your damage per second across the fight; lines mark new phases"
            }
            (Info::LastKill, true) => "What the game credited you with on your last boss kill",
            (Info::LastKill, false) => "What the game credited you with when this boss died",
            (Info::Taken(0), true) => {
                "Damage taken per second over the stat window, or across the run"
            }
            (Info::Taken(0), false) => "All damage you took in this fight or run",
            (Info::Taken(1), true) => {
                "Damage taken per second this fight or stage; between bosses, run total"
            }
            (Info::Taken(1), false) => "Damage taken divided by the fight or run time",
            (Info::Taken(2), true) => {
                "Damage you took this fight or stage; between bosses, run deaths"
            }
            (Info::Taken(2), false) | (Info::TakenMore(0), true) => "How many times you were hit",
            (Info::TakenGraph, _) => {
                "Damage you took per second across the fight; lines mark new phases"
            }
            (Info::LastHit, _) => "Newest hit on you, who it came from and how long ago",
            (Info::Deaths, _) => "How many times you died in this fight or run",
            (Info::TakenMore(0), false) | (Info::TakenMore(1), true) => {
                "The largest single hit on you"
            }
            (Info::TakenMore(1), false) | (Info::TakenMore(2), _) => {
                "Damage taken divided by the number of hits"
            }
            (Info::Dealt(_) | Info::Taken(_) | Info::TakenMore(_), _) => "",
            (Info::TopAttacks, true) => {
                "The attacks that hurt most and how often each hit; run deaths at right"
            }
            (Info::TopAttacks, false) => "The attacks that hurt most and how often each hit",
            (Info::Vr, _) => "SteamVR overlay: green when on, grey without SteamVR, red on errors",
            (Info::LogDot, _) => {
                "VRChat log: green while it's being read, amber while waiting for it"
            }
            (Info::Target, _) => "Who the boss is after, and for how long",
            (Info::Discord, _) => {
                "Discord status: green showing, amber waiting, red refused, grey off"
            }
            (Info::Version, _) => "Running version; a new release shows here when available",
        }
    }
}

pub(crate) const DELETE_ARMED: u8 = 1;
pub(crate) const DELETE_BUSY: u8 = 2;

#[derive(Clone, Copy)]
pub(crate) struct TooltipContext {
    pub flags: Flags,
    pub board_status: u8,
    pub board_delete: u8,
}

impl Hit {
    pub(crate) fn is_clickable(self) -> bool {
        !matches!(self, Hit::Info(_) | Hit::Splits)
    }

    pub(crate) fn tip(self, context: TooltipContext) -> &'static str {
        match self {
            Hit::Pin if context.flags.has(Flag::Topmost) => {
                "Kept above other windows; click to let them cover it"
            }
            Hit::Pin => "Other windows can cover the HUD; click to keep it on top",
            Hit::Settings => "Size, opacity, stat window, sound, old music, Discord and sharing",
            Hit::Music if context.flags.has(Flag::MusicFailing) => {
                "Can't play old music right now; the HUD keeps trying"
            }
            Hit::Music if context.flags.has(Flag::Music) => {
                "Playing the old Ecliptica music; click to stop"
            }
            Hit::Music => "Play the old Ecliptica music",
            Hit::MusicVolume => "Old music volume; drag, click or scroll to change it",
            Hit::ScaleDown => "Make the HUD smaller",
            Hit::ScaleUp => "Make the HUD bigger",
            Hit::AlphaDown => "Make the HUD more see-through",
            Hit::AlphaUp => "Make the HUD less see-through",
            Hit::WindowDown => "Average the live DPS and damage taken over fewer seconds",
            Hit::WindowUp => "Average the live DPS and damage taken over more seconds",
            Hit::Party if context.flags.has(Flag::PartyOpen) => "Close the shared damage window",
            Hit::Party => "Open the shared damage window",
            Hit::Discord if context.flags.has(Flag::Discord) => {
                "Showing this run as your Discord status; click to stop"
            }
            Hit::Discord => "Show your run as your Discord status, with a join link",
            Hit::Usage if context.flags.has(Flag::UsageFailing) => {
                "Can't send fight data right now; the HUD tries again every 10 minutes"
            }
            Hit::Usage if context.flags.has(Flag::Usage) => {
                "Sending boss and damage data with player names removed; click to stop"
            }
            Hit::Usage => "Send boss and damage data to improve the HUD; player names are removed",
            Hit::Board if context.flags.has(Flag::Board) => match context.board_status {
                crate::board::TAKEN => "Another PC already put this VRChat name on the leaderboard",
                crate::board::FAILING => {
                    "Can't reach the leaderboard right now; the HUD will try again"
                }
                _ => "Sending your boss kills to the leaderboard; click to stop",
            },
            Hit::Board => "Put your boss kills on ecliptica.whyknot.dev under your VRChat name",
            Hit::BoardDelete => match context.board_delete {
                DELETE_ARMED => "Click again to delete your kills from the leaderboard",
                DELETE_BUSY => "Deleting your kills from the leaderboard",
                _ => "Remove all your kills from ecliptica.whyknot.dev",
            },
            Hit::Log if context.flags.has(Flag::LogOpen) => "Close the event log window",
            Hit::Log => "Open the event log window",
            Hit::Close => "Close the HUD (Esc)",
            Hit::Update => "Show the update",
            Hit::UpdateNow => "Download the new version and restart the HUD",
            Hit::UpdateLater => "Hide this for now; the update label in the corner brings it back",
            Hit::UpdateSkip => "Don't offer this version again",
            Hit::UsageYes => "Start sending fight data; settings can turn it off",
            Hit::UsageNo => "Don't send anything; settings can turn it on later",
            Hit::Mute | Hit::Sound if context.flags.has(Flag::Sound) => {
                "Mute the sound that plays when the boss targets you"
            }
            Hit::Mute | Hit::Sound => "Unmute the sound that plays when the boss targets you",
            Hit::RunPrevious => "Show the previous run",
            Hit::RunNext => "Show the next run, or the live run after the newest",
            Hit::FightPrevious => "Show the previous stage or boss fight of this run",
            Hit::FightNext => "Show the next stage or boss fight of this run",
            Hit::Stages if context.flags.has(Flag::Stages) => {
                "Back to the damage cards for this page"
            }
            Hit::Stages => "Show time, damage and deaths for each stage of this run",
            Hit::Splits => "Each stage counted with its boss fight. The lit row is this page",
            Hit::Info(info) => info.tip(context.flags.has(Flag::Live)),
        }
    }

    pub(super) fn bounds(self) -> (i32, i32, i32, i32) {
        if let Hit::Info(info) = self {
            return info.bounds();
        }
        CONTROL_BOUNDS
            .iter()
            .chain(OVERLAY_BOUNDS.iter())
            .chain(CHROME_BOUNDS.iter())
            .find(|(hit, _)| *hit == self)
            .map_or((0, 0, 0, 0), |(_, bounds)| *bounds)
    }
}

const CONTROL_BOUNDS: [(Hit, (i32, i32, i32, i32)); 19] = [
    (Hit::ScaleDown, body(SCALE_DOWN_HIT)),
    (Hit::ScaleUp, body(SCALE_UP_HIT)),
    (Hit::AlphaDown, body(ALPHA_DOWN_HIT)),
    (Hit::AlphaUp, body(ALPHA_UP_HIT)),
    (Hit::WindowDown, body(WINDOW_DOWN_HIT)),
    (Hit::WindowUp, body(WINDOW_UP_HIT)),
    (Hit::Sound, body(SOUND_HIT)),
    (Hit::Music, body(MUSIC_HIT)),
    (Hit::MusicVolume, body(MUSIC_VOLUME_HIT)),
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

const CHROME_BOUNDS: [(Hit, (i32, i32, i32, i32)); 6] = [
    (Hit::Pin, PIN_BUTTON),
    (Hit::Settings, SETTINGS_BUTTON),
    (Hit::Party, PARTY_BUTTON),
    (Hit::Log, LOG_BUTTON),
    (Hit::Close, CLOSE_BUTTON),
    (Hit::Update, UPDATE_BOUNDS),
];

const fn body((left, top, width, height): (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    (left, top + BODY_OFFSET_Y, width, height)
}

pub(crate) fn is_tip_ready(since: Option<std::time::Instant>) -> bool {
    since.is_some_and(|instant| instant.elapsed().as_millis() >= TIP_DELAY_MS)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LogHit {
    Close,
    Tab(Filter),
    Thumb,
    Track,
    Title,
    Count,
}

impl LogHit {
    pub(crate) fn is_clickable(self) -> bool {
        !matches!(self, LogHit::Title | LogHit::Count)
    }

    pub(crate) fn tip(self) -> &'static str {
        match self {
            LogHit::Title => "Every hit you took and every aggro switch, newest first",
            LogHit::Count => "Events in this filter; a grey line marks where a boss fight starts",
            LogHit::Close => "Close the log (Esc)",
            LogHit::Tab(Filter::All) => "Show hits and aggro switches",
            LogHit::Tab(Filter::Damage) => "Show only damage you took",
            LogHit::Tab(Filter::Targets) => "Show only aggro switches",
            LogHit::Thumb => "Drag to scroll, or use the wheel",
            LogHit::Track => "Click to jump a page",
        }
    }

    pub(super) fn bounds(self, thumb: Option<(i32, i32)>) -> (i32, i32, i32, i32) {
        match self {
            LogHit::Close => LOG_CLOSE_BUTTON,
            LogHit::Tab(filter) => LOG_TABS
                .iter()
                .find(|tab| tab.0 == filter)
                .map_or(LOG_CLOSE_BUTTON, |tab| {
                    (tab.2, LOG_TAB_TOP, tab.3, LOG_TAB_HEIGHT)
                }),
            LogHit::Thumb => {
                let (track_x, track_y, track_width, _) = LOG_TRACK;
                let (thumb_y, thumb_height) = thumb.unwrap_or((0, 24));
                (track_x, track_y + thumb_y, track_width, thumb_height)
            }
            LogHit::Track => LOG_TRACK,
            LogHit::Title => LOG_TITLE,
            LogHit::Count => LOG_COUNT,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PartyHit {
    Close,
    Toggle,
    Older,
    Newer,
    Status,
    Rank,
    Board,
}

const PARTY_STATUS: (i32, i32, i32, i32) = (180, 44, 166, 24);
const PARTY_RANK_AREA: (i32, i32, i32, i32) = (14, 68, 332, 48);

impl PartyHit {
    pub(crate) fn is_clickable(self) -> bool {
        matches!(
            self,
            PartyHit::Close | PartyHit::Toggle | PartyHit::Older | PartyHit::Newer
        )
    }

    pub(crate) fn tip(self, is_enabled: bool) -> &'static str {
        match self {
            PartyHit::Close => "Close this window (Esc)",
            PartyHit::Toggle if is_enabled => "Stop sharing your boss damage",
            PartyHit::Toggle => "Share your boss damage with others here who turn this on too",
            PartyHit::Older => "Show an earlier shared fight",
            PartyHit::Newer => "Show a later shared fight",
            PartyHit::Status => "Connection to the shared damage server",
            PartyHit::Rank => "Your place among the players here who share, by damage this fight",
            PartyHit::Board => {
                "Boss damage, highest first. Amber DEAD can be revived, red DEAD can't"
            }
        }
    }

    pub(super) fn bounds(self) -> (i32, i32, i32, i32) {
        match self {
            PartyHit::Close => PARTY_CLOSE_BUTTON,
            PartyHit::Toggle => PARTY_TOGGLE,
            PartyHit::Older => PARTY_OLDER,
            PartyHit::Newer => PARTY_NEWER,
            PartyHit::Status => PARTY_STATUS,
            PartyHit::Rank => PARTY_RANK_AREA,
            PartyHit::Board => PARTY_CARD2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pointer {
    Mouse,
    Laser,
}

impl Renderer {
    fn is_in_bounds(&self, bounds: (i32, i32, i32, i32), point_x: i32, point_y: i32) -> bool {
        point_x >= self.device_pixels(bounds.0)
            && point_x < self.device_pixels(bounds.0 + bounds.2)
            && point_y >= self.device_pixels(bounds.1)
            && point_y < self.device_pixels(bounds.1 + bounds.3)
    }

    pub(crate) fn music_slider(&self) -> (i32, i32) {
        let (track_x, width) = MUSIC_TRACK;
        (
            self.device_pixels(track_x),
            self.device_pixels(track_x + width) - self.device_pixels(track_x),
        )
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
        if point_x >= self.device_pixels(UPDATE_HIT.0)
            && point_y >= self.device_pixels(UPDATE_HIT.1)
            && is_allowed(Hit::Update)
        {
            return Some(Hit::Update);
        }
        CONTROL_BOUNDS
            .iter()
            .map(|(hit, bounds)| (*bounds, *hit))
            .chain(
                INFO_REGIONS
                    .iter()
                    .map(|(info, bounds)| (*bounds, Hit::Info(*info))),
            )
            .chain(OVERLAY_BOUNDS.iter().map(|(hit, bounds)| (*bounds, *hit)))
            .find(|(bounds, hit)| is_allowed(*hit) && self.is_in_bounds(*bounds, point_x, point_y))
            .map(|(_, hit)| hit)
    }

    pub(crate) fn log_hit_test(
        &self,
        point_x: i32,
        point_y: i32,
        thumb: Option<(i32, i32)>,
    ) -> Option<LogHit> {
        if point_y < self.device_pixels(LOG_CLOSE_HIT.1 + LOG_CLOSE_HIT.3)
            && point_x >= self.device_pixels(LOG_CLOSE_HIT.0)
        {
            return Some(LogHit::Close);
        }
        for (filter, _, tab_x, tab_width) in LOG_TABS {
            if self.is_in_bounds(
                (tab_x, LOG_TAB_TOP, tab_width, LOG_TAB_HEIGHT),
                point_x,
                point_y,
            ) {
                return Some(LogHit::Tab(filter));
            }
        }
        for (bounds, hit) in [(LOG_TITLE, LogHit::Title), (LOG_COUNT, LogHit::Count)] {
            if self.is_in_bounds(bounds, point_x, point_y) {
                return Some(hit);
            }
        }
        let (track_x, track_y, track_width, track_height) = LOG_TRACK;
        if let Some((offset_y, thumb_height)) = thumb
            && self.is_in_bounds(
                (track_x - 6, track_y, track_width + 12, track_height),
                point_x,
                point_y,
            )
        {
            let thumb_bounds = (
                track_x - 6,
                track_y + offset_y,
                track_width + 12,
                thumb_height,
            );
            return Some(if self.is_in_bounds(thumb_bounds, point_x, point_y) {
                LogHit::Thumb
            } else {
                LogHit::Track
            });
        }
        None
    }

    pub(crate) fn party_hit_test(
        &self,
        point_x: i32,
        point_y: i32,
        pointer: Pointer,
        has_pager: bool,
    ) -> Option<PartyHit> {
        const PARTY_HITS: [PartyHit; 6] = [
            PartyHit::Toggle,
            PartyHit::Older,
            PartyHit::Newer,
            PartyHit::Status,
            PartyHit::Rank,
            PartyHit::Board,
        ];
        let is_vr = pointer == Pointer::Laser;
        if !is_vr && self.is_in_bounds(PARTY_CLOSE_HIT, point_x, point_y) {
            return Some(PartyHit::Close);
        }
        PARTY_HITS
            .into_iter()
            .filter(|hit| !is_vr || !hit.is_clickable())
            .filter(|hit| has_pager || !matches!(hit, PartyHit::Older | PartyHit::Newer))
            .find(|hit| self.is_in_bounds(hit.bounds(), point_x, point_y))
    }
}
