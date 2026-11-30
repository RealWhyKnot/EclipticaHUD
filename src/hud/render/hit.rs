use super::Renderer;
use super::layout::{
    ALPHA_DOWN_HIT, ALPHA_UP_HIT, BOARD_DELETE_HIT, BOARD_HIT, BODY_DY, CLOSE_BTN, CLOSE_HIT,
    DISCORD_DOT, DISCORD_HIT, FIGHT_NEXT_HIT, FIGHT_PREV_HIT, GRAPH_DY, LOG_BTN, LOG_CLOSE_BTN,
    LOG_CLOSE_HIT, LOG_COUNT, LOG_HIT, LOG_TAB_H, LOG_TAB_Y, LOG_TABS, LOG_TITLE, LOG_TRACK,
    LOGICAL_H, LOGICAL_W, MUSIC_HIT, MUSIC_TRACK, MUSIC_VOLUME_HIT, MUTE_HIT, PARTY_BTN,
    PARTY_CARD2, PARTY_CLOSE_BTN, PARTY_CLOSE_HIT, PARTY_HIT, PARTY_NEWER, PARTY_OLDER,
    PARTY_TOGGLE, PIN_BTN, PIN_HIT, RUN_NEXT_HIT, RUN_PREV_HIT, SCALE_DOWN_HIT, SCALE_UP_HIT,
    SETTINGS_BTN, SETTINGS_CARD, SETTINGS_HIT, SOUND_HIT, SPLITS_CARD, STAGES_BTN, TAKEN_CARD_Y,
    UPDATE_HIT, UPDATE_LATER_HIT, UPDATE_NOW_HIT, UPDATE_SKIP_HIT, USAGE_HIT, USAGE_NO_HIT,
    USAGE_YES_HIT, WINDOW_DOWN_HIT, WINDOW_UP_HIT,
};
use crate::hud::flags::{Flag, Flags};
use crate::hud::timeline::Filter;

const UPDATE_RECT: (i32, i32, i32, i32) =
    (UPDATE_HIT.0, UPDATE_HIT.1, LOGICAL_W - UPDATE_HIT.0, 32);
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
    RunPrev,
    RunNext,
    FightPrev,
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

const B: i32 = BODY_DY;
const T: i32 = TAKEN_CARD_Y + GRAPH_DY + BODY_DY;

pub(super) const INFO_REGIONS: [(Info, (i32, i32, i32, i32)); 26] = [
    (Info::Status, (14, 26 + B, 332, 20)),
    (Info::Progress, (14, 46 + B, 332, 8)),
    (Info::RunRow, (44, 54 + B, 272, 24)),
    (Info::Boss, (24, 84 + B, 210, 26)),
    (Info::Result, (26, 126 + B, 308, 28)),
    (Info::Pages, (26, 154 + B, 308, 20)),
    (Info::Target, (26, 126 + B, 308, 40)),
    (Info::Dealt(0), (26, 190 + B, 102, 40)),
    (Info::Dealt(1), (128, 190 + B, 102, 40)),
    (Info::Dealt(2), (230, 190 + B, 102, 40)),
    (Info::DealtGraph, (14, 232 + B, 332, 52)),
    (Info::LastKill, (14, 284 + B, 332, 30)),
    (Info::Taken(0), (26, T + 4, 102, 40)),
    (Info::Taken(1), (128, T + 4, 102, 40)),
    (Info::Taken(2), (230, T + 4, 102, 40)),
    (Info::TakenGraph, (14, T + 46, 332, 52)),
    (Info::LastHit, (14, T + 98, 332, 24)),
    (Info::Deaths, (14, T + 98, 332, 24)),
    (Info::TakenMore(0), (26, T + 124, 102, 38)),
    (Info::TakenMore(1), (128, T + 124, 102, 38)),
    (Info::TakenMore(2), (230, T + 124, 102, 38)),
    (Info::TopAttacks, (14, T + 166, 332, 92)),
    (Info::Vr, (14, LOGICAL_H - 30, 72, 24)),
    (Info::LogDot, (86, LOGICAL_H - 30, 50, 24)),
    (Info::Discord, DISCORD_DOT),
    (
        Info::Version,
        (
            UPDATE_HIT.0,
            UPDATE_HIT.1,
            LOGICAL_W - 14 - UPDATE_HIT.0,
            32,
        ),
    ),
];

impl Info {
    pub(crate) fn under_settings(self) -> bool {
        let (_, y, _, h) = self.rect();
        let (_, cy, _, ch) = SETTINGS_CARD;
        y + h > cy + BODY_DY && y < cy + ch + BODY_DY
    }

