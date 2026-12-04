use super::*;
use crate::relay::proto::{Totals, member_hash, room_hash};
use crate::relay::{self, Link, Poll, Snapshot, Want};
use std::time::{Duration, Instant};

mod fights;
mod sharing;
mod wipes;

const FIRST_WORLD: &str = "[Behaviour] Joining wrld_0fb88df3-2057-4c2f-8e06-e948864378fd:98473~hidden(usr_me)~region(use)";
const SECOND_WORLD: &str = "[Behaviour] Joining wrld_0fb88df3-2057-4c2f-8e06-e948864378fd:11111~hidden(usr_me)~region(use)";

fn feed(app: &mut App, timestamp: &str, line: &str) {
    app.game_state
        .feed(&format!("2026.09.07 {timestamp} Debug      -  {line}"));
}

fn party_app() -> (App, Want) {
    let mut app = headless();
    feed(&mut app, "09:12:29", "User Authenticated: Me (usr_me)");
    feed(&mut app, "09:12:30", FIRST_WORLD);
    feed(
        &mut app,
        "09:12:31",
        "[Behaviour] OnPlayerJoined Me (usr_me)",
    );
    feed(
        &mut app,
        "09:12:31",
        "[Behaviour] OnPlayerJoined Alice (usr_a)",
    );
    app.set_party(true);
    let want = relay::want(
        true,
        app.game_state.location.as_deref(),
        app.game_state.me_user_id.as_deref(),
    )
    .unwrap();
    (app, want)
}

fn poll(link: Link, session: u64, snapshots: Vec<Snapshot>) -> Poll {
    Poll {
        link,
        session,
        snapshots,
        runs: Vec::new(),
    }
}

fn party_snapshot(at: Instant, want: &Want, entries: &[(&str, u64)]) -> Snapshot {
    Snapshot {
        at,
        room: want.room(),
        entries: entries
            .iter()
            .map(|(user, damage)| {
                (
                    member_hash(&want.location, user),
                    Totals::from((*damage, 0)),
                )
            })
            .collect(),
    }
}

fn rows(app: &App) -> Vec<(String, bool, bool, u64)> {
    app.party
        .pane()
        .rows
        .iter()
        .map(|row| {
            (
                row.name.clone(),
                row.is_local_player,
                row.is_live,
                row.damage,
            )
        })
        .collect()
}

fn there(name: &str, damage: u64) -> (String, bool, bool, u64) {
    (name.to_string(), false, true, damage)
}

fn gone(name: &str, damage: u64) -> (String, bool, bool, u64) {
    (name.to_string(), false, false, damage)
}

fn mine(damage: u64) -> (String, bool, bool, u64) {
    ("Me".to_string(), true, true, damage)
}
