use crate::game::event::{Event, parse_message, split_line};
use crate::game::run::{
    BossFight, KillSummary, Run, Split, StageStats, TakenEntry, Tally, TargetEntry, base_name,
};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet, VecDeque};

mod apply;
mod catchup;
mod meta;
mod summons;

pub(crate) use catchup::{MAX_MARKS, Mark, Summary};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Life {
    #[default]
    Alive = 0,
    OneLeft = 1,
    Down = 2,
    Out = 3,
}

impl Life {
    pub(crate) fn wire(self) -> u8 {
        match self {
            Life::Alive => 0,
            Life::OneLeft => 1,
            Life::Down => 2,
            Life::Out => 3,
        }
    }

    pub(crate) fn from_wire(byte: u8) -> Life {
        match byte {
            1 => Life::OneLeft,
            2 => Life::Down,
            3 => Life::Out,
            _ => Life::Alive,
        }
    }
}

#[derive(Default, Debug, Clone, PartialEq)]
pub(crate) enum Mode {
    #[default]
    Idle,
    Lobby,
    Intermission,
    Stage,
}

pub(crate) const DEFAULT_WINDOW: u64 = 10;
pub(crate) const TOKEN_ALERT_SECS: u64 = 8;
pub(super) const FADE_OUT_TIMEOUT_SECS: u64 = 15;
pub(super) const ENDING_FADE_OUT_TIMEOUT_SECS: u64 = 15;
pub(super) const BOSS_DEATH_TIMEOUT_SECS: u64 = 65;
pub(super) const BOSS_DEATH_LOCKED_TIMEOUT_SECS: u64 = 150;
pub(super) const BOSS_INTRO_UNLOCKED_TIMEOUT_SECS: u64 = 2;
pub(super) const BOSS_INTRO_LOCKED_TIMEOUT_SECS: u64 = 260;
pub(super) const BOSS_PHASE_TRANSITION_UNLOCKED_TIMEOUT_SECS: u64 = 30;
pub(super) const BOSS_INTRO_RELEASE_GRACE_SECS: u64 = 1;
pub(super) const PENDING_INTRO_FADE_WINDOW_SECS: u64 = 2;

