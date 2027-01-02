use super::{GameState, Mode, SessionOrigin, TOKEN_ALERT_SECS, WorldMetaTiming};
use crate::game::event::Event;
use crate::game::names::{clean_boss_name, summon_number};
use crate::game::run::{
    BossFight, FightJoin, KillSummary, RunEnd, StageStats, TakenEntry, base_name, is_final_phase,
    is_next_phase, phase_number, tally,
};
use crate::game::source::describe_source;

const LOG_LIMIT: usize = 500;
const NAME_LAG: u64 = 1;

impl GameState {
    pub(crate) fn apply(&mut self, timestamp: u64, event: Event) {
        if let Event::WorldLine(ref text) = event {
            self.world_line_session(text);
            return;
        }
        self.has_changed = true;
        self.sequence += 1;
        match event {
            Event::BossFight { name, phase } => self.boss_fight(timestamp, name, &phase),
            Event::BossDead { name } => self.boss_dead(timestamp, &name),
            Event::StrikeTotal(amount) => {
                if let Some(pending) = self.pending_kill.as_mut() {
                    pending.strike = amount;
                    pending.has_strike = true;
                }
            }
            Event::NonStrikeTotal(amount) => {
                if let Some(mut pending) = self.pending_kill.take() {
                    pending.non_strike = amount;
                    self.record_kill(pending);
                }
            }
            Event::Dealt { amount, is_strike } => self.dealt(timestamp, amount, is_strike),
            Event::DamageTaken { amount, source } => self.damage_taken(timestamp, amount, source),
            Event::Ownership { object, player } => self.ownership(timestamp, object, player),
            Event::Stage {
                name,
                progress,
                class,
            } => self.stage(timestamp, name, progress, class),
            Event::Intermission => self.intermission(timestamp),
            Event::Lobby => {
                self.restore_ecliptica_meta();
                self.world_meta_timing = WorldMetaTiming::Settled;
                self.end_run(timestamp, RunEnd::Lobby);
                self.mode = Mode::Lobby;
            }
            Event::RoomLeft => self.leave_world(timestamp),
            Event::RoomEnter(name) => {
                self.is_spectating = false;
                self.world_meta_timing = WorldMetaTiming::Settled;
                let is_ecliptica = name.starts_with("Ecliptica");
                if !is_ecliptica {
                    self.leave_world(timestamp);
                }
                self.world = Some(name);
                if is_ecliptica {
                    self.restore_ecliptica_meta();
                }
            }
            Event::TokenSpawn {
                is_rune: rune,
                chance,
            } => self.pending_tokens.push((rune, chance)),
            Event::SessionSave(id) => {
                if let Ok(parsed) = id.trim().parse::<u64>() {
                    self.set_session_id(parsed);
                }
                if self.mode == Mode::Stage
                    && !self.level_tokens.is_empty()
                    && !self.seen.has_stage_boss
                {
                    self.tokens_got += 1;
                    self.last_save = Some(timestamp);
                }
            }
            Event::RoomJoin(location) => {
                if self.location.as_ref() != Some(&location) {
                    self.clear_roster();
                    self.is_spectating = false;
                    self.stage_active_owners.clear();
                }
                self.location = Some(location);
            }
            Event::SelfName { name, user_id } => {
                self.me = Some(name);
                self.me_user_id = Some(user_id);
            }
            Event::PlayerJoined { name, user_id } => self.on_player_joined(name, user_id),
            Event::PlayerLeft { user_id, .. } => self.on_player_left(&user_id),
            Event::Spectator => self.is_spectating = true,
            Event::WorldMeta {
                version,
                updated_at,
                label,
            } => self.on_world_meta(version, updated_at, label),
            Event::EnemySpawn { slot, kind } => self.enemy_spawn(timestamp, slot, kind),
            Event::EnemyRetire(slot) => self.enemy_retire(timestamp, slot),
            Event::EnemyName(name) => self.enemy_name(timestamp, &name),
            Event::MusicFade(channel) => self.music_fade(timestamp, channel),
            Event::Immobile(is_immobile) => self.immobile(timestamp, is_immobile),
            Event::PlayerDead => self.on_player_dead(timestamp),
            Event::WorldLine(_) => {}
        }
    }

