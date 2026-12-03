use super::*;
use crate::game::state::apply::ROSTER_LIMIT;

const JOIN_FIRST_INSTANCE: &str = "[Behaviour] Joining wrld_0fb88df3-2057-4c2f-8e06-e948864378fd:98473~hidden(usr_4e64)~region(use)";
const JOIN_SECOND_INSTANCE: &str = "[Behaviour] Joining wrld_0fb88df3-2057-4c2f-8e06-e948864378fd:11111~hidden(usr_4e64)~region(use)";
const ENTER: &str = "[Behaviour] Entering Room: Ecliptica - Demo Playtest";

fn names(game_state: &GameState) -> Vec<(&str, &str)> {
    game_state
        .roster
        .iter()
        .map(|(user_id, name)| (user_id.as_str(), name.as_str()))
        .collect()
}

#[test]
fn own_user_id_is_kept() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "08:00:00",
        "User Authenticated: Be\u{430}r (Hands) (usr_4e64-aa)",
    );
    assert_eq!(game_state.me.as_deref(), Some("Be\u{430}r (Hands)"));
    assert_eq!(game_state.me_user_id.as_deref(), Some("usr_4e64-aa"));
    feed_at(&mut game_state, "08:00:01", "[Behaviour] OnLeftRoom");
    assert_eq!(game_state.me_user_id.as_deref(), Some("usr_4e64-aa"));
}

#[test]
fn roster_follows_joins_and_leaves() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "08:00:00", ENTER);
    feed_at(&mut game_state, "08:00:00", JOIN_FIRST_INSTANCE);
    let sequence = game_state.roster_sequence;
    feed_at(
        &mut game_state,
        "08:00:01",
        "[Behaviour] OnPlayerJoined WhyKnot (usr_1)",
    );
    feed_at(
        &mut game_state,
        "08:00:02",
        "[Behaviour] OnPlayerJoined Be\u{430}r (Hands) (usr_2)",
    );
    assert_eq!(
        names(&game_state),
        [("usr_1", "WhyKnot"), ("usr_2", "Be\u{430}r (Hands)")]
    );
    assert!(game_state.roster_sequence > sequence);
    let sequence = game_state.roster_sequence;
    feed_at(
        &mut game_state,
        "08:00:03",
        "[Behaviour] OnPlayerJoined WhyKnot (usr_1)",
    );
    assert_eq!(game_state.roster_sequence, sequence);
    feed_at(
        &mut game_state,
        "08:00:03",
        "[Behaviour] OnPlayerJoined NewName (usr_1)",
    );
    assert_eq!(names(&game_state)[0], ("usr_1", "NewName"));
    assert!(game_state.roster_sequence > sequence);
    feed_at(&mut game_state, "08:00:04", "[Behaviour] OnPlayerLeftRoom");
    assert_eq!(game_state.roster.len(), 2);
    feed_at(
        &mut game_state,
        "08:00:04",
        "[Behaviour] OnPlayerLeft NewName (usr_1)",
    );
    assert_eq!(names(&game_state), [("usr_2", "Be\u{430}r (Hands)")]);
    let sequence = game_state.roster_sequence;
    feed_at(
        &mut game_state,
        "08:00:05",
        "[Behaviour] OnPlayerLeft Ghost (usr_9)",
    );
    assert_eq!(game_state.roster_sequence, sequence);
    assert_eq!(game_state.roster.len(), 1);
}

#[test]
fn roster_clears_on_left_room_and_new_location() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "08:00:00", ENTER);
    feed_at(&mut game_state, "08:00:00", JOIN_FIRST_INSTANCE);
    feed_at(
        &mut game_state,
        "08:00:01",
        "[Behaviour] OnPlayerJoined A (usr_1)",
    );
    feed_at(&mut game_state, "08:00:02", JOIN_FIRST_INSTANCE);
    assert_eq!(game_state.roster.len(), 1);
    feed_at(&mut game_state, "08:00:03", JOIN_SECOND_INSTANCE);
    assert_eq!(game_state.roster.len(), 0);
    feed_at(
        &mut game_state,
        "08:00:04",
        "[Behaviour] OnPlayerJoined B (usr_2)",
    );
    feed_at(&mut game_state, "08:00:05", "[Behaviour] OnLeftRoom");
    assert_eq!(game_state.roster.len(), 0);
    assert_eq!(game_state.location, None);
    feed_at(
        &mut game_state,
        "08:00:05",
        "[Behaviour] OnPlayerLeft B (usr_2)",
    );
    feed_at(&mut game_state, "08:00:06", ENTER);
    feed_at(&mut game_state, "08:00:06", JOIN_FIRST_INSTANCE);
    feed_at(
        &mut game_state,
        "08:00:07",
        "[Behaviour] OnPlayerJoined C (usr_3)",
    );
    assert_eq!(names(&game_state), [("usr_3", "C")]);
    feed_at(
        &mut game_state,
        "08:00:08",
        "[Behaviour] Entering Room: Sky Dream",
    );
    assert_eq!(game_state.roster.len(), 0);
    feed_at(
        &mut game_state,
        "08:00:09",
        "[Behaviour] OnPlayerJoined D (usr_4)",
    );
    game_state.log_rotated();
    assert_eq!(game_state.roster.len(), 0);
}

#[test]
fn roster_is_bounded() {
    let mut game_state = GameState::default();
    for index in 0..ROSTER_LIMIT + 50 {
        feed_at(
            &mut game_state,
            "08:00:00",
            &format!("[Behaviour] OnPlayerJoined P{index} (usr_{index})"),
        );
    }
    assert_eq!(game_state.roster.len(), ROSTER_LIMIT);
    feed_at(
        &mut game_state,
        "08:00:01",
        "[Behaviour] OnPlayerLeft P0 (usr_0)",
    );
    feed_at(
        &mut game_state,
        "08:00:01",
        "[Behaviour] OnPlayerJoined Late (usr_late)",
    );
    assert_eq!(game_state.roster.last().unwrap().1, "Late");
}

#[test]
fn relay_damage_is_the_live_fight_total() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "08:00:00", ENTER);
    feed_at(&mut game_state, "08:00:00", JOIN_FIRST_INSTANCE);
    feed_at(&mut game_state, "08:00:01", HALL);
    feed_at(&mut game_state, "08:00:02", "Dealing 50 STRIKE damage");
    assert_eq!(game_state.relay_damage(), None);
    feed_at(
        &mut game_state,
        "08:01:00",
        "ECLIPTICA - now fighting boss: DarkMouth(Clone) on phase: 0",
    );
    assert_eq!(game_state.relay_damage(), Some((0, 0)));
    feed_at(&mut game_state, "08:01:01", "Dealing 100 STRIKE damage");
    feed_at(&mut game_state, "08:01:02", "Dealing 7 NON-STRIKE damage");
    feed_at(
        &mut game_state,
        "08:01:03",
        "damage has been taken: 12, from source: (DarkMouth) attack_Bite",
    );
    assert_eq!(game_state.relay_damage(), Some((107, 12)));
    feed_at(
        &mut game_state,
        "08:01:10",
        "Boss DarkMouth dead, personal damage dealt: ",
    );
    assert_eq!(game_state.relay_damage(), Some((107, 12)));
    assert_eq!(game_state.fight_damage, 107);
}
