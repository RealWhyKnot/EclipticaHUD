use super::scrub::Scrub;
use super::{MAX_PACK, MAX_ROWS, MIN_TIMESTAMP, UNIX_DAYS, hash};
use crate::game::event::{Event, civil, parse_message};
use crate::game::run::{Run, RunEnd};
use crate::game::state::GameState;
use crate::history::{History, PartyRecord};
use std::collections::HashSet;
use std::fmt::Write;

pub(super) fn float(value: f32) -> Option<String> {
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    let text = format!("{value:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    (text.len() <= 12).then(|| text.to_string())
}

pub(super) fn world(location: &str, salt: &str) -> Option<String> {
    let mut parts = location.splitn(2, ':');
    let id = parts.next()?;
    let hex = id.strip_prefix("wrld_")?;
    let is_ok = !hex.is_empty()
        && hex.len() <= 64
        && hex
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-');
    if !is_ok {
        return None;
    }
    let instance = parts.next().and_then(|rest| rest.split('~').next());
    Some(match instance {
        Some(instance)
            if !instance.is_empty()
                && instance.len() <= 16
                && instance.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            format!("{id}\t{instance}")
        }
        Some(instance) if !instance.is_empty() => format!("{id}\tx{}", hash(&[salt, instance], 1)),
        _ => format!("{id}\t"),
    })
}

fn fields(event: &Event, scrub: &mut Scrub) -> Option<(&'static str, String)> {
    let out = match event {
        Event::BossFight { name, phase } => {
            format!("{}\t{}", scrub.clean(name), scrub.clean(phase))
        }
        Event::BossDead { name } | Event::EnemyName(name) | Event::RoomEnter(name) => {
            scrub.clean(name)
        }
        Event::StrikeTotal(amount) | Event::NonStrikeTotal(amount) => amount.to_string(),
        Event::Dealt { amount, is_strike } => format!("{amount}\t{}", u8::from(*is_strike)),
        Event::DamageTaken { amount, source } => format!("{amount}\t{}", scrub.clean(source)),
        Event::Ownership { object, player } => {
            format!("{}\t{}", scrub.clean(object), scrub.who(player))
        }
        Event::Stage {
            name,
            progress,
            class,
        } => format!(
            "{}\t{}\t{}",
            scrub.clean(name),
            float(*progress).unwrap_or_default(),
            scrub.clean(class)
        ),
        Event::EnemySpawn { slot, kind } => format!("{slot}\t{kind}"),
        Event::TokenSpawn { is_rune, chance } => format!("{}\t{chance}", u8::from(*is_rune)),
        Event::RoomJoin(location) => return Some(("world", world(location, &scrub.salt)?)),
        Event::SessionSave(id) => scrub.clean(id),
        Event::MusicFade(channel) => channel.to_string(),
        Event::Immobile(is_immobile) => u8::from(*is_immobile).to_string(),
        Event::WorldLine(text) => scrub.clean(text),
        Event::PlayerJoined { name, .. } => return Some(("player_join", scrub.who(name))),
        Event::PlayerLeft { name, .. } => return Some(("player_left", scrub.who(name))),
        Event::WorldMeta {
            version,
            updated_at,
            label,
        } => format!(
            "{version}\t{}\t{}",
            scrub.clean(updated_at),
            scrub.clean(label)
        ),
        Event::Intermission
        | Event::Lobby
        | Event::RoomLeft
        | Event::PlayerDead
        | Event::Spectator => String::new(),
        Event::EnemyRetire(_) | Event::SelfName { .. } => return None,
    };
    Some((event.label(), out))
}

