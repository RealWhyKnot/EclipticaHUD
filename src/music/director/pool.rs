use super::super::scene::Scene;
use super::super::tracks::{self, StageTier, Track};
use crate::game::state::Mode;
use std::collections::HashMap;

pub(crate) const FADE_IN_MS: u32 = 1000;
pub(crate) const CROSSFADE_MS: u32 = 2000;
pub(crate) const BOSS_PHASE_CROSSFADE_MS: u32 = 900;
pub(crate) const POOL_CROSSFADE_MS: u32 = 2500;
pub(crate) const CUTSCENE_FADE_OUT_MS: u32 = 1500;
pub(crate) const PHASE_CUTSCENE_FADE_OUT_MS: u32 = 900;
pub(crate) const DEATH_CUTSCENE_FADE_MS: u32 = 1800;
pub(crate) const BOSS_DOWN_FADE_MS: u32 = 1500;
pub(crate) const LEAVE_FADE_MS: u32 = 1500;

pub(super) fn transition_fade_ms(
    current: Option<Track>,
    desired: Option<Track>,
    scene: &Scene,
) -> u32 {
    match (current, desired) {
        (None, _) => FADE_IN_MS,
        (Some(_), Some(_)) => CROSSFADE_MS,
        (Some(_), None)
            if scene.is_wanted
                && scene.mode == Mode::Stage
                && !scene.is_pre_boss
                && scene.boss.is_none() =>
        {
            BOSS_DOWN_FADE_MS
        }
        (Some(_), None) => LEAVE_FADE_MS,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cue {
    pub track: Option<Track>,
    pub fade_ms: u32,
    pub follow_up: Option<Track>,
    pub warm: Option<Track>,
}

impl Cue {
    pub(crate) const fn new(track: Track, fade_ms: u32) -> Cue {
        Cue {
            track: Some(track),
            fade_ms,
            follow_up: None,
            warm: None,
        }
    }
}

pub(super) struct DesiredCue {
    pub(super) track: Option<Track>,
    pub(super) follow_up: Option<Track>,
    pub(super) warm: Option<Track>,
    pub(super) fade_override_ms: Option<u32>,
}

impl DesiredCue {
    pub(super) const fn silent(fade_override_ms: Option<u32>) -> DesiredCue {
        DesiredCue {
            track: None,
            follow_up: None,
            warm: None,
            fade_override_ms,
        }
    }

    pub(super) const fn play(track: Option<Track>) -> DesiredCue {
        DesiredCue {
            track,
            follow_up: None,
            warm: None,
            fade_override_ms: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RerollZone {
    Intermission,
    StageTier(StageTier),
    StageCurated(String, StageTier),
}

impl RerollZone {
    pub(super) fn tracks(&self) -> Vec<Track> {
        match self {
            RerollZone::Intermission => tracks::intermission(),
            RerollZone::StageTier(StageTier::Early) => tracks::stage_early(),
            RerollZone::StageTier(StageTier::Middle) => tracks::stage_middle(),
            RerollZone::StageTier(StageTier::Late) => tracks::stage_late(),
            RerollZone::StageCurated(stage_key, tier) => tracks::stage_tracks(stage_key, *tier),
        }
    }

    pub(super) fn len(&self) -> usize {
        self.tracks().len()
    }
}

#[derive(Default)]
pub(super) struct PoolCursors {
    intermission: usize,
    early: Option<usize>,
    middle: Option<usize>,
    late: Option<usize>,
    curated: HashMap<(String, StageTier), usize>,
}

impl PoolCursors {
    pub(super) fn cursor(&self, zone: &RerollZone) -> usize {
        let len = zone.len();
        if len == 0 {
            return 0;
        }
        match zone {
            RerollZone::Intermission => self.intermission % len,
            RerollZone::StageTier(StageTier::Early) => self.early.unwrap_or(0) % len,
            RerollZone::StageTier(StageTier::Middle) => self.middle.unwrap_or(0) % len,
            RerollZone::StageTier(StageTier::Late) => self.late.unwrap_or(0) % len,
            RerollZone::StageCurated(stage_key, tier) => {
                self.curated
                    .get(&(stage_key.clone(), *tier))
                    .copied()
                    .unwrap_or(0)
                    % len
            }
        }
    }

    pub(super) fn set_cursor(&mut self, zone: &RerollZone, next_index: usize) {
        let len = zone.len();
        if len == 0 {
            return;
        }
        let wrapped = next_index % len;
        match zone {
            RerollZone::Intermission => self.intermission = wrapped,
            RerollZone::StageTier(StageTier::Early) => self.early = Some(wrapped),
            RerollZone::StageTier(StageTier::Middle) => self.middle = Some(wrapped),
            RerollZone::StageTier(StageTier::Late) => self.late = Some(wrapped),
            RerollZone::StageCurated(stage_key, tier) => {
                self.curated.insert((stage_key.clone(), *tier), wrapped);
            }
        }
    }

    pub(super) fn reset_curated(&mut self, stage_key: &str, tier: StageTier) {
        self.curated.insert((stage_key.to_string(), tier), 0);
    }

    pub(super) fn next_intermission(&mut self) -> Track {
        let pool = tracks::intermission();
        let chosen = pool[self.intermission % pool.len()];
        self.intermission = self.intermission.wrapping_add(1);
        chosen
    }

    pub(super) fn pick_tier(&mut self, tier: StageTier, seed: u64) -> Track {
        let pool = RerollZone::StageTier(tier).tracks();
        match tier {
            StageTier::Early => pick_from_pool(&mut self.early, &pool, seed),
            StageTier::Middle => pick_from_pool(&mut self.middle, &pool, seed),
            StageTier::Late => pick_from_pool(&mut self.late, &pool, seed),
        }
    }

    pub(super) fn pick_curated(&mut self, stage_key: &str, tier: StageTier) -> Option<Track> {
        let pool = tracks::stage_tracks(stage_key, tier);
        if pool.is_empty() {
            return None;
        }
        let slot = self
            .curated
            .entry((stage_key.to_string(), tier))
            .or_insert(0);
        let index = *slot % pool.len();
        *slot = (index + 1) % pool.len();
        Some(pool[index])
    }

    pub(super) fn next_follow_up(
        &self,
        zone: &RerollZone,
        current: Track,
        failed: &[Track],
    ) -> Option<Track> {
        let pool = zone.tracks();
        let start = self.cursor(zone);
        for offset in 0..pool.len() {
            let candidate = pool[(start + offset) % pool.len()];
            if candidate != current && !failed.contains(&candidate) {
                return Some(candidate);
            }
        }
        None
    }
}

pub(super) fn normalize_stage(stage: &str) -> String {
    stage
        .strip_prefix("Stage_")
        .unwrap_or(stage)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

pub(super) fn phase_tier(progress: f32) -> StageTier {
    if progress < 0.33 {
        StageTier::Early
    } else if progress < 0.67 {
        StageTier::Middle
    } else {
        StageTier::Late
    }
}

pub(super) fn tier_for(progress: f32, stage_number: Option<u32>) -> StageTier {
    if let Some(number) = stage_number {
        match number {
            0..=4 => StageTier::Early,
            5..=8 => StageTier::Middle,
            _ => StageTier::Late,
        }
    } else {
        phase_tier(progress)
    }
}

pub(super) fn pick_from_pool(cursor: &mut Option<usize>, pool: &[Track], seed: u64) -> Track {
    let index = cursor.map_or_else(
        || crate::numeric::to_usize(seed % crate::numeric::to_u64(pool.len())),
        |saved| saved % pool.len(),
    );
    *cursor = Some((index + 1) % pool.len());
    pool[index]
}

pub(super) fn cutscene_cue(
    boss_track: Option<Track>,
    cutscene_ms: Option<u32>,
    elapsed_ms: u32,
    min_hold_ms: u32,
    fade_out_ms: u32,
    default_fade_in_ms: u32,
) -> DesiredCue {
    if let Some(track) = boss_track
        && super::super::timing::should_pre_cue(
            cutscene_ms,
            elapsed_ms,
            track.lead_in_ms,
            min_hold_ms,
        )
    {
        DesiredCue {
            track: Some(track),
            follow_up: None,
            warm: None,
            fade_override_ms: Some(track.effective_fade_in_ms(default_fade_in_ms)),
        }
    } else {
        DesiredCue {
            track: None,
            follow_up: None,
            warm: boss_track,
            fade_override_ms: Some(fade_out_ms),
        }
    }
}

pub(crate) enum PoolUpdate {
    None,
    Cue(Cue),
    FollowUp(Track, Option<Track>),
}
