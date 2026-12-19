use super::super::tracks::Track;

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
pub(super) enum Tier {
    Early,
    Middle,
    Late,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RerollZone {
    Intermission,
    Stage(Tier),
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

pub(super) fn tier_for(progress: f32, stage_number: Option<u32>) -> Tier {
    if let Some(number) = stage_number {
        match number {
            0..=4 => Tier::Early,
            5..=8 => Tier::Middle,
            _ => Tier::Late,
        }
    } else if progress < 0.33 {
        Tier::Early
    } else if progress < 0.67 {
        Tier::Middle
    } else {
        Tier::Late
    }
}

pub(super) fn pick_from_pool(cursor: &mut Option<usize>, pool: &[Track], seed: u64) -> Track {
    let index = cursor
        .unwrap_or_else(|| crate::numeric::to_usize(seed % crate::numeric::to_u64(pool.len())));
    *cursor = Some((index + 1) % pool.len());
    pool[index]
}

pub(crate) enum PoolUpdate {
    None,
    Cue(Cue),
    FollowUp(Track, Track),
}
