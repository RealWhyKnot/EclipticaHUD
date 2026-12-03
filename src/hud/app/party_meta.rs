use crate::game::names::{boss_name, has_next_phase};
use crate::game::run::{BossFight, Run, base_name};
use crate::game::state::GameState;
use crate::history::{PartyRecord, SavedRow};
use crate::hud::render::{PartyFight, PartyPane};
use crate::relay::proto::Totals;

#[derive(Default, Clone, PartialEq, Eq)]
pub(super) struct FightMeta {
    pub here: usize,
    pub stage_here: usize,
    pub stage: String,
    pub adds: u32,
    pub outcome: u8,
    pub world_version: u32,
    pub session_id: u64,
}

impl FightMeta {
    pub(super) fn from_game(game_state: &GameState) -> Self {
        let last = game_state.runs.last().and_then(|run| run.fights.last());
        FightMeta {
            here: last.map_or(game_state.fight_roster, |fight| fight.fight_roster),
            stage_here: last.map_or(game_state.stage_roster, |fight| fight.stage_roster),
            stage: last
                .map(|fight| fight.stage_name.clone())
                .filter(|stage| !stage.is_empty())
                .unwrap_or_else(|| game_state.stage.clone()),
            adds: group_adds(game_state),
            outcome: last.map_or(0, fight_outcome),
            world_version: last.map_or(game_state.world_version, |fight| fight.world_version),
            session_id: last
                .and_then(|fight| fight.session_id)
                .or(game_state.session_id)
                .unwrap_or(0),
        }
    }

    pub(super) fn refresh(&mut self, game_state: &GameState) {
        let last = game_state.runs.last().and_then(|run| run.fights.last());
        self.adds = group_adds(game_state);
        self.outcome = last.map_or(0, fight_outcome);
        if let Some(session_id) = last
            .and_then(|fight| fight.session_id)
            .or(game_state.session_id)
        {
            self.session_id = session_id;
        }
        let world_version = last.map_or(0, |fight| fight.world_version);
        if world_version != 0 {
            self.world_version = world_version;
        }
    }

    pub(super) fn close(&mut self, game_state: &GameState, fight: &mut PartyFight, started: u64) {
        let last = game_state.runs.last().and_then(|run| run.fights.last());
        if let Some((last, end)) = last.and_then(|closed| {
            closed
                .end_timestamp
                .map(|end_timestamp| (closed, end_timestamp))
        }) {
            fight.secs = end.saturating_sub(started);
            let outcome = fight_outcome(last);
            self.outcome = outcome;
            self.adds = group_adds(game_state);
            if let Some(session_id) = last.session_id {
                self.session_id = session_id;
            }
            fight.is_down = outcome == 1;
        }
        fight.is_live = false;
    }

    pub(super) fn to_record(
        &self,
        pane: &PartyPane,
        at: u64,
        progress: f32,
    ) -> Option<PartyRecord> {
        let fight = pane.fight.as_ref()?;
        let is_shared = pane.rows.iter().any(|row| !row.is_local_player);
        if at == 0 || !is_shared {
            return None;
        }
        Some(PartyRecord {
            at,
            boss: fight.name.clone(),
            progress,
            secs: fight.secs,
            is_down: self.outcome == 1,
            present_count: self.here,
            stage_here: self.stage_here,
            stage: self.stage.clone(),
            adds: self.adds,
            outcome: self.outcome,
            world_version: self.world_version,
            session_id: self.session_id,
            rows: pane
                .rows
                .iter()
                .map(|row| SavedRow {
                    name: row.name.clone(),
                    is_local_player: row.is_local_player,
                    dealt: row.damage,
                    taken: row.taken,
                    boss_strike: row.boss_strike,
                    boss_non_strike: row.boss_non_strike,
                    max_dealt: row.max_dealt,
                    flags: row.flags,
                    class_id: row.class_id,
                })
                .collect(),
        })
    }
}

pub(super) fn fight_outcome(fight: &BossFight) -> u8 {
    if fight.is_lost {
        2
    } else {
        u8::from(fight.kill.is_some() && !has_next_phase(&fight.name))
    }
}

pub(super) fn group_adds(game_state: &GameState) -> u32 {
    game_state.runs.last().map_or(0, Run::last_group_adds)
}

pub(super) fn relay_totals(game_state: &GameState, now: u64) -> Option<Totals> {
    game_state.fight_totals(now)
}

pub(super) fn party_fight(game_state: &GameState, now: u64) -> Option<PartyFight> {
    if game_state.fight_start == 0 {
        return None;
    }
    let last = game_state.runs.last().and_then(|run| run.fights.last());
    let name = game_state
        .boss
        .as_deref()
        .or(last.map(|fight| fight.name.as_str()))?;
    let is_live = game_state.boss.is_some();
    let end = match (is_live, last.and_then(|fight| fight.end_timestamp)) {
        (false, Some(end)) => end,
        _ => now,
    };
    Some(PartyFight {
        name: boss_name(base_name(name)).to_string(),
        secs: end.saturating_sub(game_state.fight_start),
        is_live,
        is_down: !is_live && last.is_some_and(|fight| fight_outcome(fight) == 1),
    })
}
