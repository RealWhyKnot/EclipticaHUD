use super::{
    BOSS_INTRO_LOCKED_TIMEOUT_SECS, BOSS_INTRO_RELEASE_GRACE_SECS,
    BOSS_INTRO_UNLOCKED_TIMEOUT_SECS, BOSS_PHASE_TRANSITION_UNLOCKED_TIMEOUT_SECS, BossCutscene,
    GameState, IntroLock, Mode, PENDING_INTRO_FADE_WINDOW_SECS, SessionOrigin, WorldMetaTiming,
};
use crate::game::names::{
    class_id, clean_boss_name, has_next_phase, midfight_subphase_min_immobile_secs, summon_number,
};
use crate::game::run::{Run, RunEnd, TargetEntry};
use crate::relay::proto::{
    BOSS_END_FLAGS, FLAG_HAS_BOSS_TOTALS, FLAG_IS_KILL, FLAG_IS_LOST, FLAG_SPECTATING, Totals,
};

const LOG_LIMIT: usize = 500;
pub(super) const ROSTER_LIMIT: usize = 128;

impl GameState {
    pub(super) fn on_player_joined(&mut self, name: String, user_id: String) {
        if self.player_joined(name, user_id) {
            if self.boss.is_some() {
                if let Some(fight) = self.open_fight() {
                    fight.joins_during = fight.joins_during.saturating_add(1);
                }
            } else if self.is_pre_boss() {
                self.stage_stats.joins_during = self.stage_stats.joins_during.saturating_add(1);
            }
        }
    }

    pub(super) fn on_player_left(&mut self, user_id: &str) {
        if let Some(index) = self
            .roster
            .iter()
            .position(|(member_id, _)| member_id == user_id)
        {
            self.roster.remove(index);
            self.roster_sequence += 1;
            if self.boss.is_some() {
                if let Some(fight) = self.open_fight() {
                    fight.leaves_during = fight.leaves_during.saturating_add(1);
                }
            } else if self.is_pre_boss() {
                self.stage_stats.leaves_during = self.stage_stats.leaves_during.saturating_add(1);
            }
        }
    }

    pub(super) fn on_world_meta(&mut self, version: u32, updated_at: String, label: String) {
        if version != 0 {
            self.last_ecliptica_meta = Some(crate::game::world_meta::WorldMeta {
                version,
                updated_at: updated_at.clone(),
                label: label.clone(),
            });
        }
        self.world_version = version;
        self.world_updated = updated_at;
        self.world_label = label;
        self.world_meta_timing = if self.is_in_ecliptica() {
            WorldMetaTiming::Settled
        } else {
            WorldMetaTiming::Incoming
        };
        if let Some(run) = self
            .runs
            .last_mut()
            .filter(|run| run.end_timestamp.is_none())
        {
            run.world_version = version;
            if let Some(fight) = run
                .fights
                .last_mut()
                .filter(|fight| fight.end_timestamp.is_none())
            {
                fight.world_version = version;
            }
        }
    }

    pub(crate) fn last_world_meta(&self) -> Option<&crate::game::world_meta::WorldMeta> {
        self.last_ecliptica_meta.as_ref()
    }

    pub(super) fn restore_ecliptica_meta(&mut self) {
        if self.world_version != 0 {
            return;
        }
        let Some(meta) = self.last_ecliptica_meta.clone() else {
            return;
        };
        self.world_version = meta.version;
        self.world_updated = meta.updated_at;
        self.world_label = meta.label;
        if let Some(run) = self
            .runs
            .last_mut()
            .filter(|run| run.end_timestamp.is_none())
        {
            if run.world_version == 0 {
                run.world_version = meta.version;
            }
            if let Some(fight) = run
                .fights
                .last_mut()
                .filter(|fight| fight.end_timestamp.is_none() && fight.world_version == 0)
            {
                fight.world_version = meta.version;
            }
        }
    }