pub(super) fn party_line(sequence: u64, record: &PartyRecord, scrub: &mut Scrub) -> Option<String> {
    if record.rows.is_empty() {
        return None;
    }
    scrub.reset();
    let unix_at = crate::usage::utc_unix(record.at);
    let boss = scrub.clean(&record.boss);
    let progress = float(record.progress).unwrap_or_default();
    let mut who_labels = Vec::with_capacity(record.rows.len().min(MAX_ROWS));
    let rows: Vec<String> = record
        .rows
        .iter()
        .take(MAX_ROWS)
        .map(|row| {
            let who = if row.is_local_player {
                "you".to_string()
            } else {
                scrub.who(&row.name)
            };
            who_labels.push(who.clone());
            format!("{}:{}:{who}", row.dealt, row.taken)
        })
        .collect();
    let stage = scrub.clean(&record.stage);
    let meta_rows: Vec<String> = record
        .rows
        .iter()
        .take(MAX_ROWS)
        .zip(&who_labels)
        .map(|(row, who)| {
            format!(
                "{}:{}:{}:{}:{}:{who}",
                row.boss_strike, row.boss_non_strike, row.max_dealt, row.flags, row.class_id
            )
        })
        .collect();
    Some(format!(
        "0\tparty\t{sequence}\t{unix_at}\t{boss}\t{progress}\t{}\t{}\t{}\t{}\n\
         0\tparty_meta\t{sequence}\t{unix_at}\t{boss}\t{progress}\t{}\t{}\t{stage}\t{}\t{}\t{}\t{}\t{}",
        record.secs,
        u8::from(record.is_down),
        record.present_count,
        rows.join(","),
        record.stage_here,
        record.present_count,
        record.adds,
        record.outcome,
        record.world_version,
        record.session_id,
        meta_rows.join(",")
    ))
}

pub(super) fn day(timestamp: u64) -> String {
    if timestamp < MIN_TIMESTAMP {
        return "0000-00-00".to_string();
    }
    let (year, month, day) = civil(timestamp);
    format!("{year:04}-{month:02}-{day:02}")
}

pub(super) fn unix(timestamp: u64) -> u64 {
    timestamp.saturating_sub(UNIX_DAYS * 86_400)
}

pub(super) struct Out {
    pub(super) text: String,
    pub(super) previous: Option<u64>,
    pub(super) first: Option<u64>,
    pub(super) limit: usize,
    pub(super) retire: Option<(u64, Vec<u32>)>,
}

impl Out {
    fn line(&mut self, timestamp: u64, tag: &str, rest: &str) {
        let delta = self
            .previous
            .map_or(0, |previous| timestamp.saturating_sub(previous));
        self.previous = Some(timestamp);
        self.first.get_or_insert(timestamp);
        let _ = write!(self.text, "{delta}\t{tag}");
        if !rest.is_empty() {
            self.text.push('\t');
            self.text.push_str(rest);
        }
        self.text.push('\n');
    }

    fn push(&mut self, timestamp: u64, tag: &str, rest: &str) {
        self.flush();
        self.line(timestamp, tag, rest);
    }

    fn retire(&mut self, timestamp: u64, slot: u32) {
        match self.retire.as_mut() {
            Some((at, slots)) if *at == timestamp && slots.len() < MAX_PACK => slots.push(slot),
            _ => {
                self.flush();
                self.retire = Some((timestamp, vec![slot]));
            }
        }
    }

    fn flush(&mut self) {
        if let Some((timestamp, slots)) = self.retire.take() {
            let list: Vec<String> = slots.iter().map(u32::to_string).collect();
            self.line(timestamp, "enemy_retire", &list.join(","));
        }
    }

    pub(super) fn is_full(&self) -> bool {
        self.text.len() >= self.limit
    }
}

fn end_name(end: Option<RunEnd>) -> &'static str {
    match end {
        Some(RunEnd::Won) => "won",
        Some(RunEnd::Lost) => "lost",
        Some(RunEnd::Lobby) => "lobby",
        Some(RunEnd::Left) => "left",
        None => "open",
    }
}

