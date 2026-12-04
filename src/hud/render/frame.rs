use super::Control;
use super::hit::{Hit, LogHit, PartyHit};
use crate::discord::Link;
use crate::hud::flags::{Flag, Flags};
use crate::hud::timeline::Filter;
use crate::relay::party::PartyRow;
use crate::update::Badge;
use crate::vr::VrStatus;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum RunSync {
    #[default]
    Idle,
    Waiting,
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Environment {
    NoVrchat,
    NotInWorld,
    InWorld,
}

pub(crate) struct Frame {
    pub flags: Flags,
    pub now: u64,
    pub environment: Environment,
    pub pages: usize,
    pub view_page: usize,
    pub scale: f32,
    pub scale_max: f32,
    pub alpha: u8,
    pub sound_volume: u8,
    pub music_volume: u8,
    pub window: u64,
    pub flash_progress: f32,
    pub taken_flash_progress: f32,
    pub warning_progress: f32,
    pub dead_pulse: f32,
    pub hover: Option<Hit>,
    pub pressed: Option<Hit>,
    pub tip: Option<Hit>,
    pub vr: VrStatus,
    pub progress_shown: f32,
    pub dps_shown: f32,
    pub fight_dps_shown: f32,
    pub taken_shown: f32,
    pub taken_rate_shown: f32,
    pub update: Badge,
    pub discord: Link,
    pub board_status: u8,
    pub board_delete: u8,
    pub view_run: Option<usize>,
    pub view_group: Option<usize>,
    pub group_pages: usize,
    pub split_top: usize,
    pub sync: RunSync,
    pub music_track: Option<&'static str>,
}

impl Frame {
    pub(super) fn is_live(&self) -> bool {
        !self.flags.has(Flag::RunSelected) && !self.flags.has(Flag::GroupSelected)
    }

    pub(super) fn is_hovered(&self, hit: Hit) -> bool {
        self.hover == Some(hit)
    }

    pub(super) fn is_pressed(&self, hit: Hit) -> bool {
        self.pressed == Some(hit)
    }

    pub(super) fn control(&self, hit: Hit) -> Control {
        Control::rest(self.is_hovered(hit)).held(self.is_pressed(hit))
    }

    pub(super) fn is_empty(&self) -> bool {
        self.is_live() && (self.environment != Environment::InWorld || self.view_run.is_none())
    }
}

pub(crate) struct LogView {
    pub scroll: f32,
    pub filter: Filter,
    pub hover: Option<LogHit>,
    pub is_dragging: bool,
    pub thumb_progress: f32,
    pub slide: f32,
    pub tip: Option<LogHit>,
    pub thumb: Option<(i32, i32)>,
}

#[derive(Default, Clone, PartialEq, Eq, Debug)]
pub(crate) struct PartyFight {
    pub name: String,
    pub secs: u64,
    pub is_live: bool,
    pub is_down: bool,
}

#[derive(Default, Clone, PartialEq, Eq, Debug)]
pub(crate) struct PartyPane {
    pub is_enabled: bool,
    pub is_ready: bool,
    pub link: crate::relay::Link,
    pub present_count: usize,
    pub fight: Option<PartyFight>,
    pub rows: Vec<PartyRow>,
    pub saved: Option<u64>,
    pub page: usize,
    pub pages: usize,
}

impl PartyPane {
    pub(crate) fn local_player_index(&self) -> Option<usize> {
        self.rows.iter().position(|row| row.is_local_player)
    }
}

pub(crate) struct PartyView<'pane> {
    pub pane: &'pane PartyPane,
    pub hover: Option<PartyHit>,
    pub pressed: Option<PartyHit>,
    pub tip: Option<PartyHit>,
    pub is_vr: bool,
}

impl PartyView<'_> {
    pub(super) fn control(&self, hit: PartyHit, is_on: bool) -> Control {
        Control::rest(self.hover == Some(hit))
            .lit(is_on)
            .held(self.pressed == Some(hit))
    }

    pub(super) fn control_if(&self, hit: PartyHit, is_enabled: bool) -> Control {
        Control::rest(self.hover == Some(hit))
            .held(self.pressed == Some(hit))
            .usable(is_enabled)
    }
}