    pub(super) fn world_line_session(&mut self, text: &str) {
        if let Some(rest) = text
            .strip_prefix("ECLIPTICA MASTER Setting SESSION ID to ")
            .or_else(|| text.strip_prefix("ECLIPTICA loaded SESSION ID "))
        {
            if let Ok(parsed) = rest.trim().parse::<u64>() {
                self.set_session_id(parsed);
            }
        } else if text.starts_with("ECLIPTICA successfully loaded SESSION data") {
            self.set_rejoin();
        }
    }

    pub(super) fn set_session_id(&mut self, id: u64) {
        self.session_id = Some(id);
        if let Some(run) = self
            .runs
            .last_mut()
            .filter(|run| run.end_timestamp.is_none())
        {
            run.session_id = Some(id);
            if let Some(fight) = run
                .fights
                .last_mut()
                .filter(|fight| fight.end_timestamp.is_none())
            {
                fight.session_id = Some(id);
            }
        }
    }

    fn set_rejoin(&mut self) {
        self.session_origin = SessionOrigin::Rejoin;
        if let Some(run) = self
            .runs
            .last_mut()
            .filter(|run| run.end_timestamp.is_none())
        {
            run.was_rejoin = true;
            if let Some(fight) = run
                .fights
                .last_mut()
                .filter(|fight| fight.end_timestamp.is_none())
            {
                fight.join.was_rejoin = true;
            }
        }
    }

    pub(super) fn ownership(&mut self, timestamp: u64, object: String, player: String) {
        if let Some(number) = summon_number(&object) {
            if self.summons.owned(timestamp, number) {
                self.drop_summons();
            }
        } else {
            self.stage_active_owners.insert(player.clone());
            if self.boss.is_some() {
                let count = self.stage_active_owners.len();
                if let Some(fight) = self.open_fight() {
                    fight.active_owners = count;
                }
            }
        }
        if !self.bosses.contains(&object) {
            return;
        }
        self.target = Some(player.clone());
        self.target_since = timestamp;
        self.targets_total += 1;
        self.history.push_back(TargetEntry {
            timestamp,
            sequence: self.sequence,
            player,
            boss: object,
        });
        if self.history.len() > LOG_LIMIT {
            self.history.pop_front();
        }
    }

    fn player_joined(&mut self, name: String, user_id: String) -> bool {
        let is_full = self.roster.len() >= ROSTER_LIMIT;
        match self
            .roster
            .iter_mut()
            .find(|(member_id, _)| *member_id == user_id)
        {
            Some((_, known)) if *known == name => false,
            Some((_, known)) => {
                *known = name;
                self.roster_sequence += 1;
                false
            }
            None if is_full => false,
            None => {
                self.roster.push((user_id, name));
                self.roster_sequence += 1;
                true
            }
        }
    }

    pub(super) fn clear_roster(&mut self) {
        if !self.roster.is_empty() {
            self.roster.clear();
            self.roster_sequence += 1;
        }
    }

    pub(super) fn leave_world(&mut self, timestamp: u64) {
        self.clear_roster();
        self.end_run(timestamp, RunEnd::Left);
        self.pending_end_totals = None;
        self.seen.has_pool_reset = false;
        self.mode = Mode::Idle;
        self.location = None;
        self.world = None;
        if std::mem::take(&mut self.world_meta_timing) != WorldMetaTiming::Incoming {
            self.world_version = 0;
            self.world_updated.clear();
            self.world_label.clear();
        }
        self.music_cues.is_immobile = false;
        self.music_cues.player_dead_at = None;
    }

    pub(crate) fn log_rotated(&mut self) {
        self.pending_world_meta = None;
        self.world_meta_timing = WorldMetaTiming::Settled;
        self.leave_world(self.last_timestamp);
        self.summons = super::summons::Summons::default();
        self.has_changed = true;
    }