#[derive(Default)]
struct Seen {
    has_stage_boss: bool,
    has_enemy: bool,
    has_pool_reset: bool,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum SessionOrigin {
    #[default]
    Fresh,
    Rejoin,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum WorldMetaTiming {
    #[default]
    Settled,
    Incoming,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IntroLock {
    Pending,
    Inherited,
    Confirmed,
}

impl IntroLock {
    pub(crate) const fn is_locked(self) -> bool {
        !matches!(self, Self::Pending)
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BossCutscene {
    #[default]
    None,
    Intro {
        since: u64,
        lock: IntroLock,
    },
    PhaseTransition {
        since: u64,
        lock: IntroLock,
    },
    Death {
        since: u64,
        is_locked: bool,
    },
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MusicCues {
    pub is_immobile: bool,
    pub fading_out_since: Option<u64>,
    pub ending_fading_out_since: Option<u64>,
    pub pending_intro_fade_since: Option<u64>,
    pub midfight_immobile_since: Option<u64>,
    pub player_dead_at: Option<u64>,
    pub boss_subphase: u8,
    pub boss_cutscene: BossCutscene,
}

#[derive(Default)]
struct Dying {
    is_cursed: bool,
    is_final: bool,
}

#[derive(Default)]
pub(crate) struct KeptLines<'raw> {
    pending: Option<String>,
    current: Option<Cow<'raw, str>>,
}

impl KeptLines<'_> {
    pub(crate) fn push_to(self, timestamp: u64, out: &mut Vec<(u64, String)>) {
        if let Some(meta) = self.pending {
            out.push((timestamp, meta));
        }
        if let Some(line) = self.current {
            out.push((timestamp, line.into_owned()));
        }
    }
}

#[derive(Default)]
pub(crate) struct GameState {
    bosses: HashSet<String>,
    stage_active_owners: HashSet<String>,
    pub mode: Mode,
    pub stage: String,
    pub progress: f32,
    pub class: String,
    pub stage_number: Option<u32>,
    pub boss: Option<String>,
    pub fight_start: u64,
    pub fight_damage: u64,
    pub(crate) fight_strike: u64,
    pub(crate) fight_non_strike: u64,
    pub target: Option<String>,
    pub target_since: u64,
    pub me: Option<String>,
    pub me_user_id: Option<String>,
    pub roster: Vec<(String, String)>,
    pub roster_sequence: u64,
    pub stage_roster: usize,
    pub fight_roster: usize,
    pub is_spectating: bool,
    pub session_id: Option<u64>,
    session_origin: SessionOrigin,
    pub world_version: u32,
    pub world_updated: String,
    pub world_label: String,
    world_meta_timing: WorldMetaTiming,
    last_ecliptica_meta: Option<crate::game::world_meta::WorldMeta>,
    pending_world_meta: Option<String>,
    pub history: VecDeque<TargetEntry>,
    pub targets_total: u64,
    pub taken: VecDeque<TakenEntry>,
    pub deaths_log: VecDeque<(u64, u64)>,
    pub fight_taken: u64,
    pub fight_hits: u32,
    pub fight_max_hit: u64,
    pub fight_max_dealt: u32,
    pub fight_attacks: Vec<Tally>,
    pending_end_totals: Option<crate::relay::proto::Totals>,
    taken_hits: VecDeque<(u64, u64)>,
    pub last_kill: Option<KillSummary>,
    pub runs: Vec<Run>,
    pub level_tokens: Vec<(bool, u32)>,
    pending_tokens: Vec<(bool, u32)>,
    pub tokens_got: u32,
    last_save: Option<u64>,
    seen: Seen,
    alive: HashMap<u32, u32>,
    summons: summons::Summons,
    pending_spawns: VecDeque<(u32, u32, u64)>,
    held_clear: Option<u64>,
    is_pool_known: bool,
    last_death: Option<u64>,
    alive_since: Option<u64>,
    clear_timestamp: Option<u64>,
    last_clear: Option<u64>,
    token_clear: Option<u64>,
    pub token_alerts: u64,
    pub deaths_total: u64,
    pub location: Option<String>,
    pub world: Option<String>,
    pub window: u64,
    pub stage_stats: StageStats,
    hits: VecDeque<(u64, u64)>,
    pending_kill: Option<KillSummary>,
    dead_until: u64,
    dying: Dying,
    pub music_cues: MusicCues,
    last_timestamp: u64,
    sequence: u64,
    pub has_changed: bool,
}

impl GameState {
    fn open_run(&mut self, timestamp: u64) -> &mut Run {
        if self
            .runs
            .last()
            .is_none_or(|run| run.end_timestamp.is_some())
        {
            self.last_kill = None;
            self.runs.push(Run {
                start_timestamp: timestamp,
                session_id: self.session_id,
                was_rejoin: self.session_origin == SessionOrigin::Rejoin,
                world_version: self.world_version,
                ..Default::default()
            });
        }
        let last = self.runs.len() - 1;
        &mut self.runs[last]
    }

    fn open_fight(&mut self) -> Option<&mut BossFight> {
        self.runs
            .last_mut()
            .filter(|run| run.end_timestamp.is_none())
            .and_then(|run| run.fights.last_mut())
            .filter(|fight| fight.end_timestamp.is_none())
    }

    pub(crate) fn live_run(&self) -> Option<&Run> {
        self.runs.last().filter(|run| run.end_timestamp.is_none())
    }

    pub(crate) fn run_splits(&self, index: usize, now: u64) -> Vec<Split> {
        let Some(run) = self.runs.get(index) else {
            return Vec::new();
        };
        let open = (run.end_timestamp.is_none() && index + 1 == self.runs.len())
            .then_some(&self.stage_stats)
            .filter(|stage| stage.start_timestamp != 0);
        run.splits(now, open)
    }

    pub(crate) fn is_targeting_me(&self) -> bool {
        self.me.is_some() && self.target == self.me
    }

    pub(crate) fn relay_damage(&self) -> Option<(u64, u64)> {
        (self.fight_start != 0).then_some((self.fight_damage, self.fight_taken))
    }

    pub(crate) fn is_in_ecliptica(&self) -> bool {
        self.world
            .as_deref()
            .is_some_and(|world| world.starts_with("Ecliptica"))
    }

    pub(crate) fn is_pre_boss(&self) -> bool {
        self.mode == Mode::Stage && self.boss.is_none() && self.stage_stats.start_timestamp != 0
    }

    pub(crate) fn enemies_left(&self) -> Option<usize> {
        (self.is_pre_boss() && self.is_pool_known && self.seen.has_enemy)
            .then_some(self.alive.len())
    }

    pub(crate) fn is_clear_settled(&self, now: u64) -> bool {
        self.stage_clear()
            .is_some_and(|clear| now > clear + TOKEN_ALERT_SECS)
    }

    pub(crate) fn stage_clear(&self) -> Option<u64> {
        self.clear_timestamp.filter(|_| self.is_pre_boss())
    }

    fn stage_end(&self, now: u64) -> u64 {
        self.stage_clear().unwrap_or(now)
    }

    pub(crate) fn stage_secs(&self, now: u64) -> u64 {
        self.stage_end(now)
            .saturating_sub(self.stage_stats.start_timestamp)
    }

    pub(crate) fn stage_dps(&self, now: u64) -> u64 {
        per_second(
            self.stage_stats.damage,
            self.stage_stats.start_timestamp,
            self.stage_end(now),
        )
    }

    pub(crate) fn stage_taken_rate(&self, now: u64) -> u64 {
        per_second(
            self.stage_stats.taken,
            self.stage_stats.start_timestamp,
            self.stage_end(now),
        )
    }

    pub(crate) fn tokens_missing(&self) -> Option<(u32, u32)> {
        self.tokens_shown().filter(|(got, total)| got < total)
    }

    pub(crate) fn tokens_shown(&self) -> Option<(u32, u32)> {
        if self.mode != Mode::Stage || self.level_tokens.is_empty() {
            return None;
        }
        let total = crate::numeric::to_u32(self.level_tokens.len());
        Some((self.tokens_got.min(total), total))
    }

    pub(crate) fn is_fading_out_at(&self, now: u64) -> bool {
        self.music_cues
            .fading_out_since
            .is_some_and(|since| now <= since.saturating_add(FADE_OUT_TIMEOUT_SECS))
    }

    pub(crate) fn is_ending_fading_out_at(&self, now: u64) -> bool {
        self.music_cues
            .ending_fading_out_since
            .is_some_and(|since| now <= since.saturating_add(ENDING_FADE_OUT_TIMEOUT_SECS))
    }

    pub(crate) fn boss_intro_since_at(&self, now: u64) -> Option<u64> {
        match self.music_cues.boss_cutscene {
            BossCutscene::Intro { since, lock } => {
                let timeout = if lock.is_locked() {
                    BOSS_INTRO_LOCKED_TIMEOUT_SECS
                } else {
                    BOSS_INTRO_UNLOCKED_TIMEOUT_SECS
                };
                (now <= since.saturating_add(timeout)).then_some(since)
            }
            BossCutscene::None
            | BossCutscene::PhaseTransition { .. }
            | BossCutscene::Death { .. } => None,
        }
    }

    pub(crate) fn is_boss_intro_at(&self, now: u64) -> bool {
        self.boss_intro_since_at(now).is_some()
    }

    pub(crate) fn boss_phase_transition_since_at(&self, now: u64) -> Option<u64> {
        match self.music_cues.boss_cutscene {
            BossCutscene::PhaseTransition { since, lock } => {
                let timeout = if lock.is_locked() {
                    BOSS_INTRO_LOCKED_TIMEOUT_SECS
                } else {
                    BOSS_PHASE_TRANSITION_UNLOCKED_TIMEOUT_SECS
                };
                (now <= since.saturating_add(timeout)).then_some(since)
            }
            BossCutscene::None | BossCutscene::Intro { .. } | BossCutscene::Death { .. } => None,
        }
    }

    pub(crate) fn midfight_subphase_transition_since_at(&self, now: u64) -> Option<u64> {
        let boss = self.boss.as_deref()?;
        if self.music_cues.boss_cutscene != BossCutscene::None
            || self.music_cues.boss_subphase != 0
            || !self.music_cues.is_immobile
            || crate::game::names::midfight_subphase_min_immobile_secs(boss).is_none()
        {
            return None;
        }
        self.music_cues
            .midfight_immobile_since
            .filter(|&since| now <= since.saturating_add(BOSS_INTRO_LOCKED_TIMEOUT_SECS))
    }

    pub(crate) fn active_cutscene_key_at(&self, now: u64) -> Option<(u8, u64)> {
        self.boss.as_deref()?;
        if let Some(since) = self.boss_intro_since_at(now) {
            Some((1, since))
        } else if let Some(since) = self.boss_phase_transition_since_at(now) {
            Some((2, since))
        } else {
            self.midfight_subphase_transition_since_at(now)
                .map(|since| (3, since))
        }
    }

    pub(crate) fn boss_subphase(&self) -> u8 {
        self.music_cues.boss_subphase
    }

    pub(crate) fn is_boss_death_cutscene_at(&self, now: u64) -> bool {
        match self.music_cues.boss_cutscene {
            BossCutscene::Death { since, is_locked } => {
                let timeout = if is_locked {
                    BOSS_DEATH_LOCKED_TIMEOUT_SECS
                } else {
                    BOSS_DEATH_TIMEOUT_SECS
                };
                now <= since.saturating_add(timeout)
            }
            BossCutscene::None
            | BossCutscene::Intro { .. }
            | BossCutscene::PhaseTransition { .. } => false,
        }
    }

    #[cfg(test)]
    pub(crate) fn last_timestamp(&self) -> u64 {
        self.last_timestamp
    }

    pub(crate) fn is_dead(&self, now: u64) -> bool {
        now < self.dead_until
    }

    pub(crate) fn life(&self, now: u64) -> Life {
        if self.is_dead(now) {
            if self.dying.is_final {
                Life::Out
            } else {
                Life::Down
            }
        } else if self.dying.is_cursed && self.mode == Mode::Stage {
            Life::OneLeft
        } else {
            Life::Alive
        }
    }

    pub(crate) fn feed(&mut self, raw: &str) -> Option<u64> {
        self.feed_kept(raw).map(|(timestamp, _)| timestamp)
    }

    pub(crate) fn feed_kept<'raw>(&mut self, raw: &'raw str) -> Option<(u64, KeptLines<'raw>)> {
        if let Some(line) = split_line(raw) {
            let pending = self.pending_world_meta.take();
            if let Some(ref meta) = pending {
                self.feed_message(line.timestamp, meta);
            }
            let kept = self.feed_message(line.timestamp, line.message);
            return Some((
                line.timestamp,
                KeptLines {
                    pending,
                    current: kept.then_some(Cow::Borrowed(line.message)),
                },
            ));
        }
        let meta = crate::game::world_meta::parse_line(raw)?;
        if self.last_timestamp > 0 {
            let timestamp = self.last_timestamp;
            self.feed_message(timestamp, &meta);
            return Some((
                timestamp,
                KeptLines {
                    pending: None,
                    current: Some(Cow::Owned(meta)),
                },
            ));
        }
        self.pending_world_meta = Some(meta);
        None
    }

    pub(crate) fn feed_message(&mut self, timestamp: u64, message: &str) -> bool {
        self.last_timestamp = self.last_timestamp.max(timestamp);
        self.expire_pending(timestamp);
        self.poll_token_alert(timestamp);
        let event = parse_message(message);
        let mut is_kept = event.is_some()
            && (self.is_in_ecliptica() || !matches!(event, Some(Event::Immobile(_))));
        if !matches!(event, Some(Event::PlayerDead | Event::Immobile(_)))
            && self.alive_since.is_none()
            && self.last_death.is_some_and(|death| timestamp > death)
        {
            self.alive_since = Some(timestamp);
            is_kept = true;
        }
        if let Some(event) = event {
            self.apply(timestamp, event);
        }
        is_kept
    }

    pub(crate) fn seen(&mut self, timestamp: u64) {
        self.last_timestamp = self.last_timestamp.max(timestamp);
    }

    pub(crate) fn last_kill_total(&self) -> Option<(String, u64, u64)> {
        let last_kill = self.last_kill.as_ref()?;
        let run = self.live_run()?;
        let index = run
            .fights
            .iter()
            .rposition(|fight| fight.name == last_kill.boss && fight.kill.is_some())?;
        let group = run
            .groups()
            .into_iter()
            .find(|group| group.contains(&index))?;
        let (strike, other) = run.fights[group]
            .iter()
            .filter_map(|fight| fight.kill)
            .fold((0, 0), |total, kill| (total.0 + kill.0, total.1 + kill.1));
        Some((base_name(&last_kill.boss).to_string(), strike, other))
    }

    pub(crate) fn effective_window(&self) -> u64 {
        if self.window == 0 {
            DEFAULT_WINDOW
        } else {
            self.window
        }
    }

    fn activity_start(&self) -> u64 {
        if self.boss.is_some() {
            self.fight_start
        } else if self.is_pre_boss() {
            self.stage_stats.start_timestamp
        } else {
            0
        }
    }

    fn windowed(deque: &mut VecDeque<(u64, u64)>, now: u64, window: u64, since: u64) -> u64 {
        while deque
            .front()
            .is_some_and(|hit| (since > 0 && hit.0 < since) || hit.0 + window <= now)
        {
            deque.pop_front();
        }
        let span = (now.saturating_sub(since) + 1).clamp(1, window);
        deque.iter().map(|hit| hit.1).sum::<u64>() / span
    }

    pub(crate) fn rolling_dps(&mut self, now: u64) -> u64 {
        let (window, since) = (self.effective_window(), self.activity_start());
        Self::windowed(&mut self.hits, now, window, since)
    }

    pub(crate) fn fight_dps(&self, now: u64) -> u64 {
        if self.boss.is_none() {
            return 0;
        }
        per_second(self.fight_damage, self.fight_start, now)
    }

    pub(crate) fn rolling_taken(&mut self, now: u64) -> u64 {
        let (window, since) = (self.effective_window(), self.activity_start());
        Self::windowed(&mut self.taken_hits, now, window, since)
    }

    pub(crate) fn fight_taken_rate(&self, now: u64) -> u64 {
        if self.boss.is_none() {
            return 0;
        }
        per_second(self.fight_taken, self.fight_start, now)
    }
}

fn per_second(total: u64, start: u64, now: u64) -> u64 {
    total / now.saturating_sub(start).max(1)
}
