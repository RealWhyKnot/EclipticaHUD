use super::super::tracks::{self, StageId, StageTier, Track};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RerollZone {
    Intermission,
    StageTier(StageTier),
    StageCurated(StageId, StageTier),
}

impl RerollZone {
    pub(super) fn tracks(self) -> &'static [Track] {
        match self {
            RerollZone::Intermission => tracks::INTERMISSION,
            RerollZone::StageTier(StageTier::Early) => tracks::STAGE_EARLY,
            RerollZone::StageTier(StageTier::Middle) => tracks::STAGE_MIDDLE,
            RerollZone::StageTier(StageTier::Late) => tracks::STAGE_LATE,
            RerollZone::StageCurated(stage_id, tier) => stage_id.tracks_for(tier),
        }
    }

    pub(super) fn len(self) -> usize {
        self.tracks().len()
    }
}

pub(super) struct PoolCursors {
    intermission: usize,
    early: Option<usize>,
    middle: Option<usize>,
    late: Option<usize>,
    curated: [[usize; StageTier::COUNT]; StageId::COUNT],
}

impl Default for PoolCursors {
    fn default() -> PoolCursors {
        PoolCursors {
            intermission: 0,
            early: None,
            middle: None,
            late: None,
            curated: [[0; StageTier::COUNT]; StageId::COUNT],
        }
    }
}

impl PoolCursors {
    pub(super) fn cursor(&self, zone: RerollZone) -> usize {
        let len = zone.len();
        match zone {
            RerollZone::Intermission => self.intermission % len,
            RerollZone::StageTier(StageTier::Early) => self.early.unwrap_or(0) % len,
            RerollZone::StageTier(StageTier::Middle) => self.middle.unwrap_or(0) % len,
            RerollZone::StageTier(StageTier::Late) => self.late.unwrap_or(0) % len,
            RerollZone::StageCurated(stage_id, tier) => {
                self.curated[stage_id.index()][tier.index()] % len
            }
        }
    }

    pub(super) fn set_cursor(&mut self, zone: RerollZone, next_index: usize) {
        let wrapped = next_index % zone.len();
        match zone {
            RerollZone::Intermission => self.intermission = wrapped,
            RerollZone::StageTier(StageTier::Early) => self.early = Some(wrapped),
            RerollZone::StageTier(StageTier::Middle) => self.middle = Some(wrapped),
            RerollZone::StageTier(StageTier::Late) => self.late = Some(wrapped),
            RerollZone::StageCurated(stage_id, tier) => {
                self.curated[stage_id.index()][tier.index()] = wrapped;
            }
        }
    }

    pub(super) fn reset_curated(&mut self, stage_id: StageId, tier: StageTier) {
        self.curated[stage_id.index()][tier.index()] = 0;
    }

    pub(super) fn next_intermission(&mut self) -> Track {
        let chosen = tracks::INTERMISSION[self.intermission % tracks::INTERMISSION.len()];
        self.intermission = self.intermission.wrapping_add(1);
        chosen
    }

    pub(super) fn pick_tier(&mut self, tier: StageTier, seed: u64) -> Track {
        let pool = RerollZone::StageTier(tier).tracks();
        match tier {
            StageTier::Early => pick_from_pool(&mut self.early, pool, seed),
            StageTier::Middle => pick_from_pool(&mut self.middle, pool, seed),
            StageTier::Late => pick_from_pool(&mut self.late, pool, seed),
        }
    }

    pub(super) fn pick_curated(
        &mut self,
        stage_id: StageId,
        tier: StageTier,
        avoid: Option<Track>,
    ) -> Track {
        let pool = stage_id.tracks_for(tier);
        let slot = &mut self.curated[stage_id.index()][tier.index()];
        let mut index = *slot % pool.len();
        if pool.len() > 1 && avoid == Some(pool[index]) {
            index = (index + 1) % pool.len();
        }
        *slot = (index + 1) % pool.len();
        pool[index]
    }

    pub(super) fn next_follow_up(
        &self,
        zone: RerollZone,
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

fn pick_from_pool(cursor: &mut Option<usize>, pool: &[Track], seed: u64) -> Track {
    let index = cursor
        .unwrap_or_else(|| crate::numeric::to_usize(seed % crate::numeric::to_u64(pool.len())));
    *cursor = Some((index + 1) % pool.len());
    pool[index]
}

pub(crate) enum PoolUpdate {
    None,
    Cue(Cue),
    FollowUp(Track, Option<Track>),
}
