use super::super::Renderer;
use crate::hud::timeline::Filter;

const PARTY_ROW_ATTRS: [&str; 32] = [
    "party-row-0",
    "party-row-1",
    "party-row-2",
    "party-row-3",
    "party-row-4",
    "party-row-5",
    "party-row-6",
    "party-row-7",
    "party-row-8",
    "party-row-9",
    "party-row-10",
    "party-row-11",
    "party-row-12",
    "party-row-13",
    "party-row-14",
    "party-row-15",
    "party-row-16",
    "party-row-17",
    "party-row-18",
    "party-row-19",
    "party-row-20",
    "party-row-21",
    "party-row-22",
    "party-row-23",
    "party-row-24",
    "party-row-25",
    "party-row-26",
    "party-row-27",
    "party-row-28",
    "party-row-29",
    "party-row-30",
    "party-row-31",
];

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
        !matches!(self, Self::Title | Self::Count)
    }

    pub(crate) fn tip(self) -> &'static str {
        match self {
            Self::Title => "Every hit you took and every aggro switch, newest first",
            Self::Count => "Events in this filter; a grey line marks where a boss fight starts",
            Self::Close => "Close the log (Esc)",
            Self::Tab(Filter::All) => "Show hits and aggro switches",
            Self::Tab(Filter::Damage) => "Show only damage you took",
            Self::Tab(Filter::Targets) => "Show only aggro switches",
            Self::Thumb => "Drag to scroll, or use the wheel",
            Self::Track => "Click to jump a page",
        }
    }

    pub(crate) const fn attr_name(self) -> &'static str {
        match self {
            Self::Close => "log-close",
            Self::Tab(Filter::All) => "log-tab-all",
            Self::Tab(Filter::Damage) => "log-tab-damage",
            Self::Tab(Filter::Targets) => "log-tab-targets",
            Self::Thumb => "log-thumb",
            Self::Track => "log-track",
            Self::Title => "log-title",
            Self::Count => "log-count",
        }
    }

    pub(crate) fn from_attr(name: &str) -> Option<Self> {
        match name {
            "log-close" => Some(Self::Close),
            "log-tab-all" => Some(Self::Tab(Filter::All)),
            "log-tab-damage" => Some(Self::Tab(Filter::Damage)),
            "log-tab-targets" => Some(Self::Tab(Filter::Targets)),
            "log-thumb" => Some(Self::Thumb),
            "log-track" => Some(Self::Track),
            "log-title" => Some(Self::Title),
            "log-count" => Some(Self::Count),
            _ => None,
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

impl PartyHit {
    pub(crate) fn is_clickable(self) -> bool {
        matches!(
            self,
            Self::Close | Self::Toggle | Self::Older | Self::Newer | Self::Mode | Self::Copy
        )
    }

    pub(crate) fn tip(self, is_enabled: bool) -> &'static str {
        match self {
            Self::Close => "Close this window (Esc)",
            Self::Toggle if is_enabled => "Stop sharing your boss damage",
            Self::Toggle => "Share your boss damage with others here who turn this on too",
            Self::Older => "Show an earlier shared fight",
            Self::Newer => "Show a later shared fight",
            Self::Mode => "Switch between boss-only and total fight damage",
            Self::Copy => "Copy fight summary for Discord",
            Self::Status => "Connection to the shared damage server",
            Self::Rank => "Your place among the players here who share, by damage this fight",
            Self::Board | Self::Row(_) => {
                "Boss damage, highest first. Amber DEAD can be revived, red DEAD can't"
            }
        }
    }

    pub(crate) fn attr_name(self) -> &'static str {
        match self {
            Self::Close => "party-close",
            Self::Toggle => "party-toggle",
            Self::Older => "party-older",
            Self::Newer => "party-newer",
            Self::Mode => "party-mode",
            Self::Copy => "party-copy",
            Self::Status => "party-status",
            Self::Rank => "party-rank",
            Self::Board => "party-board",
            Self::Row(slot) => PARTY_ROW_ATTRS.get(slot).copied().unwrap_or("party-board"),
        }
    }

    pub(crate) fn from_attr(name: &str) -> Option<Self> {
        match name {
            "party-close" => Some(Self::Close),
            "party-toggle" => Some(Self::Toggle),
            "party-older" => Some(Self::Older),
            "party-newer" => Some(Self::Newer),
            "party-mode" => Some(Self::Mode),
            "party-copy" => Some(Self::Copy),
            "party-status" => Some(Self::Status),
            "party-rank" => Some(Self::Rank),
            "party-board" => Some(Self::Board),
            _ => name
                .strip_prefix("party-row-")
                .and_then(|slot| slot.parse::<usize>().ok())
                .filter(|&slot| slot < PARTY_ROW_ATTRS.len())
                .map(Self::Row),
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
        if let Some(hit) = self
            .engine
            .hit_stack(point_x, point_y)
            .into_iter()
            .filter_map(|name| LogHit::from_attr(&name))
            .find(|hit| thumb.is_some() || !matches!(hit, LogHit::Thumb | LogHit::Track))
        {
            return Some(hit);
        }
        let (offset_y, thumb_height) = thumb?;
        let (track_x, track_y, track_width, track_height) = self
            .engine
            .element_rect_px("hit-log-track")
            .or_else(|| self.engine.element_rect_px("log-track"))?;
        let pad = self.device_pixels(6);
        if point_x >= track_x - pad
            && point_x < track_x + track_width + pad
            && point_y >= track_y
            && point_y < track_y + track_height
        {
            let thumb_top = track_y + self.device_pixels(offset_y);
            let thumb_bottom = thumb_top + self.device_pixels(thumb_height);
            return Some(if point_y >= thumb_top && point_y < thumb_bottom {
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
        let is_vr = pointer == Pointer::Laser;
        self.engine
            .hit_stack(point_x, point_y)
            .into_iter()
            .filter_map(|name| PartyHit::from_attr(&name))
            .find(|&hit| {
                (!is_vr || !hit.is_clickable())
                    && (options.has_pager || !matches!(hit, PartyHit::Older | PartyHit::Newer))
                    && (options.has_mode || hit != PartyHit::Mode)
                    && (options.has_copy || hit != PartyHit::Copy)
                    && match hit {
                        PartyHit::Row(slot) => slot < options.row_count,
                        _ => true,
                    }
            })
    }
}