    pub(crate) fn live_only(self) -> bool {
        matches!(self, Info::LastHit | Info::Target | Info::TakenMore(2))
    }

    pub(crate) fn history_only(self) -> bool {
        matches!(self, Info::Result | Info::Pages | Info::Deaths)
    }

    pub(super) fn rect(self) -> (i32, i32, i32, i32) {
        INFO_REGIONS
            .iter()
            .find(|(i, _)| *i == self)
            .map_or((0, 0, 0, 0), |(_, r)| *r)
    }

    pub(super) fn tip(self, live: bool) -> &'static str {
        match (self, live) {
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
pub(crate) struct TipCtx {
    pub flags: Flags,
    pub board_status: u8,
    pub board_delete: u8,
}

impl Hit {
    pub(crate) fn clickable(self) -> bool {
        !matches!(self, Hit::Info(_) | Hit::Splits)
    }

    pub(crate) fn tip(self, c: TipCtx) -> &'static str {
        match self {
            Hit::Pin if c.flags.has(Flag::Topmost) => {
                "Kept above other windows; click to let them cover it"
            }
            Hit::Pin => "Other windows can cover the HUD; click to keep it on top",
            Hit::Settings => "Size, opacity, stat window, sound, boss music, Discord and sharing",
            Hit::Music if c.flags.has(Flag::MusicFailing) => {
                "Can't play boss music right now; the HUD keeps trying"
            }
            Hit::Music if c.flags.has(Flag::Music) => {
                "Playing the old boss music during fights; click to stop"
            }
            Hit::Music => "Play the old Ecliptica boss music during fights",
            Hit::MusicVolume => "Boss music volume; drag, click or scroll to change it",
            Hit::ScaleDown => "Make the HUD smaller",
            Hit::ScaleUp => "Make the HUD bigger",
            Hit::AlphaDown => "Make the HUD more see-through",
            Hit::AlphaUp => "Make the HUD less see-through",
            Hit::WindowDown => "Average the live DPS and damage taken over fewer seconds",
            Hit::WindowUp => "Average the live DPS and damage taken over more seconds",
            Hit::Party if c.flags.has(Flag::PartyOpen) => "Close the shared damage window",
            Hit::Party => "Open the shared damage window",
            Hit::Discord if c.flags.has(Flag::Discord) => {
                "Showing this run as your Discord status; click to stop"
            }
            Hit::Discord => "Show your run as your Discord status, with a join link",
            Hit::Usage if c.flags.has(Flag::UsageFailing) => {
                "Can't send fight data right now; the HUD tries again every 10 minutes"
            }
            Hit::Usage if c.flags.has(Flag::Usage) => {
                "Sending boss and damage data with player names removed; click to stop"
            }
            Hit::Usage => "Send boss and damage data to improve the HUD; player names are removed",
            Hit::Board if c.flags.has(Flag::Board) && c.board_status == crate::board::TAKEN => {
                "Another PC already put this VRChat name on the leaderboard"
            }
            Hit::Board if c.flags.has(Flag::Board) && c.board_status == crate::board::FAILING => {
                "Can't reach the leaderboard right now; the HUD will try again"
            }
            Hit::Board if c.flags.has(Flag::Board) => {
                "Sending your boss kills to the leaderboard; click to stop"
            }
            Hit::Board => "Put your boss kills on ecliptica.whyknot.dev under your VRChat name",
            Hit::BoardDelete if c.board_delete == DELETE_ARMED => {
                "Click again to delete your kills from the leaderboard"
            }
            Hit::BoardDelete if c.board_delete == DELETE_BUSY => {
                "Deleting your kills from the leaderboard"
            }
            Hit::BoardDelete => "Remove all your kills from ecliptica.whyknot.dev",
            Hit::Log if c.flags.has(Flag::LogOpen) => "Close the event log window",
            Hit::Log => "Open the event log window",
            Hit::Close => "Close the HUD (Esc)",
            Hit::Update => "Show the update",
            Hit::UpdateNow => "Download the new version and restart the HUD",
            Hit::UpdateLater => "Hide this for now; the update label in the corner brings it back",
            Hit::UpdateSkip => "Don't offer this version again",
            Hit::UsageYes => "Start sending fight data; settings can turn it off",
            Hit::UsageNo => "Don't send anything; settings can turn it on later",
            Hit::Mute | Hit::Sound if c.flags.has(Flag::Sound) => {
                "Mute the sound that plays when the boss targets you"
            }
            Hit::Mute | Hit::Sound => "Unmute the sound that plays when the boss targets you",
            Hit::RunPrev => "Show the previous run",
            Hit::RunNext => "Show the next run, or the live run after the newest",
            Hit::FightPrev => "Show the previous stage or boss fight of this run",
            Hit::FightNext => "Show the next stage or boss fight of this run",
            Hit::Stages if c.flags.has(Flag::Stages) => "Back to the damage cards for this page",
            Hit::Stages => "Show time, damage and deaths for each stage of this run",
            Hit::Splits => "Each stage counted with its boss fight. The lit row is this page",
            Hit::Info(i) => i.tip(c.flags.has(Flag::Live)),
        }
    }

    pub(super) fn rect(self) -> (i32, i32, i32, i32) {
        match self {
            Hit::Pin => PIN_BTN,
            Hit::Settings => SETTINGS_BTN,
            Hit::ScaleDown => body(SCALE_DOWN_HIT),
            Hit::ScaleUp => body(SCALE_UP_HIT),
            Hit::AlphaDown => body(ALPHA_DOWN_HIT),
            Hit::AlphaUp => body(ALPHA_UP_HIT),
            Hit::WindowDown => body(WINDOW_DOWN_HIT),
            Hit::WindowUp => body(WINDOW_UP_HIT),
            Hit::Party => PARTY_BTN,
            Hit::Discord => body(DISCORD_HIT),
            Hit::Music => body(MUSIC_HIT),
            Hit::MusicVolume => body(MUSIC_VOLUME_HIT),
            Hit::Usage => body(USAGE_HIT),
            Hit::Board => body(BOARD_HIT),
            Hit::BoardDelete => body(BOARD_DELETE_HIT),
            Hit::Sound => body(SOUND_HIT),
            Hit::Log => LOG_BTN,
            Hit::Close => CLOSE_BTN,
            Hit::Update => UPDATE_RECT,
            Hit::UpdateNow => UPDATE_NOW_HIT,
            Hit::UpdateLater => UPDATE_LATER_HIT,
            Hit::UpdateSkip => UPDATE_SKIP_HIT,
            Hit::UsageYes => USAGE_YES_HIT,
            Hit::UsageNo => USAGE_NO_HIT,
            Hit::Mute => body(MUTE_HIT),
            Hit::RunPrev => body(RUN_PREV_HIT),
            Hit::RunNext => body(RUN_NEXT_HIT),
            Hit::FightPrev => body(FIGHT_PREV_HIT),
            Hit::FightNext => body(FIGHT_NEXT_HIT),
            Hit::Stages => body(STAGES_BTN),
            Hit::Splits => body(SPLITS_CARD),
            Hit::Info(i) => i.rect(),
        }
    }
}

fn body((x, y, w, h): (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    (x, y + BODY_DY, w, h)
}

pub(crate) fn tip_ready(since: Option<std::time::Instant>) -> bool {
    since.is_some_and(|t| t.elapsed().as_millis() >= TIP_DELAY_MS)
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
    pub(crate) fn clickable(self) -> bool {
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

    pub(super) fn rect(self, thumb: Option<(i32, i32)>) -> (i32, i32, i32, i32) {
        match self {
            LogHit::Close => LOG_CLOSE_BTN,
            LogHit::Tab(f) => LOG_TABS
                .iter()
                .find(|t| t.0 == f)
                .map_or(LOG_CLOSE_BTN, |t| (t.2, LOG_TAB_Y, t.3, LOG_TAB_H)),
            LogHit::Thumb => {
                let (x, y, w, _) = LOG_TRACK;
                let (ty, th) = thumb.unwrap_or((0, 24));
                (x, y + ty, w, th)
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
    pub(crate) fn clickable(self) -> bool {
        matches!(
            self,
            PartyHit::Close | PartyHit::Toggle | PartyHit::Older | PartyHit::Newer
        )
    }

    pub(crate) fn tip(self, on: bool) -> &'static str {
        match self {
            PartyHit::Close => "Close this window (Esc)",
            PartyHit::Toggle if on => "Stop sharing your boss damage",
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

    pub(super) fn rect(self) -> (i32, i32, i32, i32) {
        match self {
            PartyHit::Close => PARTY_CLOSE_BTN,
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
    fn in_rect(&self, r: (i32, i32, i32, i32), x: i32, y: i32) -> bool {
        x >= self.px(r.0) && x < self.px(r.0 + r.2) && y >= self.px(r.1) && y < self.px(r.1 + r.3)
    }

    pub(crate) fn music_slider(&self) -> (i32, i32) {
        let (x, width) = MUSIC_TRACK;
        (self.px(x), self.px(x + width) - self.px(x))
    }

    #[cfg(test)]
    pub(crate) fn hit_test(&self, x: i32, y: i32) -> Option<Hit> {
        self.hit_test_where(x, y, |_| true)
    }

    pub(crate) fn hit_test_where(&self, x: i32, y: i32, ok: impl Fn(Hit) -> bool) -> Option<Hit> {
        if y < self.px(CLOSE_HIT.1 + CLOSE_HIT.3) {
            if x >= self.px(CLOSE_HIT.0) && ok(Hit::Close) {
                return Some(Hit::Close);
            }
            if x >= self.px(LOG_HIT.0) && x < self.px(CLOSE_HIT.0) && ok(Hit::Log) {
                return Some(Hit::Log);
            }
            if x >= self.px(PIN_HIT.0) && x < self.px(LOG_HIT.0) && ok(Hit::Pin) {
                return Some(Hit::Pin);
            }
            if x >= self.px(SETTINGS_HIT.0) && x < self.px(PIN_HIT.0) && ok(Hit::Settings) {
                return Some(Hit::Settings);
            }
            if x >= self.px(PARTY_HIT.0) && x < self.px(SETTINGS_HIT.0) && ok(Hit::Party) {
                return Some(Hit::Party);
            }
        }
        if x >= self.px(UPDATE_HIT.0) && y >= self.px(UPDATE_HIT.1) && ok(Hit::Update) {
            return Some(Hit::Update);
        }
        let regions = [
            Hit::ScaleDown,
            Hit::ScaleUp,
            Hit::AlphaDown,
            Hit::AlphaUp,
            Hit::WindowDown,
            Hit::WindowUp,
            Hit::Sound,
            Hit::Music,
            Hit::MusicVolume,
            Hit::Discord,
            Hit::Usage,
            Hit::Board,
            Hit::BoardDelete,
            Hit::Mute,
            Hit::RunPrev,
            Hit::RunNext,
            Hit::FightPrev,
            Hit::FightNext,
            Hit::Stages,
        ]
        .map(|h| (h.rect(), h));
        regions
            .into_iter()
            .chain(INFO_REGIONS.iter().map(|(i, r)| (*r, Hit::Info(*i))))
            .chain([
                (Hit::Splits.rect(), Hit::Splits),
                (UPDATE_NOW_HIT, Hit::UpdateNow),
                (UPDATE_LATER_HIT, Hit::UpdateLater),
                (UPDATE_SKIP_HIT, Hit::UpdateSkip),
                (USAGE_YES_HIT, Hit::UsageYes),
                (USAGE_NO_HIT, Hit::UsageNo),
            ])
            .find(|(r, h)| ok(*h) && self.in_rect(*r, x, y))
            .map(|(_, h)| h)
    }

    pub(crate) fn log_hit_test(&self, x: i32, y: i32, thumb: Option<(i32, i32)>) -> Option<LogHit> {
        if y < self.px(LOG_CLOSE_HIT.1 + LOG_CLOSE_HIT.3) && x >= self.px(LOG_CLOSE_HIT.0) {
            return Some(LogHit::Close);
        }
        for (filter, _, tx, tw) in LOG_TABS {
            if self.in_rect((tx, LOG_TAB_Y, tw, LOG_TAB_H), x, y) {
                return Some(LogHit::Tab(filter));
            }
        }
        for (rect, hit) in [(LOG_TITLE, LogHit::Title), (LOG_COUNT, LogHit::Count)] {
            if self.in_rect(rect, x, y) {
                return Some(hit);
            }
        }
        let (tx, ty, tw, th) = LOG_TRACK;
        if let Some((oy, oh)) = thumb
            && self.in_rect((tx - 6, ty, tw + 12, th), x, y)
        {
            if self.in_rect((tx - 6, ty + oy, tw + 12, oh), x, y) {
                return Some(LogHit::Thumb);
            }
            return Some(LogHit::Track);
        }
        None
    }

    pub(crate) fn party_hit_test(
        &self,
        x: i32,
        y: i32,
        pointer: Pointer,
        pager: bool,
    ) -> Option<PartyHit> {
        let vr = pointer == Pointer::Laser;
        let (cx, cy, cw, ch) = PARTY_CLOSE_HIT;
        if !vr && self.in_rect((cx, cy, cw, ch), x, y) {
            return Some(PartyHit::Close);
        }
        [
            PartyHit::Toggle,
            PartyHit::Older,
            PartyHit::Newer,
            PartyHit::Status,
            PartyHit::Rank,
            PartyHit::Board,
        ]
        .into_iter()
        .filter(|h| !vr || !h.clickable())
        .filter(|h| pager || !matches!(h, PartyHit::Older | PartyHit::Newer))
        .find(|h| self.in_rect(h.rect(), x, y))
    }
}
