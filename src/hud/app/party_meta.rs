use crate::game::names::{boss_name, has_next_phase};
use crate::game::run::{BossFight, Run, base_name};
use crate::game::state::{GameState, Summary};
use crate::history::{PartyRecord, SavedRow};
use crate::hud::render::{PartyFight, PartyPane, RunSync};
use crate::relay::party::PartyRow;
use crate::relay::proto::{BOSS_END_FLAGS, FLAG_IS_KILL, Room, Totals};
use crate::relay::{Link, PeerRun, Want};
use std::time::Instant;

const PEER_RUN_SECS: u64 = 600;
const PEER_RUNS: usize = 8;
const SYNC_WAIT_MS: u128 = 30_000;
const SYNCED_MS: u128 = 8_000;

#[derive(Default)]
pub(super) struct PeerSync {
    room: Option<Room>,
    runs: Vec<(u64, Summary)>,
    since: Option<Instant>,
    synced_at: Option<Instant>,
}

impl PeerSync {
    pub(super) fn reset(&mut self) {
        self.room = None;
        self.runs.clear();
        self.since = None;
        self.synced_at = None;
    }

    pub(super) fn catch_up(
        &mut self,
        game_state: &mut GameState,
        want: Option<&Want>,
        runs: &[PeerRun],
        now: u64,
    ) {
        let room = want.map(Want::room);
        if self.room != room {
            self.reset();
            self.room = room;
        }
        let Some(room) = room else {
            return;
        };
        if !game_state.should_load_history() {
            self.since = None;
        } else if self.since.is_none() {
            self.since = Some(Instant::now());
        }
        for run in runs.iter().filter(|run| run.room == room) {
            if let Some(summary) = run.summary(now) {
                if self.runs.len() >= PEER_RUNS {
                    self.runs.remove(0);
                }
                self.runs.push((now, summary));
            }
        }
        let mut has_caught_up = false;
        self.runs.retain(|(at, summary)| {
            now < at + PEER_RUN_SECS
                && match game_state.catch_up(summary) {
                    None => true,
                    Some(applied) => {
                        has_caught_up |= applied;
                        false
                    }
                }
        });
        if has_caught_up {
            self.synced_at = Some(Instant::now());
        }
    }

    pub(super) fn status(
        &self,
        at: Instant,
        link: Link,
        others: usize,
        should_load: bool,
    ) -> RunSync {
        let since = |instant: Option<Instant>| {
            instant.map(|instant| at.saturating_duration_since(instant).as_millis())
        };
        if since(self.synced_at).is_some_and(|milliseconds| milliseconds < SYNCED_MS) {
            return RunSync::Done;
        }
        let is_waiting = self.room.is_some()
            && self.synced_at.is_none()
            && link == Link::Connected
            && others > 0
            && should_load
            && since(self.since).is_some_and(|milliseconds| milliseconds < SYNC_WAIT_MS);
        if is_waiting {
            RunSync::Waiting
        } else {
            RunSync::Idle
        }
    }
}

pub(super) struct PostWipe {
    pub at: u64,
    pub until: Instant,
    pub progress: f32,
    pub fight: PartyFight,
    pub meta: FightMeta,
}

impl PostWipe {
    pub(super) fn from_closed(
        at: u64,
        until: Instant,
        progress: f32,
        fight: Option<&PartyFight>,
        meta: &FightMeta,
    ) -> Option<Self> {
        let closed = fight?;
        (meta.outcome == 2).then(|| PostWipe {
            at,
            until,
            progress,
            fight: closed.clone(),
            meta: meta.clone(),
        })
    }

    pub(super) fn record(&self, rows: &[PartyRow]) -> Option<PartyRecord> {
        let pane = PartyPane {
            fight: Some(self.fight.clone()),
            rows: rows.to_vec(),
            ..PartyPane::default()
        };
        self.meta.to_record(&pane, self.at, self.progress)
    }
}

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
            world_version: fight_world_version(last, game_state),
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
        let world_version = fight_world_version(last, game_state);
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
            let world_version = fight_world_version(Some(last), game_state);
            if world_version != 0 {
                self.world_version = world_version;
            }
            fight.is_down = outcome == 1;
            fight.is_lost = outcome == 2;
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

fn fight_world_version(last: Option<&BossFight>, game_state: &GameState) -> u32 {
    last.map(|fight| fight.world_version)
        .filter(|&version| version != 0)
        .unwrap_or(game_state.world_version)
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

pub(super) fn is_between_phases(game_state: &GameState) -> bool {
    game_state.boss.is_none()
        && game_state
            .live_run()
            .and_then(|run| run.fights.last())
            .is_some_and(|fight| has_next_phase(&fight.name))
}

pub(super) fn is_meaningful_save(previous: Option<&PartyRecord>, next: &PartyRecord) -> bool {
    let Some(saved) = previous else {
        return true;
    };
    if saved.at != next.at {
        return true;
    }
    if saved == next {
        return false;
    }
    if saved.outcome != next.outcome
        || saved.is_down != next.is_down
        || saved.secs != next.secs
        || saved.adds != next.adds
        || saved.world_version != next.world_version
        || saved.session_id != next.session_id
        || saved.rows.len() != next.rows.len()
    {
        return true;
    }
    saved.rows.iter().zip(&next.rows).any(|(old, new)| {
        old.name != new.name
            || old.is_local_player != new.is_local_player
            || old.dealt != new.dealt
            || old.taken != new.taken
            || old.boss_strike != new.boss_strike
            || old.boss_non_strike != new.boss_non_strike
            || old.max_dealt != new.max_dealt
            || old.class_id != new.class_id
            || (new.flags & !old.flags) & (BOSS_END_FLAGS | FLAG_IS_KILL) != 0
    })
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
    let stage = last
        .map(|fight| fight.stage_name.clone())
        .filter(|stage| !stage.is_empty())
        .unwrap_or_else(|| game_state.stage.clone());
    let outcome = last.map_or(0, fight_outcome);
    Some(PartyFight {
        name: boss_name(base_name(name)).to_string(),
        stage,
        secs: end.saturating_sub(game_state.fight_start),
        is_live,
        is_down: !is_live && outcome == 1,
        is_lost: !is_live && outcome == 2,
    })
}

pub(super) fn record_to_pane(
    record: PartyRecord,
    live: &PartyPane,
    page: usize,
    pages: usize,
) -> PartyPane {
    PartyPane {
        is_enabled: live.is_enabled,
        is_ready: live.is_ready,
        link: live.link,
        present_count: record.present_count,
        fight: Some(PartyFight {
            name: record.boss,
            stage: record.stage,
            secs: record.secs,
            is_live: false,
            is_down: record.is_down,
            is_lost: record.outcome == 2,
        }),
        rows: record
            .rows
            .into_iter()
            .map(|row| PartyRow {
                name: row.name,
                is_local_player: row.is_local_player,
                is_live: true,
                damage: row.dealt,
                taken: row.taken,
                life: 0,
                share: None,
                dps: 0,
                boss_strike: row.boss_strike,
                boss_non_strike: row.boss_non_strike,
                max_dealt: row.max_dealt,
                flags: row.flags,
                class_id: row.class_id,
            })
            .collect(),
        saved: Some(record.at),
        page,
        pages,
        mode: live.mode,
    }
}
