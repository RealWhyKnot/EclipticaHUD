mod boss;
mod catchup;
mod cutscene;
mod cutscene_phases;
mod deaths;
mod enemies;
mod kills;
mod lifecycle;
mod rates;
mod roster;
mod stage;
mod tokens;

use crate::game::event::{format_clock, split_line};
use crate::game::run::{RunEnd, Tally, merge_tallies};
use crate::game::state::{GameState, Life, Mode, TOKEN_ALERT_SECS};

const LINE_PREFIX: &str = "2026.09.07 09:12:28 Debug      -  ";

fn feed_at(game_state: &mut GameState, time: &str, message: &str) -> u64 {
    game_state
        .feed(&format!("2026.09.08 {time} Debug      -  {message}"))
        .unwrap()
}

const HALL: &str =
    "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Spellhammer";

const SAVE: &str = "ECLIPTICA saving SESSION ID 2505";

const RESET: &str = "Retiring Enemy POOL ID0";

fn spawn_level(game_state: &mut GameState, time: &str, stage: &str) {
    for _ in 0..3 {
        feed_at(game_state, time, "spawn token, False, 0");
    }
    feed_at(game_state, time, stage);
}

const DEAD: &str = "Local controller dead, switching off.";

const LOBBY: &str = "ECLIPTICA - now in lobby";

fn kill_at(game_state: &mut GameState, time: &str, boss: &str, strike: u64) {
    feed_at(
        game_state,
        time,
        &format!("Boss {boss} dead, personal damage dealt: "),
    );
    feed_at(game_state, time, &format!("STRIKE DMG: {strike}"));
    feed_at(game_state, time, "NON-STRIKE DMG: 0");
}
