use crate::game::event::{format_clock, parse_message, split_line};
use crate::game::names::{boss_name, stage_name};
use crate::game::run::{Run, RunEnd, StageStats, base_name, phase_number};
use crate::game::source::describe_source;
use crate::game::state::{GameState, Mode};
use crate::vrchat::log::{all_logs, log_directory, read_lines};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(crate) fn scan(path: Option<String>) {
    let paths: Vec<PathBuf> = match path {
        Some(given_path) => vec![given_path.into()],
        None => log_directory().map_or_default(|directory| all_logs(&directory)),
    };
    if paths.is_empty() {
        crate::console::complain(format_args!("no VRChat log found"));
        std::process::exit(1);
    }
    let mut game_state = GameState::default();
    let mut seen = Seen::default();
    let mut counts = BTreeMap::new();
    let mut last = 0;
    for (index, path) in paths.iter().enumerate() {
        crate::console::say(format_args!("=== {}", path.display()));
        let read = read_lines(path, |raw| {
            let Some(line) = split_line(raw) else {
                return;
            };
            if let Some(event) = parse_message(line.message) {
                *counts.entry(event.label()).or_insert(0u64) += 1;
            }
            game_state.feed(raw);
            last = line.timestamp;
            seen.observe(&mut game_state, line.timestamp);
        });
        if let Err(error) = read {
            crate::console::complain(format_args!("cannot read {}: {error}", path.display()));
            continue;
        }
        if index + 1 < paths.len() {
            game_state.log_rotated();
            seen.observe(&mut game_state, last);
        }
    }
    crate::console::say(format_args!("=== events"));
    for (label, count) in counts {
        crate::console::say(format_args!("{label}: {count}"));
    }
    crate::console::say(format_args!("=== runs"));
    for (index, run) in game_state.runs.iter().enumerate() {
        crate::console::say(format_args!(
            "{}",
            run_line(index, run, run.end_timestamp.unwrap_or(last))
        ));
    }
}

#[derive(Default)]
struct Seen {
    world: Option<String>,
    mode: Mode,
    runs: usize,
    run: Option<RunSeen>,
    stage: String,
    stage_start: u64,
    clear: Option<u64>,
    tokens: Option<(u32, u32)>,
    alerts: u64,
    enemies: Option<usize>,
    targets: u64,
    taken_sequence: u64,
    peak: u64,
}

#[derive(Default)]
struct RunSeen {
    index: usize,
    stages: usize,
    fights: Vec<(bool, bool)>,
    deaths: u32,
    is_over: bool,
}

impl Seen {
    fn observe(&mut self, game_state: &mut GameState, timestamp: u64) {
        if !std::mem::take(&mut game_state.has_changed) {
            return;
        }
        let clock = format_clock(timestamp);
        if game_state.boss.is_some() {
            self.peak = self.peak.max(game_state.rolling_dps(timestamp));
        }
        if game_state.world != self.world {
            crate::console::say(format_args!(
                "{clock}  world    {}",
                game_state.world.as_deref().unwrap_or("left")
            ));
            self.world.clone_from(&game_state.world);
        }
        if game_state.runs.len() > self.runs {
            self.runs = game_state.runs.len();
            self.run = Some(RunSeen {
                index: self.runs - 1,
                ..Default::default()
            });
            crate::console::say(format_args!("{clock}  run {}   start", self.runs));
        }
        if game_state.stage_stats.start_timestamp != self.stage_start {
            self.stage_start = game_state.stage_stats.start_timestamp;
            if self.stage_start != 0 {
                self.stage.clone_from(&game_state.stage);
                let tokens = game_state
                    .tokens_shown()
                    .map_or("no token lines".to_string(), |(_, count)| {
                        format!("{count} tokens")
                    });
                crate::console::say(format_args!(
                    "{clock}  stage {}  {}  {}  {tokens}",
                    game_state.stage_number.unwrap_or(0),
                    stage_name(&game_state.stage),
                    game_state.class
                ));
            }
            self.tokens = game_state.tokens_shown();
            self.clear = None;
        }
        self.observe_run(game_state, &clock);
        self.observe_stage(game_state, &clock);
    }

