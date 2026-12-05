use super::{
    BOSS_INTRO_RELEASE_GRACE_SECS, BossCutscene, GameState, IntroLock, Mode, SessionOrigin,
    WorldMetaTiming,
};
use crate::game::names::{class_id, has_next_phase};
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
        if object.starts_with("EnemyController")
            || self.bosses.contains(&object)
            || self.enemy_names.contains(&object)
        {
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
    }

    pub(crate) fn log_rotated(&mut self) {
        self.pending_world_meta = None;
        self.world_meta_timing = WorldMetaTiming::Settled;
        self.leave_world(self.last_timestamp);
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
            (fight.end_timestamp.is_some() || fight.kill.is_some())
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

    pub(super) fn immobile(&mut self, timestamp: u64, is_immobile: bool) {
        self.music_cues.is_immobile = is_immobile;
        if let BossCutscene::Intro { since, lock } = self.music_cues.boss_cutscene {
            if is_immobile {
                self.music_cues.boss_cutscene = if self.is_boss_intro_at(timestamp) {
                    BossCutscene::Intro {
                        since,
                        lock: IntroLock::Confirmed,
                    }
                } else {
                    BossCutscene::None
                };
            } else if lock == IntroLock::Confirmed
                || timestamp > since.saturating_add(BOSS_INTRO_RELEASE_GRACE_SECS)
            {
                self.music_cues.boss_cutscene = BossCutscene::None;
            } else if lock == IntroLock::Inherited {
                self.music_cues.boss_cutscene = BossCutscene::Intro {
                    since,
                    lock: IntroLock::Pending,
                };
            }
        }
    }

    pub(super) fn music_fade(&mut self, timestamp: u64, channel: u8) {
        match channel {
            6 if self.is_pre_boss() => self.music_cues.fading_out_since = Some(timestamp),
            1 if self.boss.is_some() => {
                self.music_cues.boss_cutscene = BossCutscene::Death { since: timestamp };
            }
            3 | 7 if self.boss.is_some() => match self.music_cues.boss_cutscene {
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
                    lock: IntroLock::Confirmed,
                    ..
                } if self.is_boss_intro_at(timestamp) => {}
                BossCutscene::None | BossCutscene::Intro { .. } => {
                    self.music_cues.boss_cutscene = BossCutscene::Intro {
                        since: timestamp,
                        lock: if self.music_cues.is_immobile {
                            IntroLock::Confirmed
                        } else {
                            IntroLock::Pending
                        },
                    };
                }
            },
            _ => {}
        }
    }

    pub(super) fn start_boss_cutscene(&mut self, timestamp: u64) {
        let has_intro_cue = self.is_fading_out_at(timestamp) || self.music_cues.is_immobile;
        self.music_cues.fading_out_since = None;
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

    pub(super) fn clear_boss_intro(&mut self) {
        self.music_cues.fading_out_since = None;
        self.music_cues.boss_cutscene = BossCutscene::None;
    }

    pub(super) fn reset_music_cues(&mut self) {
        self.music_cues.fading_out_since = None;
        self.music_cues.boss_cutscene = BossCutscene::None;
    }
}
