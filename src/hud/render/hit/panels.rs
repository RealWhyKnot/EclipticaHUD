use super::super::Renderer;
use super::super::layout::{
    LOG_CLOSE_BUTTON, LOG_CLOSE_HIT, LOG_COUNT, LOG_TAB_HEIGHT, LOG_TAB_TOP, LOG_TABS, LOG_TITLE,
    LOG_TRACK, PARTY_CARD2, PARTY_CLOSE_BUTTON, PARTY_CLOSE_HIT, PARTY_COPY_HIT, PARTY_MODE_HIT,
    PARTY_NEWER, PARTY_OLDER, PARTY_ROW_HEIGHT, PARTY_ROW_TOP, PARTY_ROWS, PARTY_TOGGLE,
};
use crate::hud::timeline::Filter;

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

    pub(in super::super) fn bounds(self, thumb: Option<(i32, i32)>) -> (i32, i32, i32, i32) {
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
    Mode,
    Copy,
    Status,
    Rank,
    Board,
    Row(usize),
}

#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct PartyHitOptions {
    pub has_pager: bool,
    pub has_mode: bool,
    pub has_copy: bool,
    pub row_count: usize,
}

const PARTY_STATUS: (i32, i32, i32, i32) = (180, 44, 166, 24);
const PARTY_RANK_AREA: (i32, i32, i32, i32) = (14, 68, 332, 48);

impl PartyHit {
    pub(crate) fn is_clickable(self) -> bool {
        matches!(
            self,
            PartyHit::Close
                | PartyHit::Toggle
                | PartyHit::Older
                | PartyHit::Newer
                | PartyHit::Mode
                | PartyHit::Copy
        )
    }

    pub(crate) fn tip(self, is_enabled: bool) -> &'static str {
        match self {
            PartyHit::Close => "Close this window (Esc)",
            PartyHit::Toggle if is_enabled => "Stop sharing your boss damage",
            PartyHit::Toggle => "Share your boss damage with others here who turn this on too",
            PartyHit::Older => "Show an earlier shared fight",
            PartyHit::Newer => "Show a later shared fight",
            PartyHit::Mode => "Switch between boss-only and total fight damage",
            PartyHit::Copy => "Copy fight summary for Discord",
            PartyHit::Status => "Connection to the shared damage server",
            PartyHit::Rank => "Your place among the players here who share, by damage this fight",
            PartyHit::Board | PartyHit::Row(_) => {
                "Boss damage, highest first. Amber DEAD can be revived, red DEAD can't"
            }
        }
    }

    pub(in super::super) fn bounds(self) -> (i32, i32, i32, i32) {
        match self {
            PartyHit::Close => PARTY_CLOSE_BUTTON,
            PartyHit::Toggle => PARTY_TOGGLE,
            PartyHit::Older => PARTY_OLDER,
            PartyHit::Newer => PARTY_NEWER,
            PartyHit::Mode => PARTY_MODE_HIT,
            PartyHit::Copy => PARTY_COPY_HIT,
            PartyHit::Status => PARTY_STATUS,
            PartyHit::Rank => PARTY_RANK_AREA,
            PartyHit::Board => PARTY_CARD2,
            PartyHit::Row(slot) => (
                PARTY_CARD2.0 + 6,
                PARTY_ROW_TOP + crate::numeric::to_i32(slot) * PARTY_ROW_HEIGHT,
                PARTY_CARD2.2 - 12,
                PARTY_ROW_HEIGHT,
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pointer {
    Mouse,
    Laser,
}

impl Renderer {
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
        options: PartyHitOptions,
    ) -> Option<PartyHit> {
        const PARTY_HITS: [PartyHit; 7] = [
            PartyHit::Toggle,
            PartyHit::Older,
            PartyHit::Newer,
            PartyHit::Mode,
            PartyHit::Copy,
            PartyHit::Status,
            PartyHit::Rank,
        ];
        let is_vr = pointer == Pointer::Laser;
        if !is_vr && self.is_in_bounds(PARTY_CLOSE_HIT, point_x, point_y) {
            return Some(PartyHit::Close);
        }
        if let Some(hit) = PARTY_HITS
            .into_iter()
            .filter(|hit| !is_vr || !hit.is_clickable())
            .filter(|hit| options.has_pager || !matches!(hit, PartyHit::Older | PartyHit::Newer))
            .filter(|hit| options.has_mode || *hit != PartyHit::Mode)
            .filter(|hit| options.has_copy || *hit != PartyHit::Copy)
            .find(|hit| self.is_in_bounds(hit.bounds(), point_x, point_y))
        {
            return Some(hit);
        }
        if self.is_in_bounds(PARTY_CARD2, point_x, point_y) {
            for slot in 0..options.row_count.min(PARTY_ROWS) {
                if self.is_in_bounds(PartyHit::Row(slot).bounds(), point_x, point_y) {
                    return Some(PartyHit::Row(slot));
                }
            }
            return Some(PartyHit::Board);
        }
        None
    }
}