    fn observe_run(&mut self, game_state: &GameState, clock: &str) {
        if let Some(seen) = self.run.as_mut() {
            let run = &game_state.runs[seen.index];
            for stage in &run.stages[seen.stages..] {
                crate::console::say(format_args!(
                    "{clock}  cleared  {}  {}",
                    stage_name(&self.stage),
                    stage_line(stage)
                ));
            }
            seen.stages = run.stages.len();
            while seen.fights.len() < run.fights.len() {
                let fight = &run.fights[seen.fights.len()];
                match phase_number(&fight.name) {
                    1 => crate::console::say(format_args!(
                        "{clock}  boss     {}",
                        boss_name(&fight.name)
                    )),
                    count => crate::console::say(format_args!(
                        "{clock}  phase {count}  {}",
                        boss_name(base_name(&fight.name))
                    )),
                }
                seen.fights.push((false, false));
                self.peak = 0;
            }
            for (fight, (ended, killed)) in run.fights.iter().zip(seen.fights.iter_mut()) {
                if let Some(end) = fight.end_timestamp.filter(|_| !*ended) {
                    *ended = true;
                    let secs = fight.secs(end);
                    crate::console::say(format_args!(
                        "{clock}  down     {}  {secs}s  dmg {}  DPS {}  peak {}  taken {} in {} hits  deaths {}",
                        fight.name,
                        fight.damage,
                        fight.damage / secs.max(1),
                        self.peak,
                        fight.taken,
                        fight.hits,
                        fight.deaths
                    ));
                }
                if let Some((strike, other)) = fight.kill.filter(|_| !*killed) {
                    *killed = true;
                    crate::console::say(format_args!(
                        "{clock}  kill     {}  {strike} strike + {other} other",
                        fight.name
                    ));
                }
            }
            if run.deaths > seen.deaths {
                seen.deaths = run.deaths;
                let place = game_state
                    .boss
                    .as_deref()
                    .unwrap_or(stage_name(&game_state.stage));
                crate::console::say(format_args!("{clock}  death    #{}  {place}", run.deaths));
            }
            if let Some(end) = run.end_timestamp.filter(|_| !seen.is_over) {
                seen.is_over = true;
                crate::console::say(format_args!("{clock}  {}", run_line(seen.index, run, end)));
                for group in (0..run.groups().len()).filter_map(|index| run.group(index)) {
                    crate::console::say(format_args!(
                        "            {}  {}  {}s  dmg {}  DPS {}  phases {}",
                        boss_name(group.name),
                        group.result(),
                        group.duration(end),
                        group.damage,
                        group.dps(end),
                        group.phase_count
                    ));
                }
            }
        }
    }

    fn observe_stage(&mut self, game_state: &GameState, clock: &str) {
        let enemies = game_state.enemies_left();
        if enemies != self.enemies {
            if let Some(count) = enemies {
                crate::console::say(format_args!("{clock}  enemies  {count}"));
            }
            self.enemies = enemies;
        }
        let clear = game_state.stage_clear();
        if clear != self.clear {
            match clear {
                Some(cleared) => crate::console::say(format_args!(
                    "{clock}  clear    +{}s  dmg {}  DPS {}  taken {} in {} hits",
                    game_state.stage_secs(cleared),
                    game_state.stage_stats.damage,
                    game_state.stage_dps(cleared),
                    game_state.stage_stats.taken,
                    game_state.stage_stats.hits
                )),
                None if game_state.is_pre_boss() => crate::console::say(format_args!(
                    "{clock}  spawn    enemies back, clearing resumed"
                )),
                None => {}
            }
            self.clear = clear;
        }
        let tokens = game_state.tokens_shown();
        if tokens != self.tokens {
            if let Some((got, total)) = tokens.filter(|_| self.tokens.is_some()) {
                crate::console::say(format_args!("{clock}  token    {got}/{total}"));
            }
            self.tokens = tokens;
        }
        if game_state.token_alerts != self.alerts {
            self.alerts = game_state.token_alerts;
            let (got, total) = game_state.tokens_shown().unwrap_or((0, 0));
            crate::console::say(format_args!(
                "{clock}  ALERT    enemies clear, tokens {got}/{total}"
            ));
        }
        if game_state.mode != self.mode {
            self.mode = game_state.mode.clone();
            match self.mode {
                Mode::Intermission => crate::console::say(format_args!("{clock}  intermission")),
                Mode::Lobby => crate::console::say(format_args!("{clock}  lobby")),
                _ => {}
            }
        }
        if game_state.targets_total > self.targets {
            self.targets = game_state.targets_total;
            if let Some(last) = game_state.history.back() {
                crate::console::say(format_args!(
                    "{clock}  target   {}  <-  {}",
                    last.player, last.boss
                ));
            }
        }
        if let Some(hit) = game_state
            .taken
            .back()
            .filter(|last| last.sequence != self.taken_sequence)
        {
            self.taken_sequence = hit.sequence;
            let (who, attack) = describe_source(&hit.source);
            crate::console::say(format_args!(
                "{clock}  hit      {:>4}  {who}  {attack}",
                hit.amount
            ));
        }
    }
}

fn stage_line(stats: &StageStats) -> String {
    let secs = stats.secs(stats.start_timestamp);
    format!(
        "{secs}s  dmg {}  DPS {}  taken {} in {} hits  deaths {}",
        stats.damage,
        stats.damage / secs.max(1),
        stats.taken,
        stats.hits,
        stats.deaths
    )
}

fn run_line(index: usize, run: &Run, now: u64) -> String {
    let how = match run.end {
        Some(RunEnd::Lost) => format!(
            "LOST at {}",
            run.fights
                .last()
                .map_or("?".into(), |fight| boss_name(base_name(&fight.name)))
        ),
        Some(RunEnd::Won) => "WON".to_string(),
        Some(RunEnd::Lobby) => "ENDED in lobby".to_string(),
        Some(RunEnd::Left) => "LEFT".to_string(),
        None => "LIVE".to_string(),
    };
    format!(
        "run {:>2}  {}  {how}  last stage {} ({})  {}s  stages {}  bosses {}  dmg {}  DPS {}  deaths {}",
        index + 1,
        format_clock(run.start_timestamp),
        run.stage_number.unwrap_or(0),
        stage_name(&run.stage),
        now.saturating_sub(run.start_timestamp),
        run.stages.len(),
        run.groups().len(),
        run.damage(),
        run.damage() / run.active_secs(now).max(1),
        run.deaths
    )
}
