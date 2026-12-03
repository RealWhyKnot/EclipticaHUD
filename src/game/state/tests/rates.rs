use super::*;

#[test]
fn dps_windows() {
    let mut game_state = GameState::default();
    let start = split_line(&format!("{LINE_PREFIX}Dealing 100 STRIKE damage"))
        .unwrap()
        .timestamp;
    game_state.feed(&format!(
        "{LINE_PREFIX}ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.1"
    ));
    game_state.feed(&format!("{LINE_PREFIX}Dealing 100 STRIKE damage"));
    game_state.feed(&format!("{LINE_PREFIX}Dealing 50 STRIKE damage"));
    assert_eq!(game_state.fight_damage, 150);
    assert_eq!(game_state.rolling_dps(start), 150);
    assert_eq!(game_state.rolling_dps(start + 2), 50);
    assert_eq!(game_state.rolling_dps(start + 9), 15);
    assert_eq!(game_state.rolling_dps(start + 10), 0);
    assert_eq!(game_state.rolling_dps(start + 60), 0);
    let mut short = GameState {
        window: 3,
        ..Default::default()
    };
    short.feed(&format!("{LINE_PREFIX}Dealing 90 STRIKE damage"));
    assert_eq!(short.rolling_dps(start + 2), 30);
    assert_eq!(short.rolling_dps(start + 3), 0);
    assert_eq!(game_state.fight_dps(start + 10), 15);
    game_state.feed(&format!(
        "{LINE_PREFIX}Boss Kakarot dead, personal damage dealt: "
    ));
    assert!(game_state.boss.is_none());
    assert_eq!(game_state.fight_dps(start + 10), 0);
}

fn tally(who: &str, attack: &str, total: u64, hits: u32) -> Tally {
    Tally {
        who: who.into(),
        attack: attack.into(),
        total,
        hits,
    }
}

fn yuki_fight() -> (GameState, u64) {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "12:00:00",
        "damage has been taken: 5, from source: attack_Spit",
    );
    feed_at(
        &mut game_state,
        "12:00:10",
        "ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0",
    );
    feed_at(
        &mut game_state,
        "12:00:11",
        "damage has been taken: 12, from source: (Yuki) frostBeam",
    );
    feed_at(
        &mut game_state,
        "12:00:12",
        "damage has been taken: 8, from source: (Yuki) frostBeam",
    );
    feed_at(
        &mut game_state,
        "12:00:13",
        "damage has been taken: 30, from source: attack_Spit (1)",
    );
    feed_at(
        &mut game_state,
        "12:00:13",
        "damage has been taken: 0, from source: ",
    );
    let timestamp = feed_at(
        &mut game_state,
        "12:00:14",
        "damage has been taken: 10, from source: attack_Spit (2)",
    );
    (game_state, timestamp)
}

#[test]
fn taken_outside_a_fight_is_not_counted() {
    let mut game_state = GameState::default();
    let start = feed_at(
        &mut game_state,
        "12:00:00",
        "damage has been taken: 5, from source: attack_Spit",
    );
    assert_eq!(game_state.rolling_taken(start), 0);
    assert_eq!(game_state.fight_taken, 0);
    assert_eq!(game_state.fight_hits, 0);
}

#[test]
fn taken_aggregates_current_fight() {
    let (mut game_state, timestamp) = yuki_fight();
    assert_eq!(game_state.rolling_taken(timestamp), 12);
    assert_eq!(game_state.fight_taken, 60);
    assert_eq!(game_state.fight_hits, 4);
    assert_eq!(game_state.fight_max_hit, 30);
    assert_eq!(game_state.fight_taken_rate(timestamp + 6), 6);
    let expected = vec![
        tally("Yuki", "Frost Beam", 20, 2),
        tally("enemy", "Spit", 40, 2),
    ];
    assert_eq!(game_state.fight_attacks, expected);
    assert_eq!(game_state.runs[0].fights[0].taken, 60);
    assert_eq!(game_state.runs[0].fights[0].hits, 4);
    assert_eq!(game_state.runs[0].fights[0].attacks, expected);
}

#[test]
fn taken_carries_into_the_next_phase_and_resets_on_a_new_boss() {
    let (mut game_state, timestamp) = yuki_fight();
    feed_at(
        &mut game_state,
        "12:01:00",
        "ECLIPTICA - now fighting boss: YukiPhase2(Clone) on phase: 0",
    );
    feed_at(
        &mut game_state,
        "12:01:01",
        "damage has been taken: 1, from source: (Yuki) frostBeam",
    );
    assert_eq!(game_state.fight_taken, 61);
    assert_eq!(game_state.fight_hits, 5);
    assert_eq!(game_state.runs[0].fights[1].taken, 1);
    assert_eq!(
        game_state.runs[0].fights[1].attacks,
        vec![tally("Yuki", "Frost Beam", 1, 1)]
    );
    let merged = merge_tallies(
        game_state.runs[0]
            .fights
            .iter()
            .map(|fight| fight.attacks.as_slice()),
    );
    assert_eq!(
        merged,
        vec![
            tally("Yuki", "Frost Beam", 21, 3),
            tally("enemy", "Spit", 40, 2)
        ]
    );
    feed_at(
        &mut game_state,
        "12:05:00",
        "ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0",
    );
    assert_eq!(game_state.fight_taken, 0);
    assert_eq!(game_state.fight_hits, 0);
    assert_eq!(game_state.fight_max_hit, 0);
    assert_eq!(game_state.fight_attacks.len(), 0);
    assert_eq!(game_state.fight_taken_rate(timestamp + 6), 0);
    assert_eq!(game_state.taken.len(), 6);
    let sequences: Vec<u64> = game_state
        .taken
        .iter()
        .map(|entry| entry.sequence)
        .collect();
    assert!(sequences.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn taken_and_history_cap() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "12:00:00",
        "ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0",
    );
    for _ in 0..600 {
        feed_at(
            &mut game_state,
            "12:00:01",
            "damage has been taken: 1, from source: ",
        );
        feed_at(
            &mut game_state,
            "12:00:01",
            "ownership of Yuki transferred to Alice",
        );
    }
    assert_eq!(game_state.taken.len(), 500);
    assert_eq!(game_state.history.len(), 500);
    assert_eq!(game_state.fight_hits, 600);
    game_state.log_rotated();
    assert!(game_state.taken.is_empty());
    assert_eq!(game_state.fight_attacks.len(), 0);
}