    pub(crate) fn fight_totals(&self, now: u64) -> Option<Totals> {
        let (dealt, taken) = self.relay_damage()?;
        let last_run = self.runs.last();
        let last = last_run.and_then(|run| run.fights.last());
        let kill_totals = last_run.and_then(Run::last_group_kill);
        let (boss_strike, boss_non_strike) = kill_totals.unwrap_or((0, 0));
        let is_lost = last.is_some_and(|fight| fight.is_lost);
        let is_kill = last.is_some_and(|fight| {
            (fight.kill.is_some()
                || (fight.end_timestamp.is_some()
                    && self.pending_kill.as_ref().is_some_and(|pending| {
                        pending.boss == fight.name && pending.timestamp >= fight.start_timestamp
                    })))
                && !fight.is_lost
                && !has_next_phase(&fight.name)
        });
        let mut flags = 0u8;
        if kill_totals.is_some() {
            flags |= FLAG_HAS_BOSS_TOTALS;
        }
        if is_kill {
            flags |= FLAG_IS_KILL;
        }
        if is_lost {
            flags |= FLAG_IS_LOST;
        }
        if self.is_spectating {
            flags |= FLAG_SPECTATING;
        }
        let max_dealt = last_run
            .map_or(self.fight_max_dealt, Run::last_group_max_dealt)
            .max(self.fight_max_dealt);
        Some(Totals {
            dealt,
            taken,
            life: self.life(now).wire(),
            boss_strike,
            boss_non_strike,
            max_dealt,
            flags,
            class_id: class_id(&self.class),
        })
    }

    pub(super) fn save_pending_end_totals(&mut self, timestamp: u64) {
        if let Some(totals) = self.fight_totals(timestamp)
            && totals.flags & (BOSS_END_FLAGS | FLAG_IS_KILL) != 0
        {
            self.pending_end_totals = Some(totals);
        }
    }

    pub(crate) fn take_pending_end_totals(&mut self) -> Option<Totals> {
        self.pending_end_totals.take()
    }

    pub(super) fn on_player_dead(&mut self, timestamp: u64) {
        self.music_cues.player_dead_at = Some(timestamp);
        self.music_cues.midfight_immobile_since = None;
    }

    pub(super) fn immobile(&mut self, timestamp: u64, is_immobile: bool) {
        self.music_cues.is_immobile = is_immobile;
        if !is_immobile {
            self.music_cues.player_dead_at = None;
        }
        match self.music_cues.boss_cutscene {
            BossCutscene::Intro { since, lock } => {
                self.music_cues.boss_cutscene = next_intro_lock(
                    since,
                    lock,
                    timestamp,
                    is_immobile,
                    BOSS_INTRO_UNLOCKED_TIMEOUT_SECS,
                )
                .map_or(BossCutscene::None, |next_lock| BossCutscene::Intro {
                    since,
                    lock: next_lock,
                });
            }
            BossCutscene::PhaseTransition { since, lock } => {
                self.music_cues.boss_cutscene = next_intro_lock(
                    since,
                    lock,
                    timestamp,
                    is_immobile,
                    BOSS_PHASE_TRANSITION_UNLOCKED_TIMEOUT_SECS,
                )
                .map_or(BossCutscene::None, |next_lock| {
                    BossCutscene::PhaseTransition {
                        since,
                        lock: next_lock,
                    }
                });
            }
            BossCutscene::Death { since, is_locked } => {
                if is_immobile && !is_locked {
                    self.music_cues.boss_cutscene = BossCutscene::Death {
                        since,
                        is_locked: true,
                    };
                }
            }
            BossCutscene::None => {}
        }
        if self.music_cues.boss_cutscene == BossCutscene::None
            && self.music_cues.boss_subphase == 0
            && self
                .boss
                .as_deref()
                .is_some_and(crate::game::names::has_subphase_track)
        {
            if is_immobile {
                let is_recent_death = self
                    .music_cues
                    .player_dead_at
                    .is_some_and(|dead_at| timestamp <= dead_at.saturating_add(2));
                if !is_recent_death {
                    self.music_cues
                        .midfight_immobile_since
                        .get_or_insert(timestamp);
                }
            } else if let Some(since) = self.music_cues.midfight_immobile_since.take()
                && let Some(min_secs) = self
                    .boss
                    .as_deref()
                    .and_then(midfight_subphase_min_immobile_secs)
                && timestamp.saturating_sub(since) >= min_secs
            {
                self.music_cues.boss_subphase = 1;
            }
        }
    }