fn run_lines(run: &Run, timestamp: u64, out: &mut Out, scrub: &mut Scrub) {
    let offset = |timestamp: u64| timestamp.saturating_sub(run.start_timestamp);
    let end = run.end_timestamp.unwrap_or(timestamp);
    for (index, stage) in run.stages.iter().enumerate() {
        let rest = format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            scrub.clean(&stage.name),
            index + 1,
            offset(stage.start_timestamp),
            stage.secs(end),
            stage.damage,
            stage.taken,
            stage.hits,
            stage.max_hit,
            stage.deaths
        );
        out.push(timestamp, "stage_end", &rest);
    }
    for (group_index, range) in run.groups().into_iter().enumerate() {
        for fight in &run.fights[range] {
            let result = match (fight.is_lost, fight.kill, fight.end_timestamp) {
                (true, _, _) => "lost",
                (_, Some(_), _) => "killed",
                (_, None, Some(_)) => "unfinished",
                (_, None, None) => "open",
            };
            let (strike, non_strike) = fight
                .kill
                .map_or((String::new(), String::new()), |(strike, non_strike)| {
                    (strike.to_string(), non_strike.to_string())
                });
            let name = scrub.clean(&fight.name);
            let boss_progress = fight
                .progress
                .filter(|value| value.is_finite() && *value >= 0.0)
                .map_or_else(String::new, |value| format!("{value:.6}"));
            let elapsed_run_s = fight.start_timestamp.saturating_sub(run.start_timestamp);
            let rest = format!(
                "{name}\t{}\t{result}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{strike}\t{non_strike}\t\
                 {boss_progress}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{elapsed_run_s}\t{}\t{}",
                group_index + 1,
                offset(fight.start_timestamp),
                fight.secs(end),
                fight.damage,
                fight.taken,
                fight.hits,
                fight.max_hit,
                fight.deaths,
                scrub.clean(&fight.stage_name),
                fight.stage_index,
                scrub.clean(&fight.class),
                fight.stage_roster,
                fight.fight_roster,
                fight.active_owners,
                fight.adds_spawned,
                fight.joins_during,
                fight.leaves_during,
                fight.world_version,
                fight.session_id.unwrap_or(0),
                u8::from(fight.join.was_rejoin),
                fight.max_dealt,
                u8::from(fight.join.late_join),
            );
            out.push(timestamp, "fight_end", &rest);
            for tally in &fight.attacks {
                let rest = format!(
                    "{name}\t{}\t{}\t{}\t{}",
                    scrub.clean(&tally.who),
                    scrub.clean(&tally.attack),
                    tally.total,
                    tally.hits
                );
                out.push(timestamp, "fight_attack", &rest);
            }
        }
    }
    let rest = format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        end_name(run.end),
        end.saturating_sub(run.start_timestamp),
        run.stages.len(),
        run.fights.len(),
        run.groups().len(),
        run.kills(),
        run.deaths,
        scrub.clean(&run.class),
        scrub.clean(&run.stage),
        run.damage(),
        run.taken(),
        run.hit_count(),
        run.max_hit()
    );
    out.push(timestamp, "run_end", &rest);
}

struct Derived {
    game_state: GameState,
    deaths: u64,
    runs: usize,
    cut: Option<usize>,
}

impl Derived {
    fn new() -> Derived {
        Derived {
            game_state: GameState::default(),
            deaths: 0,
            runs: 0,
            cut: None,
        }
    }

    fn open(&mut self) {
        self.cut.get_or_insert(self.game_state.runs.len());
    }

    fn emit(&mut self, timestamp: u64, out: &mut Out, scrub: &mut Scrub) {
        while self.deaths < self.game_state.deaths_total {
            self.deaths += 1;
            out.push(timestamp, "death", "");
        }
        while let Some(run) = self
            .game_state
            .runs
            .get(self.runs)
            .filter(|run| run.end_timestamp.is_some())
        {
            if self.cut.is_some_and(|cut| self.runs >= cut) {
                run_lines(run, timestamp, out, scrub);
            }
            self.runs += 1;
        }
    }
}

fn sink() -> Out {
    Out {
        text: String::new(),
        previous: None,
        first: None,
        limit: usize::MAX,
        retire: None,
    }
}

struct LogTracker {
    present: HashSet<String>,
    is_inside: bool,
    need_players_baseline: bool,
}

impl LogTracker {
    fn new(from: u64) -> Self {
        LogTracker {
            present: HashSet::new(),
            is_inside: false,
            need_players_baseline: from > 0,
        }
    }

