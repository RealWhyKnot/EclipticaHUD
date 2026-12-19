use std::collections::VecDeque;

#[derive(Debug, Clone)]
pub(crate) struct TargetEntry {
    pub timestamp: u64,
    pub sequence: u64,
    pub player: String,
    pub boss: String,
}

#[derive(Debug, Clone)]
pub(crate) struct TakenEntry {
    pub timestamp: u64,
    pub sequence: u64,
    pub amount: u64,
    pub source: String,
}

#[derive(Debug, Clone)]
pub(crate) struct KillSummary {
    pub timestamp: u64,
    pub boss: String,
    pub strike: u64,
    pub non_strike: u64,
    pub has_strike: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Tally {
    pub who: String,
    pub attack: String,
    pub total: u64,
    pub hits: u32,
}

fn add_tally(list: &mut Vec<Tally>, who: &str, attack: &str, total: u64, hits: u32) {
    match list
        .iter_mut()
        .find(|entry| entry.who == who && entry.attack == attack)
    {
        Some(entry) => {
            entry.total += total;
            entry.hits += hits;
        }
        None => list.push(Tally {
            who: who.to_string(),
            attack: attack.to_string(),
            total,
            hits,
        }),
    }
}

pub(crate) fn tally(list: &mut Vec<Tally>, who: &str, attack: &str, amount: u64) {
    add_tally(list, who, attack, amount, 1);
}

pub(crate) fn merge_tallies<'group>(groups: impl Iterator<Item = &'group [Tally]>) -> Vec<Tally> {
    let mut out = Vec::new();
    for tally in groups.flatten() {
        add_tally(&mut out, &tally.who, &tally.attack, tally.total, tally.hits);
    }
    out
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct FightJoin {
    pub was_rejoin: bool,
    pub late_join: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct BossFight {
    pub name: String,
    pub start_timestamp: u64,
    pub end_timestamp: Option<u64>,
    pub damage: u64,
    pub taken: u64,
    pub hits: u32,
    pub max_hit: u64,
    pub max_dealt: u32,
    pub attacks: Vec<Tally>,
    pub deaths: u32,
    pub kill: Option<(u64, u64)>,
    pub is_lost: bool,
    pub series: Vec<u32>,
    pub taken_series: Vec<u32>,
    pub is_missed: bool,
    pub progress: Option<f32>,
    pub stage_name: String,
    pub stage_index: u32,
    pub class: String,
    pub world_version: u32,
    pub session_id: Option<u64>,
    pub join: FightJoin,
    pub stage_roster: usize,
    pub fight_roster: usize,
    pub active_owners: usize,
    pub adds_spawned: u32,
    pub joins_during: u32,
    pub leaves_during: u32,
}

const SERIES_LIMIT: usize = 7200;

impl BossFight {
    pub(crate) fn secs(&self, now: u64) -> u64 {
        self.end_timestamp
            .unwrap_or(now)
            .saturating_sub(self.start_timestamp)
    }

    pub(crate) fn add_damage(&mut self, timestamp: u64, amount: u64) {
        add_at(
            &mut self.series,
            timestamp.saturating_sub(self.start_timestamp),
            amount,
        );
    }

    pub(crate) fn add_taken(&mut self, timestamp: u64, amount: u64) {
        add_at(
            &mut self.taken_series,
            timestamp.saturating_sub(self.start_timestamp),
            amount,
        );
    }
}

fn add_at(series: &mut Vec<u32>, offset: u64, amount: u64) {
    let index = crate::numeric::to_usize(offset);
    if index >= SERIES_LIMIT {
        return;
    }
    if series.len() <= index {
        series.resize(index + 1, 0);
    }
    series[index] =
        series[index].saturating_add(crate::numeric::to_u32(amount.min(u64::from(u32::MAX))));
}

pub(crate) type StageStats = BossFight;

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Split {
    pub stage: String,
    pub secs: u64,
    pub damage: u64,
    pub taken: u64,
    pub deaths: u32,
    pub is_missed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum RunEnd {
    Won,
    Lost,
    Lobby,
    Left,
}

#[derive(Default, Debug, Clone)]
pub(crate) struct Run {
    pub start_timestamp: u64,
    pub end_timestamp: Option<u64>,
    pub stage: String,
    pub class: String,
    pub stage_number: Option<u32>,
    pub fights: Vec<BossFight>,
    pub deaths: u32,
    pub end: Option<RunEnd>,
    pub hits: VecDeque<TakenEntry>,
    pub targets: VecDeque<TargetEntry>,
    pub death_log: VecDeque<(u64, u64)>,
    pub stages: Vec<StageStats>,
    pub borrowed: Option<Borrowed>,
    pub is_from_start: bool,
    pub session_id: Option<u64>,
    pub was_rejoin: bool,
    pub world_version: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Borrowed {
    pub start_timestamp: Option<u64>,
    pub skipped: Option<u32>,
}

impl Run {
    pub(crate) fn stage_count(&self, is_open: bool) -> Option<u32> {
        let base = if self.is_from_start {
            0
        } else {
            self.borrowed?.skipped?
        };
        Some(base + crate::numeric::to_u32(self.stages.len()) + u32::from(is_open))
            .filter(|count| *count > 0)
    }

    pub(crate) fn damage(&self) -> u64 {
        self.fights.iter().map(|fight| fight.damage).sum::<u64>()
            + self.stages.iter().map(|stage| stage.damage).sum::<u64>()
    }

    pub(crate) fn taken(&self) -> u64 {
        self.fights.iter().map(|fight| fight.taken).sum::<u64>()
            + self.stages.iter().map(|stage| stage.taken).sum::<u64>()
    }

    pub(crate) fn hit_count(&self) -> u32 {
        self.fights.iter().map(|fight| fight.hits).sum::<u32>()
            + self.stages.iter().map(|stage| stage.hits).sum::<u32>()
    }

    pub(crate) fn max_hit(&self) -> u64 {
        self.fights
            .iter()
            .map(|fight| fight.max_hit)
            .chain(self.stages.iter().map(|stage| stage.max_hit))
            .max()
            .unwrap_or(0)
    }

    pub(crate) fn kills(&self) -> usize {
        self.fights
            .iter()
            .filter(|fight| fight.kill.is_some() && !fight.is_lost)
            .count()
    }

    pub(crate) fn attacks(&self) -> Vec<Tally> {
        merge_tallies(
            self.fights
                .iter()
                .map(|fight| fight.attacks.as_slice())
                .chain(self.stages.iter().map(|stage| stage.attacks.as_slice())),
        )
    }

    pub(crate) fn active_secs(&self, now: u64) -> u64 {
        self.fights
            .iter()
            .chain(&self.stages)
            .filter(|fight| !fight.is_missed)
            .map(|fight| fight.secs(now))
            .sum()
    }

    pub(crate) fn group(&self, index: usize) -> Option<FightGroup<'_>> {
        FightGroup::of(&self.fights[self.groups().get(index)?.clone()], None)
    }

    pub(crate) fn pages(&self) -> Vec<Page> {
        let mut out: Vec<(u64, Page)> = (0..self.stages.len())
            .filter(|&index| {
                let stage = &self.stages[index];
                stage.damage > 0 || stage.taken > 0 || stage.deaths > 0
            })
            .map(|index| (self.stages[index].start_timestamp, Page::Stage(index)))
            .chain(
                self.groups()
                    .into_iter()
                    .map(|group| (self.fights[group.start].start_timestamp, Page::Boss(group))),
            )
            .collect();
        out.sort_by_key(|(start, _)| *start);
        out.into_iter().map(|(_, page)| page).collect()
    }

    pub(crate) fn page(&self, index: usize) -> Option<FightGroup<'_>> {
        match self.pages().into_iter().nth(index)? {
            Page::Boss(group) => FightGroup::of(&self.fights[group], None),
            Page::Stage(stage_index) => {
                let stage = &self.stages[stage_index];
                let until = self
                    .stages
                    .get(stage_index + 1)
                    .map_or(u64::MAX, |next| next.start_timestamp);
                let is_cleared = self.fights.iter().any(|fight| {
                    fight.start_timestamp >= stage.start_timestamp && fight.start_timestamp < until
                });
                FightGroup::of(std::slice::from_ref(stage), Some(is_cleared))
            }
        }
    }

    pub(crate) fn stage_of(&self, page: &Page) -> u32 {
        match page {
            Page::Stage(stage_index) => crate::numeric::to_u32(*stage_index) + 1,
            Page::Boss(group) => {
                let start = self.fights[group.start].start_timestamp;
                crate::numeric::to_u32(
                    self.stages
                        .iter()
                        .filter(|stage| stage.start_timestamp <= start)
                        .count()
                        .max(1),
                )
            }
        }
    }

    pub(crate) fn splits(&self, now: u64, open: Option<&StageStats>) -> Vec<Split> {
        let now = self.end_timestamp.unwrap_or(now);
        let stages: Vec<&StageStats> = self.stages.iter().chain(open).collect();
        let mut out: Vec<Split> = stages
            .iter()
            .map(|stage| Split {
                stage: stage.name.clone(),
                secs: stage.secs(now),
                damage: stage.damage,
                taken: stage.taken,
                deaths: stage.deaths,
                is_missed: stage.is_missed,
            })
            .collect();
        for fight in &self.fights {
            let index = stages
                .iter()
                .filter(|stage| stage.start_timestamp <= fight.start_timestamp)
                .count();
            if let Some(split) = out.get_mut(index.max(1) - 1) {
                split.secs += fight.secs(now);
                split.damage += fight.damage;
                split.taken += fight.taken;
                split.deaths += fight.deaths;
                split.is_missed &= fight.is_missed;
            }
        }
        out
    }

    pub(crate) fn groups(&self) -> Vec<std::ops::Range<usize>> {
        let mut out: Vec<std::ops::Range<usize>> = Vec::new();
        for (index, fight) in self.fights.iter().enumerate() {
            let is_chained = index > 0 && is_next_phase(&self.fights[index - 1], &fight.name);
            match out.last_mut() {
                Some(group) if is_chained => group.end = index + 1,
                _ => out.push(index..index + 1),
            }
        }
        out
    }

    pub(crate) fn last_group_adds(&self) -> u32 {
        let Some(range) = self.groups().into_iter().last() else {
            return 0;
        };
        self.fights[range]
            .iter()
            .map(|fight| fight.adds_spawned)
            .fold(0u32, u32::saturating_add)
    }

    pub(crate) fn last_group_kill(&self) -> Option<(u64, u64)> {
        let range = self.groups().into_iter().last()?;
        let last = self.fights.get(range.end.checked_sub(1)?)?;
        if !last.is_lost && crate::game::names::has_next_phase(&last.name) {
            return None;
        }
        last.kill?;
        self.fights[range]
            .iter()
            .filter_map(|fight| fight.kill)
            .reduce(|total, kill| (total.0 + kill.0, total.1 + kill.1))
    }

    pub(crate) fn last_group_max_dealt(&self) -> u32 {
        let Some(range) = self.groups().into_iter().last() else {
            return 0;
        };
        self.fights[range]
            .iter()
            .map(|fight| fight.max_dealt)
            .max()
            .unwrap_or(0)
    }
}

pub(crate) struct Graph {
    pub columns: Vec<u64>,
    pub marks: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Page {
    Stage(usize),
    Boss(std::ops::Range<usize>),
}

pub(crate) struct FightGroup<'fights> {
    pub fights: &'fights [BossFight],
    pub name: &'fights str,
    pub start: u64,
    pub damage: u64,
    pub taken: u64,
    pub hits: u32,
    pub kill: Option<(u64, u64)>,
    pub last: &'fights BossFight,
    pub phase_count: usize,
    pub cleared: Option<bool>,
    pub is_missed: bool,
}

impl<'fights> FightGroup<'fights> {
    fn of(fights: &'fights [BossFight], cleared: Option<bool>) -> Option<FightGroup<'fights>> {
        let last = fights.last()?;
        Some(FightGroup {
            fights,
            name: if cleared.is_some() {
                &last.name
            } else {
                base_name(&last.name)
            },
            start: fights[0].start_timestamp,
            damage: fights.iter().map(|fight| fight.damage).sum(),
            taken: fights.iter().map(|fight| fight.taken).sum(),
            hits: fights.iter().map(|fight| fight.hits).sum(),
            kill: fights
                .iter()
                .filter_map(|fight| fight.kill)
                .reduce(|total, kill| (total.0 + kill.0, total.1 + kill.1)),
            last,
            phase_count: fights.len(),
            cleared,
            is_missed: fights.iter().all(|fight| fight.is_missed),
        })
    }

    pub(crate) fn is_stage(&self) -> bool {
        self.cleared.is_some()
    }

    pub(crate) fn duration(&self, now: u64) -> u64 {
        self.last
            .end_timestamp
            .unwrap_or(now)
            .saturating_sub(self.start)
    }

    pub(crate) fn dps(&self, now: u64) -> u64 {
        self.damage / self.duration(now).max(1)
    }

    pub(crate) fn graph(&self, now: u64, max_columns: usize) -> Graph {
        self.graph_of(now, max_columns, |fight| &fight.series)
    }

    pub(crate) fn taken_graph(&self, now: u64, max_columns: usize) -> Graph {
        self.graph_of(now, max_columns, |fight| &fight.taken_series)
    }

    fn graph_of(&self, now: u64, max_columns: usize, pick: fn(&BossFight) -> &[u32]) -> Graph {
        let secs = (crate::numeric::to_usize(self.duration(now)) + 1).min(SERIES_LIMIT);
        let per_column = secs.div_ceil(max_columns.max(1));
        let column_count = secs.div_ceil(per_column);
        let column_of = |timestamp: u64| {
            (crate::numeric::to_usize(timestamp.saturating_sub(self.start)) / per_column)
                .min(column_count - 1)
        };
        let mut sums = vec![0u64; column_count];
        for fight in self.fights {
            for (index, &value) in pick(fight).iter().enumerate() {
                sums[column_of(fight.start_timestamp + crate::numeric::to_u64(index))] +=
                    u64::from(value);
            }
        }
        let columns = sums
            .iter()
            .enumerate()
            .map(|(column, &total)| {
                total / crate::numeric::to_u64(per_column.min(secs - column * per_column))
            })
            .collect();
        let marks = self.fights[1..]
            .iter()
            .map(|fight| column_of(fight.start_timestamp))
            .collect();
        Graph { columns, marks }
    }

    pub(crate) fn result(&self) -> &'static str {
        match self.cleared {
            Some(true) => return "cleared",
            Some(false) => return "not cleared",
            None => {}
        }
        match (self.last.kill, self.last.end_timestamp) {
            _ if self.last.is_lost => "lost",
            (Some(_), _) => "killed",
            (None, Some(_)) => "unfinished",
            (None, None) => "in progress",
        }
    }
}

pub(crate) fn is_final_phase(name: &str) -> bool {
    matches!(base_name(name), "JimBringer" | "Gilgamesh") && phase_number(name) == 3
}

pub(crate) fn is_next_phase(previous: &BossFight, name: &str) -> bool {
    base_name(&previous.name) == base_name(name)
        && phase_number(name) > phase_number(&previous.name)
}

pub(crate) fn base_name(name: &str) -> &str {
    let Some(position) = name.rfind("Phase") else {
        return name;
    };
    let digits = &name[position + 5..];
    if position > 0 && !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) {
        &name[..position]
    } else {
        name
    }
}

pub(crate) fn phase_number(name: &str) -> u32 {
    if base_name(name) == name {
        return 1;
    }
    let Some(position) = name.rfind("Phase") else {
        return 1;
    };
    name[position + 5..].parse().unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_helpers() {
        assert_eq!(base_name("Yuki"), "Yuki");
        assert_eq!(base_name("YukiPhase2"), "Yuki");
        assert_eq!(base_name("ManalyteAncientPhase2"), "ManalyteAncient");
        assert_eq!(base_name("M41D"), "M41D");
        assert_eq!(base_name("NX-Obsidian"), "NX-Obsidian");
        assert_eq!(base_name("Phase2"), "Phase2");
        assert_eq!(base_name("PhaseShifter"), "PhaseShifter");
        assert_eq!(phase_number("Yuki"), 1);
        assert_eq!(phase_number("YukiPhase2"), 2);
        assert_eq!(phase_number("AntKingPhase3"), 3);
    }

    #[test]
    fn groups_merge_phases_split_rekills() {
        let fight = |name: &str| BossFight {
            name: name.into(),
            ..Default::default()
        };
        let run = Run {
            fights: vec![
                fight("Yuki"),
                fight("YukiPhase2"),
                fight("Kakarot"),
                fight("Kakarot"),
                fight("Nan"),
            ],
            ..Default::default()
        };
        assert_eq!(run.groups(), vec![0..2, 2..3, 3..4, 4..5]);
        assert_eq!(Run::default().groups().len(), 0);
    }

    #[test]
    fn splits_add_each_boss_to_the_stage_it_ended() {
        let at = |name: &str, start: u64, end: Option<u64>, damage: u64, deaths: u32| BossFight {
            name: name.into(),
            start_timestamp: start,
            end_timestamp: end,
            damage,
            taken: damage / 10,
            deaths,
            ..Default::default()
        };
        let run = Run {
            end_timestamp: Some(400),
            stages: vec![
                at("Grasslands", 100, Some(150), 1000, 1),
                at("Desert", 200, Some(260), 2000, 0),
            ],
            fights: vec![
                at("Early", 50, Some(60), 5, 0),
                at("Yuki", 170, Some(190), 3000, 1),
                at("YukiPhase2", 190, Some(195), 500, 0),
                at("Nan", 300, None, 4000, 2),
            ],
            ..Default::default()
        };
        let open = at("Caves", 380, None, 70, 0);
        let rows = run.splits(999, Some(&open));
        let row = |stage: &str, secs, damage, deaths| Split {
            stage: stage.into(),
            secs,
            damage,
            taken: damage / 10,
            deaths,
            is_missed: false,
        };
        assert_eq!(
            rows,
            vec![
                Split {
                    taken: 100 + 300 + 50,
                    ..row("Grasslands", 50 + 10 + 20 + 5, 1000 + 5 + 3000 + 500, 2)
                },
                Split {
                    taken: 200 + 400,
                    ..row("Desert", 60 + 100, 2000 + 4000, 2)
                },
                row("Caves", 20, 70, 0),
            ]
        );
        assert_eq!(Run::default().splits(0, None).len(), 0);
    }

    fn timed(name: &str, start_timestamp: u64, end_timestamp: Option<u64>) -> BossFight {
        BossFight {
            name: name.into(),
            start_timestamp,
            end_timestamp,
            ..Default::default()
        }
    }

    #[test]
    fn series_records_damage_per_second() {
        let mut fight = timed("Yuki", 100, None);
        fight.add_damage(100, 5);
        fight.add_damage(100, 7);
        fight.add_damage(103, 9);
        fight.add_damage(99, 1);
        assert_eq!(fight.series, vec![13, 0, 0, 9]);
        fight.add_damage(100 + crate::numeric::to_u64(SERIES_LIMIT), 4);
        assert_eq!(fight.series.len(), 4);
        fight.add_damage(101, u64::MAX);
        assert_eq!(fight.series[1], u32::MAX);
    }

    #[test]
    fn graph_spans_phases_and_buckets_long_fights() {
        let mut first_phase = timed("Yuki", 0, Some(4));
        for second in 0..4 {
            first_phase.add_damage(second, 10);
        }
        let mut second_phase = timed("YukiPhase2", 4, None);
        second_phase.add_damage(5, 30);
        let run = Run {
            fights: vec![first_phase, second_phase],
            ..Default::default()
        };
        let group = run.group(0).unwrap();
        let short = group.graph(5, 77);
        assert_eq!(short.columns, vec![10, 10, 10, 10, 0, 30]);
        assert_eq!(short.marks, vec![4]);
        let packed = group.graph(5, 2);
        assert_eq!(packed.columns, vec![10, 13]);
        assert_eq!(packed.marks, vec![1]);

        let mut long = timed("Gilgamesh", 1000, Some(1700));
        for second in 1000..=1700 {
            long.add_damage(second, 100);
        }
        let run = Run {
            fights: vec![long],
            ..Default::default()
        };
        let graph = run.group(0).unwrap().graph(0, 77);
        assert!(graph.columns.len() <= 77);
        assert!(graph.columns.iter().all(|&column| column == 100));
        assert_eq!(graph.marks.len(), 0);
    }

    #[test]
    fn taken_graph_reads_its_own_series() {
        let mut fight = timed("Yuki", 0, Some(3));
        fight.add_damage(0, 500);
        fight.add_taken(1, 40);
        fight.add_taken(1, 2);
        fight.add_taken(3, 9);
        assert_eq!(fight.taken_series, vec![0, 42, 0, 9]);
        let run = Run {
            fights: vec![fight],
            ..Default::default()
        };
        let group = run.group(0).unwrap();
        assert_eq!(group.taken_graph(3, 77).columns, vec![0, 42, 0, 9]);
        assert_eq!(group.graph(3, 77).columns, vec![500, 0, 0, 0]);
    }

    #[test]
    fn graph_of_fresh_fight_has_one_column() {
        let run = Run {
            fights: vec![timed("Nan", 50, None)],
            ..Default::default()
        };
        assert_eq!(run.group(0).unwrap().graph(50, 77).columns, vec![0]);
        assert_eq!(run.group(0).unwrap().graph(10, 77).columns, vec![0]);
    }
}