    fn start_boss_death(&mut self, timestamp: u64, is_locked: bool) {
        let already_locked = matches!(
            self.music_cues.boss_cutscene,
            BossCutscene::Death {
                is_locked: true,
                ..
            }
        );
        self.music_cues.boss_cutscene = BossCutscene::Death {
            since: timestamp,
            is_locked: is_locked || already_locked,
        };
        self.music_cues.midfight_immobile_since = None;
    }

    fn is_trailing_phase_death_fade(&self, timestamp: u64, channel: u8) -> bool {
        let Some(fight) = self
            .live_run()
            .and_then(|run| run.fights.last())
            .filter(|fight| fight.end_timestamp.is_none())
        else {
            return false;
        };
        if fight.damage > 0 || fight.taken > 0 {
            return false;
        }
        match channel {
            6 => timestamp <= fight.start_timestamp.saturating_add(2),
            1 | 2 => {
                crate::game::run::phase_number(&fight.name) > 1
                    && timestamp == fight.start_timestamp
            }
            _ => false,
        }
    }

    pub(super) fn music_fade(&mut self, timestamp: u64, channel: u8) {
        match channel {
            0 if self.boss.is_some() => {
                if !matches!(self.music_cues.boss_cutscene, BossCutscene::Death { .. }) {
                    let anchored_since = self
                        .music_cues
                        .midfight_immobile_since
                        .filter(|&since| {
                            self.music_cues.is_immobile && timestamp.saturating_sub(since) <= 3
                        })
                        .unwrap_or(timestamp);
                    self.music_cues.boss_cutscene = BossCutscene::PhaseTransition {
                        since: anchored_since,
                        lock: if self.music_cues.is_immobile {
                            IntroLock::Confirmed
                        } else {
                            IntroLock::Pending
                        },
                    };
                    self.music_cues.midfight_immobile_since = None;
                    self.music_cues.boss_subphase =
                        self.music_cues.boss_subphase.saturating_add(1).min(1);
                }
            }
            6 if self.is_pre_boss() => self.music_cues.fading_out_since = Some(timestamp),
            1 | 2 | 6 if self.boss.is_some() => {
                if !self.is_trailing_phase_death_fade(timestamp, channel) {
                    self.start_boss_death(timestamp, self.music_cues.is_immobile);
                }
            }
            2 if self.boss.is_none() => {
                self.music_cues.pending_intro_fade_since = Some(timestamp);
            }
            4 if self.boss.is_some()
                && matches!(self.music_cues.boss_cutscene, BossCutscene::Death { .. }) =>
            {
                self.start_boss_death(timestamp, true);
            }
            5 if self.boss.is_none() => {
                self.music_cues.ending_fading_out_since = Some(timestamp);
            }
            3 | 7 => {
                self.music_cues.pending_intro_fade_since = Some(timestamp);
                if self.boss.is_some() {
                    match self.music_cues.boss_cutscene {
                        BossCutscene::Death { .. } => {}
                        BossCutscene::Intro {
                            since,
                            lock: IntroLock::Inherited,
                        } if self.is_boss_intro_at(timestamp) && self.music_cues.is_immobile => {
                            self.music_cues.boss_cutscene = BossCutscene::Intro {
                                since,
                                lock: IntroLock::Confirmed,
                            };
                        }
                        BossCutscene::Intro {
                            since,
                            lock: IntroLock::Confirmed,
                        } if self.is_boss_intro_at(timestamp) => {
                            if channel == 7 && timestamp <= since.saturating_add(1) {
                                self.music_cues.boss_cutscene = BossCutscene::Intro {
                                    since: timestamp,
                                    lock: IntroLock::Confirmed,
                                };
                            }
                        }
                        BossCutscene::None
                        | BossCutscene::Intro { .. }
                        | BossCutscene::PhaseTransition { .. } => {
                            self.music_cues.boss_cutscene = BossCutscene::Intro {
                                since: timestamp,
                                lock: if self.music_cues.is_immobile {
                                    IntroLock::Confirmed
                                } else {
                                    IntroLock::Pending
                                },
                            };
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn start_boss_cutscene(&mut self, timestamp: u64, boss_name: &str) {
        let has_pending_intro_fade = self
            .music_cues
            .pending_intro_fade_since
            .is_some_and(|since| timestamp <= since.saturating_add(PENDING_INTRO_FADE_WINDOW_SECS));
        let has_phase_transition = self.boss_phase_transition_since_at(timestamp).is_some();
        let has_phase_death = matches!(
            self.music_cues.boss_cutscene,
            BossCutscene::Death { since, .. } if timestamp <= since.saturating_add(2)
        );
        let is_gilgamesh_entry = self.stage.eq_ignore_ascii_case("Gilgamesh")
            && clean_boss_name(boss_name) == "Gilgamesh";
        let has_intro_cue = self.is_fading_out_at(timestamp)
            || has_pending_intro_fade
            || has_phase_transition
            || has_phase_death
            || is_gilgamesh_entry
            || self.music_cues.is_immobile;
        self.music_cues.fading_out_since = None;
        self.music_cues.ending_fading_out_since = None;
        self.music_cues.pending_intro_fade_since = None;
        self.music_cues.midfight_immobile_since = None;
        self.music_cues.player_dead_at = None;
        self.music_cues.boss_subphase = 0;
        self.music_cues.boss_cutscene = if has_intro_cue {
            BossCutscene::Intro {
                since: timestamp,
                lock: if self.music_cues.is_immobile {
                    IntroLock::Inherited
                } else {
                    IntroLock::Pending
                },
            }
        } else {
            BossCutscene::None
        };
    }

    pub(super) fn clear_boss_intro(&mut self, timestamp: u64) {
        self.music_cues.fading_out_since = None;
        self.music_cues.player_dead_at = None;
        match self.music_cues.boss_cutscene {
            BossCutscene::Intro { since, lock } | BossCutscene::PhaseTransition { since, lock } => {
                let is_carryover = (lock.is_locked()
                    && self.music_cues.is_immobile
                    && timestamp <= since.saturating_add(1))
                    || (lock == IntroLock::Pending && timestamp == since);
                if !is_carryover {
                    self.music_cues.boss_cutscene = BossCutscene::None;
                }
            }
            BossCutscene::None | BossCutscene::Death { .. } => {}
        }
    }

    pub(super) fn reset_music_cues(&mut self) {
        self.music_cues.fading_out_since = None;
        self.music_cues.ending_fading_out_since = None;
        self.music_cues.pending_intro_fade_since = None;
        self.music_cues.midfight_immobile_since = None;
        self.music_cues.player_dead_at = None;
        self.music_cues.boss_subphase = 0;
        self.music_cues.boss_cutscene = BossCutscene::None;
    }
}

fn next_intro_lock(
    since: u64,
    lock: IntroLock,
    timestamp: u64,
    is_immobile: bool,
    unlocked_timeout: u64,
) -> Option<IntroLock> {
    if is_immobile {
        let timeout = if lock.is_locked() {
            BOSS_INTRO_LOCKED_TIMEOUT_SECS
        } else {
            unlocked_timeout
        };
        (timestamp <= since.saturating_add(timeout)).then_some(IntroLock::Confirmed)
    } else if timestamp > since.saturating_add(BOSS_INTRO_RELEASE_GRACE_SECS)
        || (lock == IntroLock::Confirmed && timestamp > since)
    {
        None
    } else if lock.is_locked() {
        Some(IntroLock::Pending)
    } else {
        Some(lock)
    }
}
