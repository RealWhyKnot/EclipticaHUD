use super::{GameState, Mode};
use crate::game::run::{Borrowed, BossFight};

pub(crate) const MAX_MARKS: usize = 24;
const SLACK: u64 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mark {
    pub is_boss: bool,
    pub name: String,
    pub start: u64,
    pub end: Option<u64>,
    pub is_killed: bool,
    pub is_lost: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Summary {
    pub start: u64,
    pub stages: Option<u32>,
    pub marks: Vec<Mark>,
}

fn mark(is_boss: bool, fight: &BossFight) -> Mark {
    Mark {
        is_boss,
        name: fight.name.clone(),
        start: fight.start_timestamp,
        end: fight.end_timestamp,
        is_killed: is_boss && fight.kill.is_some() && !fight.is_lost,
        is_lost: is_boss && fight.is_lost,
    }
}

fn record(mark: &Mark, end: u64) -> BossFight {
    BossFight {
        name: mark.name.clone(),
        start_timestamp: mark.start,
        end_timestamp: Some(mark.end.unwrap_or(end).max(mark.start)),
        kill: mark.is_killed.then_some((0, 0)),
        is_lost: mark.is_lost,
        is_missed: true,
        ..Default::default()
    }
}

impl GameState {
    pub(crate) fn summary(&self) -> Option<Summary> {
        let run = self.live_run()?;
        let open = (self.stage_stats.start_timestamp != 0).then_some(&self.stage_stats);
        let mut marks: Vec<Mark> = run
            .stages
            .iter()
            .chain(open)
            .map(|stage| mark(false, stage))
            .chain(run.fights.iter().map(|fight| mark(true, fight)))
            .collect();
        marks.sort_by_key(|entry| entry.start);
        let excess = marks.len().saturating_sub(MAX_MARKS);
        marks.drain(..excess);
        Some(Summary {
            start: run.start_timestamp,
            stages: run.stage_count(open.is_some()),
            marks,
        })
    }

    fn first_mark(&self) -> Option<Mark> {
        let run = self.live_run()?;
        let open = (self.stage_stats.start_timestamp != 0).then_some(&self.stage_stats);
        let stage = run
            .stages
            .iter()
            .chain(open)
            .map(|stats| mark(false, stats));
        let fight = run.fights.iter().map(|boss_fight| mark(true, boss_fight));
        stage.chain(fight).min_by_key(|entry| entry.start)
    }

    pub(crate) fn catch_up(&mut self, summary: &Summary) -> Option<bool> {
        if summary.marks.is_empty()
            || summary
                .marks
                .windows(2)
                .any(|pair| pair[0].start > pair[1].start)
        {
            return Some(false);
        }
        let first_kept = match self.first_mark() {
            Some(first) => {
                let same = |mark: &Mark| {
                    mark.is_boss == first.is_boss
                        && mark.name == first.name
                        && mark.start <= first.start + SLACK
                        && mark.end.is_none_or(|end| end + SLACK >= first.start)
                };
                summary.marks.iter().rposition(same)?
            }
            None if self.live_run().is_some() => return None,
            None => {
                if self.mode != Mode::Intermission
                    || summary.marks.iter().any(|mark| mark.end.is_none())
                {
                    return None;
                }
                self.open_run(summary.start).borrowed = Some(Borrowed {
                    start_timestamp: None,
                    skipped: None,
                });
                summary.marks.len()
            }
        };
        let earlier = &summary.marks[..first_kept];
        let run = self
            .runs
            .last_mut()
            .filter(|candidate| candidate.end_timestamp.is_none())?;
        let start = summary
            .start
            .min(earlier.first().map_or(u64::MAX, |mark| mark.start));
        let listed =
            crate::numeric::to_u32(summary.marks.iter().filter(|mark| !mark.is_boss).count());
        let skipped = summary.stages.and_then(|total| total.checked_sub(listed));
        let is_counted = run.is_from_start
            || run
                .borrowed
                .is_some_and(|borrowed| borrowed.skipped.is_some());
        let should_learn = skipped.is_some() && !is_counted;
        if earlier.is_empty() && start + SLACK >= run.start_timestamp && !should_learn {
            return Some(false);
        }
        let until = summary
            .marks
            .get(first_kept)
            .map_or(start, |mark| mark.start);
        let stages: Vec<BossFight> = earlier
            .iter()
            .filter(|mark| !mark.is_boss)
            .map(|mark| record(mark, until))
            .collect();
        let fights: Vec<BossFight> = earlier
            .iter()
            .filter(|mark| mark.is_boss)
            .map(|mark| record(mark, until))
            .collect();
        let borrowed = run.borrowed.get_or_insert(Borrowed {
            start_timestamp: Some(run.start_timestamp),
            skipped: None,
        });
        borrowed.skipped = skipped.or(borrowed.skipped);
        run.stages.splice(0..0, stages);
        run.fights.splice(0..0, fights);
        run.start_timestamp = run.start_timestamp.min(start);
        run.stage_number = run.stage_count(self.stage_stats.start_timestamp != 0);
        self.stage_number = run.stage_number;
        self.has_changed = true;
        Some(true)
    }

    pub(crate) fn should_load_history(&self) -> bool {
        match self.live_run() {
            Some(run) => {
                !run.is_from_start
                    && run
                        .borrowed
                        .is_none_or(|borrowed| borrowed.skipped.is_none())
            }
            None => self.mode == Mode::Intermission,
        }
    }

    pub(crate) fn drop_borrowed(&mut self) {
        let Some(run) = self.runs.last_mut() else {
            return;
        };
        let Some(borrowed) = run.borrowed.take() else {
            return;
        };
        run.stages.retain(|stage| !stage.is_missed);
        run.fights.retain(|fight| !fight.is_missed);
        let is_live = run.end_timestamp.is_none();
        let is_open = is_live && self.stage_stats.start_timestamp != 0;
        let own = run
            .stages
            .iter()
            .chain(&run.fights)
            .map(|fight| fight.start_timestamp)
            .chain(is_open.then_some(self.stage_stats.start_timestamp))
            .min();
        if let Some(start) = borrowed.start_timestamp.or(own) {
            run.start_timestamp = start;
        } else {
            self.runs.pop();
            self.stage_number = None;
            self.has_changed = true;
            return;
        }
        run.stage_number = run.stage_count(is_open);
        if is_live {
            self.stage_number = run.stage_number;
        }
        self.has_changed = true;
    }
}