    fn process(
        &mut self,
        timestamp: u64,
        message: &str,
        is_live: bool,
        out: &mut Out,
        scrub: &mut Scrub,
    ) {
        let Some(event) = parse_message(message) else {
            return;
        };
        let count = self.present.len();
        let was_inside = self.is_inside;
        match &event {
            Event::PlayerJoined { user_id, .. } => {
                self.present.insert(user_id.clone());
            }
            Event::PlayerLeft { user_id, .. } => {
                self.present.remove(user_id);
            }
            Event::RoomJoin(_) => {
                self.present.clear();
            }
            Event::RoomLeft => {
                self.present.clear();
                self.is_inside = false;
            }
            Event::RoomEnter(room) => {
                self.is_inside = room.starts_with("Ecliptica");
            }
            _ => {}
        }
        if !(self.is_inside
            || (was_inside && matches!(event, Event::RoomLeft))
            || matches!(event, Event::WorldMeta { .. }))
        {
            if matches!(event, Event::RoomEnter(_)) {
                out.push(timestamp, "room_enter", "other");
            }
            return;
        }
        if let Event::EnemyRetire(slot) = event {
            out.retire(timestamp, slot);
        } else if let Some((tag, rest)) = fields(&event, scrub) {
            out.push(timestamp, tag, &rest);
        }
        if is_live
            && self.is_inside
            && !self.present.is_empty()
            && (self.present.len() != count || self.need_players_baseline)
        {
            out.push(timestamp, "players", &self.present.len().to_string());
            self.need_players_baseline = false;
        }
    }
}

pub(super) fn log_lines(
    database: &History,
    name: &str,
    (from, floor): (u64, u64),
    is_closed: bool,
    world_meta: &mut Option<String>,
    out: &mut Out,
    scrub: &mut Scrub,
) -> u64 {
    let mut lines = Vec::new();
    let log_end = database.replay(name, |timestamp, message| {
        lines.push((timestamp, message.to_string()));
    });
    scrub.reset();
    let mut skip = sink();
    let mut derived = Derived::new();
    if let Some(meta) = world_meta.as_deref() {
        derived.game_state.feed_message(0, meta);
        derived.game_state.log_rotated();
    }
    let mut tracker = LogTracker::new(from);
    let mut is_marked = false;
    for (line_index, (timestamp, message)) in lines.iter().enumerate() {
        let line_index = crate::numeric::to_u64(line_index);
        let timestamp = *timestamp;
        let is_live = line_index >= from;
        if is_live && out.is_full() {
            out.flush();
            return line_index;
        }
        if is_live && !is_marked {
            is_marked = true;
            out.push(
                timestamp,
                "log",
                &format!("{}\t{from}", hash(&[&scrub.salt, name], 1)),
            );
        }
        skip.text.clear();
        let out: &mut Out = if is_live { &mut *out } else { &mut skip };
        if line_index >= floor {
            derived.open();
        }
        derived.game_state.feed_message(timestamp, message);
        derived.emit(timestamp, out, scrub);
        tracker.process(timestamp, message, is_live, out, scrub);
    }
    let end = crate::numeric::to_u64(lines.len());
    if is_closed {
        let timestamp = lines.last().map_or(log_end, |line| line.0);
        if timestamp == 0 {
            out.flush();
            return end + 1;
        }
        if from <= end && !out.is_full() {
            if !is_marked {
                out.push(
                    timestamp,
                    "log",
                    &format!("{}\t{from}", hash(&[&scrub.salt, name], 1)),
                );
            }
            derived.open();
            derived.game_state.log_rotated();
            derived.emit(timestamp, out, scrub);
            out.push(timestamp, "log_end", &end.to_string());
            out.flush();
            *world_meta = derived
                .game_state
                .last_world_meta()
                .map(crate::game::world_meta::WorldMeta::format_message);
            return end + 1;
        }
        out.flush();
        *world_meta = derived
            .game_state
            .last_world_meta()
            .map(crate::game::world_meta::WorldMeta::format_message);
        return end;
    }
    out.flush();
    *world_meta = derived
        .game_state
        .last_world_meta()
        .map(crate::game::world_meta::WorldMeta::format_message);
    end
}
