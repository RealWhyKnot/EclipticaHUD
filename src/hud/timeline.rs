use crate::game::run::{BossFight, Run, TakenEntry, TargetEntry, is_next_phase};
use crate::game::state::GameState;
use std::collections::VecDeque;

pub(crate) const ROW_HEIGHT: i32 = 24;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Filter {
    #[default]
    All,
    Damage,
    Targets,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Row<'entry> {
    Hit(&'entry TakenEntry),
    Target(&'entry TargetEntry),
    Fight(&'entry BossFight),
    Death { timestamp: u64, sequence: u64 },
}

impl Row<'_> {
    fn key(&self) -> (u64, u64) {
        match self {
            Row::Hit(hit) => (hit.timestamp, hit.sequence),
            Row::Target(target) => (target.timestamp, target.sequence),
            Row::Fight(fight) => (fight.start_timestamp, 0),
            Row::Death {
                timestamp,
                sequence,
            } => (*timestamp, *sequence),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Source<'data> {
    pub fights: &'data [BossFight],
    pub hits: &'data VecDeque<TakenEntry>,
    pub targets: &'data VecDeque<TargetEntry>,
    pub deaths: &'data VecDeque<(u64, u64)>,
}

pub(crate) fn live(game_state: &GameState) -> Option<Source<'_>> {
    game_state.live_run().map(|run| Source {
        fights: &run.fights,
        hits: &game_state.taken,
        targets: &game_state.history,
        deaths: &game_state.deaths_log,
    })
}

pub(crate) fn of_run(run: &Run) -> Source<'_> {
    Source {
        fights: &run.fights,
        hits: &run.hits,
        targets: &run.targets,
        deaths: &run.death_log,
    }
}

pub(crate) fn timeline(source: Option<Source<'_>>, filter: Filter) -> Vec<Row<'_>> {
    let Some(source) = source else {
        return Vec::new();
    };
    let mut hits = source.hits.iter().rev().peekable();
    let mut targets = source.targets.iter().rev().peekable();
    let mut deaths = source.deaths.iter().rev().peekable();
    let starts: Vec<&BossFight> = source
        .fights
        .iter()
        .enumerate()
        .filter(|(index, fight)| {
            *index == 0 || !is_next_phase(&source.fights[index - 1], &fight.name)
        })
        .map(|(_, fight)| fight)
        .collect();
    let mut fights = starts.iter().rev().copied().peekable();
    let mut out = Vec::with_capacity(source.hits.len() + source.targets.len() + 8);
    loop {
        let hit = (filter != Filter::Targets)
            .then(|| hits.peek().map(|entry| Row::Hit(entry)))
            .flatten();
        let target = (filter != Filter::Damage)
            .then(|| targets.peek().map(|entry| Row::Target(entry)))
            .flatten();
        let fight = fights.peek().map(|entry| Row::Fight(entry));
        let death = (filter != Filter::Targets)
            .then(|| {
                deaths.peek().map(|(timestamp, sequence)| Row::Death {
                    timestamp: *timestamp,
                    sequence: *sequence,
                })
            })
            .flatten();
        let pick = [hit, target, fight, death]
            .into_iter()
            .flatten()
            .max_by_key(Row::key);
        let Some(row) = pick else { break };
        match row {
            Row::Hit(_) => {
                hits.next();
            }
            Row::Target(_) => {
                targets.next();
            }
            Row::Fight(_) => {
                fights.next();
            }
            Row::Death { .. } => {
                deaths.next();
            }
        }
        out.push(row);
    }
    let mut result = Vec::with_capacity(out.len());
    for index in 0..out.len() {
        let is_separator = matches!(out[index], Row::Fight(_));
        let has_previous_event = index > 0 && !matches!(out[index - 1], Row::Fight(_));
        if !is_separator || has_previous_event {
            result.push(out[index]);
        }
    }
    result
}

pub(crate) fn content_height(rows: usize) -> i32 {
    crate::numeric::to_i32(rows) * ROW_HEIGHT
}

pub(crate) fn max_scroll(rows: usize, view_height: i32) -> f32 {
    crate::numeric::to_f32((content_height(rows) - view_height).max(0))
}

pub(crate) fn thumb(rows: usize, view_height: i32, scroll: f32) -> Option<(i32, i32)> {
    let content = content_height(rows);
    if content <= view_height {
        return None;
    }
    let height = crate::numeric::to_i32(
        i64::from(view_height) * i64::from(view_height) / i64::from(content),
    )
    .clamp(24, view_height);
    let max = max_scroll(rows, view_height);
    let top = crate::numeric::to_i32(
        crate::numeric::to_f32(view_height - height) * (scroll / max).clamp(0.0, 1.0),
    );
    Some((top, height))
}

pub(crate) fn drag_scroll(rows: usize, view_height: i32, start_scroll: f32, offset_y: i32) -> f32 {
    let Some((_, height)) = thumb(rows, view_height, start_scroll) else {
        return 0.0;
    };
    let range = crate::numeric::to_f32((view_height - height).max(1));
    (start_scroll + crate::numeric::to_f32(offset_y) * max_scroll(rows, view_height) / range)
        .clamp(0.0, max_scroll(rows, view_height))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(game_state: &mut GameState, timestamp: &str, message: &str) {
        game_state.feed(&format!("2026.09.08 {timestamp} Debug      -  {message}"));
    }

    fn built() -> GameState {
        let mut game_state = GameState::default();
        feed(
            &mut game_state,
            "10:00:00",
            "damage has been taken: 1, from source: ",
        );
        feed(
            &mut game_state,
            "10:00:05",
            "ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0",
        );
        feed(
            &mut game_state,
            "10:00:05",
            "ownership of Yuki transferred to Alice",
        );
        feed(
            &mut game_state,
            "10:00:05",
            "damage has been taken: 7, from source: (Yuki) frostBeam",
        );
        feed(
            &mut game_state,
            "10:00:09",
            "ownership of Yuki transferred to Bob",
        );
        feed(
            &mut game_state,
            "10:00:12",
            "Local controller dead, switching off.",
        );
        feed(
            &mut game_state,
            "10:00:20",
            "Boss Yuki dead, personal damage dealt: ",
        );
        feed(&mut game_state, "10:00:20", "STRIKE DMG: 10");
        feed(&mut game_state, "10:00:20", "NON-STRIKE DMG: 0");
        feed(
            &mut game_state,
            "10:01:00",
            "ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0",
        );
        game_state
    }

    fn shape(rows: &[Row]) -> String {
        rows.iter()
            .map(|row| match row {
                Row::Hit(hit) => format!("h{}", hit.amount),
                Row::Target(target) => format!("t{}", target.player),
                Row::Fight(fight) => format!("f{}", fight.name),
                Row::Death { .. } => "d".to_string(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn timeline_newest_first_ties_by_seq() {
        let game_state = built();
        assert_eq!(
            shape(&timeline(live(&game_state), Filter::All)),
            "tBob h7 tAlice fYuki h1"
        );
    }

    #[test]
    fn timeline_filters() {
        let game_state = built();
        assert_eq!(
            shape(&timeline(live(&game_state), Filter::Damage)),
            "h7 fYuki h1"
        );
        assert_eq!(
            shape(&timeline(live(&game_state), Filter::Targets)),
            "tBob tAlice fYuki"
        );
    }

    #[test]
    fn timeline_is_scoped_to_one_run() {
        let mut game_state = built();
        feed(&mut game_state, "10:02:00", "ECLIPTICA - now in lobby");
        assert!(timeline(live(&game_state), Filter::All).is_empty());
        assert_eq!(
            shape(&timeline(Some(of_run(&game_state.runs[0])), Filter::All)),
            "tBob h7 tAlice fYuki h1"
        );
        feed(
            &mut game_state,
            "10:05:00",
            "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Blade",
        );
        feed(
            &mut game_state,
            "10:05:01",
            "damage has been taken: 9, from source: ",
        );
        assert_eq!(shape(&timeline(live(&game_state), Filter::All)), "h9");
        assert_eq!(
            shape(&timeline(
                Some(of_run(&game_state.runs[0])),
                Filter::Targets
            )),
            "tBob tAlice fYuki"
        );
        assert!(timeline(None, Filter::All).is_empty());
    }

    #[test]
    fn timeline_drops_empty_separators() {
        let mut game_state = GameState::default();
        feed(
            &mut game_state,
            "10:00:05",
            "ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0",
        );
        assert!(timeline(live(&game_state), Filter::All).is_empty());
        game_state.log_rotated();
        feed(
            &mut game_state,
            "11:00:00",
            "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0",
        );
        feed(
            &mut game_state,
            "11:00:01",
            "damage has been taken: 3, from source: ",
        );
        assert_eq!(shape(&timeline(live(&game_state), Filter::All)), "h3 fNan");
    }

    #[test]
    fn scroll_maths() {
        assert_eq!(max_scroll(3, 480), 0.0);
        assert_eq!(
            max_scroll(40, 480),
            crate::numeric::to_f32(40 * ROW_HEIGHT - 480)
        );
        assert_eq!(thumb(3, 480, 0.0), None);
        let (top, height) = thumb(40, 480, 0.0).unwrap();
        assert_eq!((top, height), (0, 480 * 480 / (40 * ROW_HEIGHT)));
        let (top, _) = thumb(40, 480, max_scroll(40, 480)).unwrap();
        assert_eq!(top, 480 - height);
        let (_, height) = thumb(5000, 480, 0.0).unwrap();
        assert_eq!(height, 24);
        assert_eq!(drag_scroll(3, 480, 0.0, 50), 0.0);
        let full = drag_scroll(40, 480, 0.0, 480);
        assert_eq!(full, max_scroll(40, 480));
        assert_eq!(drag_scroll(40, 480, full, -1000), 0.0);
    }
}
