use crate::game::run::{base_name, phase_number};
use crate::game::state::{GameState, Mode};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SceneCues {
    pub is_fading_out: bool,
    pub is_ending_fading_out: bool,
    pub boss_intro_elapsed_ms: Option<u32>,
    pub boss_phase_transition_elapsed_ms: Option<u32>,
    pub boss_midfight_transition_elapsed_ms: Option<u32>,
    pub is_boss_death: bool,
    pub boss_subphase: u8,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ending {
    #[default]
    None,
    JimPhaseThree,
    GilgameshPhaseThree,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Scene<'state> {
    pub is_wanted: bool,
    pub mode: Mode,
    pub stage: &'state str,
    pub stage_start_timestamp: u64,
    pub progress: f32,
    pub stage_number: Option<u32>,
    pub boss: Option<&'state str>,
    pub is_pre_boss: bool,
    pub ending: Ending,
    pub cues: SceneCues,
}

fn is_boss_phase_killed(state: &GameState, target_boss: &str, target_phase: u32) -> bool {
    let is_killed_in_last = state.last_kill.as_ref().is_some_and(|kill| {
        kill.timestamp >= state.stage_stats.start_timestamp
            && base_name(&kill.boss) == target_boss
            && phase_number(&kill.boss) == target_phase
    });
    let is_killed_in_fight = state
        .live_run()
        .and_then(|run| run.fights.last())
        .is_some_and(|fight| {
            !fight.is_lost
                && fight
                    .end_timestamp
                    .is_some_and(|end_timestamp| end_timestamp >= state.stage_stats.start_timestamp)
                && base_name(&fight.name) == target_boss
                && phase_number(&fight.name) == target_phase
        });
    is_killed_in_last || is_killed_in_fight
}

impl<'state> Scene<'state> {
    #[cfg(test)]
    pub(crate) fn of(state: &'state GameState, is_wanted: bool) -> Scene<'state> {
        Self::of_at(state, is_wanted, state.last_timestamp())
    }

    #[cfg(test)]
    pub(crate) fn of_at(state: &'state GameState, is_wanted: bool, now: u64) -> Scene<'state> {
        Self::of_at_ms(state, is_wanted, now, now.saturating_mul(1000))
    }

    #[cfg(test)]
    pub(crate) fn of_at_ms(
        state: &'state GameState,
        is_wanted: bool,
        now: u64,
        now_ms: u64,
    ) -> Scene<'state> {
        Self::of_at_live_ms(state, is_wanted, now, now_ms, None)
    }

    pub(crate) fn of_at_live_ms(
        state: &'state GameState,
        is_wanted: bool,
        now: u64,
        now_ms: u64,
        live_cutscene_ms: Option<u32>,
    ) -> Scene<'state> {
        let mode = if state.mode == Mode::Idle && state.fight_start > 0 {
            Mode::Stage
        } else {
            state.mode.clone()
        };
        let boss = state.boss.as_deref().filter(|_| {
            mode == Mode::Stage && state.fight_start >= state.stage_stats.start_timestamp
        });
        let is_post_boss = mode == Mode::Stage && boss.is_none();
        let ending = if is_post_boss && is_boss_phase_killed(state, "JimBringer", 3) {
            Ending::JimPhaseThree
        } else if is_post_boss && is_boss_phase_killed(state, "Gilgamesh", 3) {
            Ending::GilgameshPhaseThree
        } else {
            Ending::None
        };
        let elapsed_since = |since: u64| {
            live_cutscene_ms.unwrap_or_else(|| {
                crate::numeric::to_u32(
                    now_ms
                        .saturating_sub(since.saturating_mul(1000))
                        .min(u64::from(u32::MAX)),
                )
            })
        };
        Scene {
            is_wanted: is_wanted && state.is_in_ecliptica(),
            mode,
            stage: &state.stage,
            stage_start_timestamp: state.stage_stats.start_timestamp,
            progress: state.progress,
            stage_number: state.stage_number,
            boss,
            is_pre_boss: state.is_pre_boss(),
            ending,
            cues: SceneCues {
                is_fading_out: state.is_fading_out_at(now),
                is_ending_fading_out: state.is_ending_fading_out_at(now),
                boss_intro_elapsed_ms: boss
                    .and_then(|_| state.boss_intro_since_at(now))
                    .map(elapsed_since),
                boss_phase_transition_elapsed_ms: boss
                    .and_then(|_| state.boss_phase_transition_since_at(now))
                    .map(elapsed_since),
                boss_midfight_transition_elapsed_ms: boss
                    .and_then(|_| state.midfight_subphase_transition_since_at(now))
                    .map(elapsed_since),
                is_boss_death: boss.is_some() && state.is_boss_death_cutscene_at(now),
                boss_subphase: state.boss_subphase(),
            },
        }
    }
}