    fn reset_live_fight(&mut self, timestamp: u64, stage_deaths: u32) {
        self.dying.is_cursed = stage_deaths >= 2;
        self.fight_start = timestamp;
        self.fight_damage = 0;
        self.fight_strike = 0;
        self.fight_non_strike = 0;
        self.fight_taken = 0;
        self.fight_hits = 0;
        self.fight_max_hit = 0;
        self.fight_max_dealt = 0;
        self.fight_attacks.clear();
        self.hits.clear();
        self.taken_hits.clear();
        self.fight_roster = self.roster.len();
        self.pending_end_totals = None;
    }

    fn boss_fight(&mut self, timestamp: u64, name: String, phase: &str) {
        if matches!(self.mode, Mode::Lobby | Mode::Intermission) {
            return;
        }
        self.world_meta_timing = WorldMetaTiming::Settled;
        self.restore_ecliptica_meta();
        let boss_progress = phase
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|value| value.is_finite() && *value >= 0.0);
        self.bosses.insert(name.clone());
        let last = self
            .runs
            .last()
            .filter(|run| run.end_timestamp.is_none())
            .and_then(|run| run.fights.last());
        let is_echo = self.seen.has_stage_boss
            && last.is_some_and(|fight| {
                base_name(&fight.name) == base_name(&name)
                    && phase_number(&name) <= phase_number(&fight.name)
            });
        let is_transition = last.is_some_and(|fight| is_next_phase(fight, &name));
        if self.boss.as_deref() == Some(&name) || is_echo {
            return;
        }
        self.start_boss_cutscene(timestamp, &name);
        if let Some(parsed) = boss_progress
            && parsed > 0.0
            && (self.progress == 0.0 || self.stage.is_empty())
        {
            self.progress = parsed;
        }
        let stage_deaths = self.stage_stats.deaths;
        self.close_stage(self.last_clear.unwrap_or(timestamp));
        self.boss = Some(name.clone());
        if !self.seen.has_stage_boss {
            self.seen.has_stage_boss = true;
            if self.last_save.is_some() {
                self.tokens_got = self.tokens_got.saturating_sub(1);
            }
        }
        if !is_transition {
            self.reset_live_fight(timestamp, stage_deaths);
        }
        if let Some(fight) = self.open_fight() {
            fight.end_timestamp = Some(timestamp);
        }
        let stage_name = self.stage.clone();
        let class = self.class.clone();
        let world_version = self.world_version;
        let session_id = self.session_id;
        let fight_roster = self.fight_roster;
        let stage_roster = self.stage_roster;
        let active_owners = self.stage_active_owners.len();
        let was_rejoin = self.session_origin == SessionOrigin::Rejoin;
        let run = self.open_run(timestamp);
        if was_rejoin {
            run.was_rejoin = true;
        }
        let late_join = run.stages.is_empty();
        let join = FightJoin {
            was_rejoin,
            late_join,
        };
        let stage_index = run
            .stage_count(false)
            .unwrap_or_else(|| crate::numeric::to_u32(run.stages.len()));
        run.fights.push(BossFight {
            name,
            start_timestamp: timestamp,
            progress: boss_progress,
            stage_name,
            stage_index,
            class,
            world_version,
            session_id,
            join,
            stage_roster,
            fight_roster,
            active_owners,
            ..Default::default()
        });
    }

    fn boss_dead(&mut self, timestamp: u64, name: &str) {
        if self.mode == Mode::Lobby {
            return;
        }
        let clean_name = clean_boss_name(name);
        if let Some(pending) = self.pending_kill.take() {
            self.record_kill(pending);
        }
        self.pending_kill = Some(KillSummary {
            timestamp,
            boss: clean_name.to_string(),
            strike: 0,
            non_strike: 0,
            has_strike: false,
        });
        if self.boss.as_deref() == Some(clean_name) {
            self.boss = None;
            self.target = None;
            self.reset_music_cues();
            if let Some(fight) = self.open_fight().filter(|fight| fight.name == clean_name) {
                fight.end_timestamp = Some(timestamp);
            }
        }
    }

    fn dealt(&mut self, timestamp: u64, amount: u64, is_strike: bool) {
        self.hits.push_back((timestamp, amount));
        self.clear_boss_intro(timestamp);
        if self.boss.is_some() {
            let hit = crate::numeric::to_u32(amount);
            self.fight_damage += amount;
            if is_strike {
                self.fight_strike += amount;
            } else {
                self.fight_non_strike += amount;
            }
            self.fight_max_dealt = self.fight_max_dealt.max(hit);
            if let Some(fight) = self.open_fight() {
                fight.damage += amount;
                fight.max_dealt = fight.max_dealt.max(hit);
                fight.add_damage(timestamp, amount);
            }
        } else if self.is_pre_boss() {
            self.stage_stats.damage += amount;
            self.stage_stats.max_dealt = self
                .stage_stats
                .max_dealt
                .max(crate::numeric::to_u32(amount));
            self.stage_stats.add_damage(timestamp, amount);
        }
    }

    fn damage_taken(&mut self, timestamp: u64, amount: u64, source: String) {
        if amount == 0 {
            return;
        }
        self.taken_hits.push_back((timestamp, amount));
        self.clear_boss_intro(timestamp);
        if self.is_pre_boss() {
            let stats = &mut self.stage_stats;
            stats.taken += amount;
            stats.add_taken(timestamp, amount);
            stats.hits += 1;
            stats.max_hit = stats.max_hit.max(amount);
            let (who, attack) = describe_source(&source);
            tally(&mut stats.attacks, &who, &attack, amount);
        } else if self.boss.is_some() {
            self.fight_taken += amount;
            self.fight_hits += 1;
            self.fight_max_hit = self.fight_max_hit.max(amount);
            let (who, attack) = describe_source(&source);
            tally(&mut self.fight_attacks, &who, &attack, amount);
            if let Some(fight) = self.open_fight() {
                fight.taken += amount;
                fight.hits += 1;
                fight.max_hit = fight.max_hit.max(amount);
                tally(&mut fight.attacks, &who, &attack, amount);
                fight.add_taken(timestamp, amount);
            }
        }
        self.taken.push_back(TakenEntry {
            timestamp,
            sequence: self.sequence,
            amount,
            source,
        });
        if self.taken.len() > LOG_LIMIT {
            self.taken.pop_front();
        }
    }

    fn stage(&mut self, timestamp: u64, name: String, progress: f32, class: String) {
        self.mode = Mode::Stage;
        self.is_spectating = false;
        self.world_meta_timing = WorldMetaTiming::Settled;
        self.restore_ecliptica_meta();
        self.reset_music_cues();
        let fresh =
            self.stage_stats.start_timestamp == 0 || self.stage != name || self.boss.is_some();
        if !self.pending_tokens.is_empty() {
            self.level_tokens = std::mem::take(&mut self.pending_tokens);
            self.reset_stage_tokens();
        } else if fresh {
            self.level_tokens.clear();
            self.reset_stage_tokens();
        }
        if fresh {
            self.close_stage(timestamp);
            self.hits.clear();
            self.taken_hits.clear();
            self.boss = None;
            self.target = None;
            self.fight_start = 0;
            if let Some(fight) = self.open_fight() {
                fight.end_timestamp = Some(timestamp);
            }
            self.seen.has_stage_boss = false;
            self.is_pool_known = std::mem::take(&mut self.seen.has_pool_reset);
            self.stage_roster = self.roster.len();
            self.stage_active_owners.clear();
            self.stage_stats = StageStats {
                name: name.clone(),
                start_timestamp: timestamp,
                stage_roster: self.stage_roster,
                stage_name: name.clone(),
                world_version: self.world_version,
                session_id: self.session_id,
                ..Default::default()
            };
        }
        self.stage.clone_from(&name);
        self.progress = if progress.is_finite() && progress >= 0.0 {
            progress
        } else {
            0.0
        };
        if !class.is_empty() {
            self.class = class;
        }
        let class = self.class.clone();
        self.stage_stats.class.clone_from(&class);
        let run = self.open_run(timestamp);
        run.stage = name;
        run.class = class;
        if fresh {
            run.is_from_start |= progress <= 0.0;
            run.stage_number = run.stage_count(true);
        }
        let stage_number = run.stage_number;
        if fresh {
            self.stage_stats.stage_index = stage_number.unwrap_or(0);
        }
        self.stage_number = stage_number;
    }

    fn intermission(&mut self, timestamp: u64) {
        self.close_stage(timestamp);
        self.mode = Mode::Intermission;
        self.is_spectating = false;
        self.world_meta_timing = WorldMetaTiming::Settled;
        self.restore_ecliptica_meta();
        self.boss = None;
        self.target = None;
        self.reset_music_cues();
        if let Some(fight) = self.open_fight() {
            fight.end_timestamp = Some(timestamp);
        }
    }

    fn record_kill(&mut self, kill: KillSummary) {
        let Some(fight) = self
            .runs
            .last_mut()
            .filter(|run| run.end_timestamp.is_none())
            .and_then(|run| {
                run.fights.iter_mut().rev().find(|fight| {
                    fight.name == kill.boss
                        && fight.kill.is_none()
                        && !fight.is_missed
                        && kill.timestamp >= fight.start_timestamp
                })
            })
        else {
            return;
        };
        fight.kill = Some((kill.strike, kill.non_strike));
        fight.end_timestamp.get_or_insert(kill.timestamp);
        self.last_kill = Some(kill);
    }

    fn close_stage(&mut self, timestamp: u64) {
        let end = self.clear_timestamp.take().unwrap_or(timestamp);
        self.last_clear = None;
        self.alive.clear();
        self.seen.has_enemy = false;
        self.drop_pending();
        if self.stage_stats.start_timestamp == 0 {
            return;
        }
        let mut done = std::mem::take(&mut self.stage_stats);
        done.end_timestamp = Some(end);
        if let Some(run) = self
            .runs
            .last_mut()
            .filter(|run| run.end_timestamp.is_none())
        {
            run.stages.push(done);
        }
    }

    pub(super) fn end_run(&mut self, timestamp: u64, how: RunEnd) {
        if let Some(pending) = self
            .pending_kill
            .take()
            .filter(|pending| pending.has_strike)
        {
            self.record_kill(pending);
        }
        let is_in_fight = self.mode == Mode::Stage && self.seen.has_stage_boss;
        self.close_stage(timestamp);
        if let Some(run) = self
            .runs
            .last_mut()
            .filter(|run| run.end_timestamp.is_none())
        {
            let mut end = how;
            let mut end_timestamp = timestamp;
            if let Some(fight) = run.fights.last_mut() {
                let is_running = fight
                    .end_timestamp
                    .is_none_or(|fight_end| timestamp.saturating_sub(fight_end) <= 1);
                let kill_timestamp = *fight.end_timestamp.get_or_insert(timestamp);
                if how == RunEnd::Lobby && is_in_fight && is_running {
                    fight.is_lost = true;
                    end = RunEnd::Lost;
                } else if fight.kill.is_some() && is_final_phase(&fight.name) {
                    end = RunEnd::Won;
                    end_timestamp = kill_timestamp;
                }
            }
            run.end = Some(end);
            run.end_timestamp = Some(end_timestamp);
            run.hits = std::mem::take(&mut self.taken);
            run.targets = std::mem::take(&mut self.history);
            run.death_log = std::mem::take(&mut self.deaths_log);
        }
        if how == RunEnd::Lobby {
            self.save_pending_end_totals(timestamp);
        }
        self.drop_borrowed();
        self.boss = None;
        self.target = None;
        self.reset_music_cues();
        self.pending_kill = None;
        self.dead_until = 0;
        self.dying.is_cursed = false;
        self.dying.is_final = false;
        self.last_death = None;
        self.alive_since = None;
        self.fight_start = 0;
        self.fight_damage = 0;
        self.fight_strike = 0;
        self.fight_non_strike = 0;
        self.fight_taken = 0;
        self.fight_hits = 0;
        self.fight_max_hit = 0;
        self.fight_max_dealt = 0;
        self.fight_attacks.clear();
        self.hits.clear();
        self.taken_hits.clear();
        self.taken.clear();
        self.history.clear();
        self.deaths_log.clear();
        self.bosses.clear();
        self.level_tokens.clear();
        self.pending_tokens.clear();
        self.reset_stage_tokens();
        self.stage.clear();
        self.class.clear();
        self.progress = 0.0;
        self.stage_number = None;
        self.is_spectating = false;
        self.session_id = None;
        self.session_origin = SessionOrigin::Fresh;
        self.stage_roster = 0;
        self.fight_roster = 0;
        self.stage_active_owners.clear();
    }

    fn enemy_spawn(&mut self, timestamp: u64, slot: u32, kind: u32) {
        self.summons.spawn(timestamp, kind);
        let is_summon = self.summons.is_summon(kind);
        if self.boss.is_some()
            && slot != 0
            && !is_summon
            && let Some(fight) = self.open_fight()
        {
            fight.adds_spawned = fight.adds_spawned.saturating_add(1);
        }
        if !self.is_pre_boss() || !self.is_pool_known {
            self.drop_pending();
            return;
        }
        self.pending_spawns.push_back((slot, kind, timestamp));
        if is_summon {
            return;
        }
        self.alive.insert(slot, kind);
        self.seen.has_enemy = true;
        if let Some(clear) = self.clear_timestamp.take() {
            self.held_clear = Some(clear);
        }
    }

    pub(super) fn expire_pending(&mut self, now: u64) {
        while self
            .pending_spawns
            .front()
            .is_some_and(|pending| pending.2 + NAME_LAG < now)
        {
            self.pending_spawns.pop_front();
        }
        if self.pending_spawns.is_empty() {
            self.held_clear = None;
        }
    }

    fn drop_pending(&mut self) {
        self.pending_spawns.clear();
        self.held_clear = None;
    }

    fn enemy_name(&mut self, timestamp: u64, name: &str) {
        self.expire_pending(timestamp);
        let Some((slot, kind, _)) = self.pending_spawns.pop_front() else {
            return;
        };
        if summon_number(name).is_some() {
            self.summons.name(kind);
            if self.alive.remove(&slot).is_some() && self.alive.is_empty() {
                self.clear_timestamp = self.held_clear;
                self.seen.has_enemy &= self.last_clear.is_some();
            }
        }
        if self.pending_spawns.is_empty() {
            self.held_clear = None;
        }
    }

    fn enemy_retire(&mut self, timestamp: u64, slot: u32) {
        if !self.is_pre_boss() {
            if matches!(self.mode, Mode::Idle | Mode::Lobby | Mode::Intermission) {
                self.seen.has_pool_reset = true;
            }
            return;
        }
        if self.alive.remove(&slot).is_some() && self.alive.is_empty() {
            self.clear_timestamp = Some(timestamp);
            self.last_clear = Some(timestamp);
            self.token_clear = Some(timestamp);
        }
    }

    pub(crate) fn poll_token_alert(&mut self, now: u64) {
        let Some(at) = self.token_clear else {
            return;
        };
        if now < at + TOKEN_ALERT_SECS || !self.pending_spawns.is_empty() {
            return;
        }
        self.token_clear = None;
        if self.stage_clear() == Some(at) && self.tokens_missing().is_some() {
            self.token_alerts += 1;
            self.has_changed = true;
        }
    }

    fn reset_stage_tokens(&mut self) {
        self.tokens_got = 0;
        self.last_save = None;
        self.seen.has_stage_boss = false;
    }
}
