use super::*;

#[test]
fn token_spawns_per_level() {
    let mut game_state = GameState::default();
    for _ in 0..3 {
        feed_at(&mut game_state, "08:18:01", "spawn token, False, 0");
    }
    feed_at(
        &mut game_state,
        "08:18:01",
        "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Spellhammer",
    );
    assert_eq!(game_state.level_tokens, vec![(false, 0); 3]);
    feed_at(
        &mut game_state,
        "08:19:00",
        "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Spellhammer",
    );
    assert_eq!(game_state.level_tokens.len(), 3);
    feed_at(&mut game_state, "08:46:50", "spawn token, True, 35");
    feed_at(&mut game_state, "08:46:50", "spawn token, True, 55");
    feed_at(
        &mut game_state,
        "08:46:50",
        "ECLIPTICA - now in stage: Stage_GMFuncFlat on phase: 0.06 as class: Spellhammer",
    );
    assert_eq!(game_state.level_tokens, vec![(true, 35), (true, 55)]);
    feed_at(&mut game_state, "08:50:00", "ECLIPTICA - now in lobby");
    assert_eq!(game_state.level_tokens.len(), 0);
}

#[test]
fn tokens_count_session_saves_until_boss() {
    let mut game_state = GameState::default();
    assert_eq!(game_state.tokens_shown(), None);
    spawn_level(&mut game_state, "04:02:02", HALL);
    assert_eq!(game_state.tokens_shown(), Some((0, 3)));
    feed_at(&mut game_state, "04:02:26", SAVE);
    assert_eq!(game_state.tokens_shown(), Some((1, 3)));
    feed_at(&mut game_state, "04:02:30", SAVE);
    feed_at(&mut game_state, "04:03:24", SAVE);
    assert_eq!(game_state.tokens_shown(), Some((3, 3)));
    feed_at(&mut game_state, "04:03:53", SAVE);
    assert_eq!(game_state.tokens_shown(), Some((3, 3)));
    feed_at(
        &mut game_state,
        "04:03:57",
        "ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0",
    );
    assert_eq!(game_state.tokens_got, 3);
    feed_at(
        &mut game_state,
        "04:06:56",
        "Boss Kakarot dead, personal damage dealt: ",
    );
    feed_at(&mut game_state, "04:06:58", SAVE);
    assert_eq!(game_state.tokens_shown(), Some((3, 3)));
    feed_at(
        &mut game_state,
        "04:07:04",
        "ECLIPTICA - now in intermission",
    );
    feed_at(&mut game_state, "04:07:27", SAVE);
    assert_eq!(game_state.tokens_got, 3);
    assert_eq!(game_state.tokens_shown(), None);
    spawn_level(
        &mut game_state,
        "04:07:56",
        "ECLIPTICA - now in stage: Stage_GMFuncFlat on phase: 0.06 as class: Spellhammer",
    );
    assert_eq!(game_state.tokens_shown(), Some((0, 3)));
}

#[test]
fn skipped_token_and_boss_save() {
    let mut game_state = GameState::default();
    spawn_level(&mut game_state, "04:28:53", HALL);
    feed_at(&mut game_state, "04:29:16", SAVE);
    feed_at(&mut game_state, "04:29:19", SAVE);
    feed_at(&mut game_state, "04:31:38", SAVE);
    assert_eq!(game_state.tokens_shown(), Some((3, 3)));
    feed_at(
        &mut game_state,
        "04:31:42",
        "ECLIPTICA - now fighting boss: FlyLord(Clone) on phase: 0.12",
    );
    assert_eq!(game_state.tokens_shown(), Some((2, 3)));
    feed_at(
        &mut game_state,
        "04:34:35",
        "ECLIPTICA - now fighting boss: FlyLordPhase2(Clone) on phase: 0.12",
    );
    assert_eq!(game_state.tokens_shown(), Some((2, 3)));
}

#[test]
fn last_save_before_the_boss_is_the_summon() {
    let mut game_state = GameState::default();
    spawn_level(&mut game_state, "05:00:00", HALL);
    feed_at(&mut game_state, "05:00:10", SAVE);
    feed_at(&mut game_state, "05:02:56", SAVE);
    assert_eq!(game_state.tokens_shown(), Some((2, 3)));
    feed_at(
        &mut game_state,
        "05:03:00",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0",
    );
    assert_eq!(game_state.tokens_shown(), Some((1, 3)));
}

#[test]
fn alert_when_enemies_clear_with_tokens_missing() {
    let mut game_state = GameState::default();
    for id in 0..20 {
        feed_at(
            &mut game_state,
            "01:09:09",
            &format!("Retiring Enemy POOL ID{id}"),
        );
    }
    spawn_level(&mut game_state, "01:09:15", HALL);
    for id in 0..20 {
        feed_at(
            &mut game_state,
            "01:09:15",
            &format!("Retiring Enemy POOL ID{id}"),
        );
    }
    let pool = [
        ("01:09:24", "Initializing Enemy POOL ID0 as ENEMY ID 1"),
        ("01:09:47", "Initializing Enemy POOL ID1 as ENEMY ID 0"),
        ("01:09:51", "Retiring Enemy POOL ID0"),
        ("01:09:51", "Initializing Enemy POOL ID0 as ENEMY ID 0"),
        ("01:09:59", "Initializing Enemy POOL ID2 as ENEMY ID 2"),
        ("01:10:05", "Retiring Enemy POOL ID0"),
        ("01:10:11", "Initializing Enemy POOL ID0 as ENEMY ID 0"),
        ("01:10:13", "Retiring Enemy POOL ID1"),
        ("01:10:29", "Retiring Enemy POOL ID0"),
    ];
    for (time, line) in pool {
        feed_at(&mut game_state, time, line);
    }
    assert_eq!(game_state.token_alerts, 0);
    assert_eq!(game_state.stage_clear(), None);
    let clear = feed_at(&mut game_state, "01:10:34", "Retiring Enemy POOL ID2");
    assert_eq!(game_state.stage_clear(), Some(clear));
    assert_eq!(game_state.stage_secs(clear + 600), 79);
    assert_eq!(game_state.token_alerts, 0);
    game_state.poll_token_alert(clear + TOKEN_ALERT_SECS - 1);
    assert_eq!(game_state.token_alerts, 0);
    feed_at(&mut game_state, "01:10:42", "unrelated line");
    assert_eq!(game_state.token_alerts, 1);
    for time in ["01:10:47", "01:10:50", "01:10:52"] {
        feed_at(&mut game_state, time, SAVE);
    }
    assert_eq!(game_state.tokens_missing(), None);
    feed_at(
        &mut game_state,
        "01:11:00",
        "Initializing Enemy POOL ID5 as ENEMY ID 0",
    );
    feed_at(&mut game_state, "01:11:05", "Retiring Enemy POOL ID5");
    assert_eq!(game_state.token_alerts, 1);
}

fn hall_with_pool(game_state: &mut GameState) {
    feed_at(game_state, "13:39:50", RESET);
    spawn_level(game_state, "13:40:02", HALL);
    for id in 0..20 {
        feed_at(
            game_state,
            "13:40:02",
            &format!("Retiring Enemy POOL ID{id}"),
        );
    }
}

#[test]
fn no_alert_when_the_next_enemy_spawns_soon_after_a_clear() {
    let mut game_state = GameState::default();
    hall_with_pool(&mut game_state);
    feed_at(
        &mut game_state,
        "13:40:12",
        "Initializing Enemy POOL ID0 as ENEMY ID 3",
    );
    let clear = feed_at(&mut game_state, "13:40:24", "Retiring Enemy POOL ID0");
    assert_eq!(game_state.stage_clear(), Some(clear));
    feed_at(
        &mut game_state,
        "13:40:25",
        "Initializing Enemy POOL ID0 as ENEMY ID 1",
    );
    game_state.poll_token_alert(clear + 60);
    assert_eq!(game_state.token_alerts, 0);
    feed_at(
        &mut game_state,
        "13:40:28",
        "Initializing Enemy POOL ID1 as ENEMY ID 1",
    );
    feed_at(&mut game_state, "13:40:35", "Retiring Enemy POOL ID1");
    let clear = feed_at(&mut game_state, "13:41:11", "Retiring Enemy POOL ID0");
    feed_at(
        &mut game_state,
        "13:41:18",
        "Initializing Enemy POOL ID0 as ENEMY ID 2",
    );
    feed_at(&mut game_state, "13:41:30", "unrelated line");
    assert_eq!(game_state.token_alerts, 0);
    let last = feed_at(&mut game_state, "13:41:40", "Retiring Enemy POOL ID0");
    assert!(last > clear);
    feed_at(&mut game_state, "13:41:47", "unrelated line");
    assert_eq!(game_state.token_alerts, 0);
    feed_at(&mut game_state, "13:41:48", "unrelated line");
    assert_eq!(game_state.token_alerts, 1);
    feed_at(&mut game_state, "13:42:30", "unrelated line");
    assert_eq!(game_state.token_alerts, 1);
}

#[test]
fn no_alert_when_tokens_are_picked_up_before_it_is_due() {
    let mut game_state = GameState::default();
    hall_with_pool(&mut game_state);
    feed_at(&mut game_state, "13:40:10", SAVE);
    feed_at(
        &mut game_state,
        "13:40:12",
        "Initializing Enemy POOL ID0 as ENEMY ID 3",
    );
    let clear = feed_at(&mut game_state, "13:40:30", "Retiring Enemy POOL ID0");
    for time in ["13:40:33", "13:40:36"] {
        feed_at(&mut game_state, time, SAVE);
    }
    assert_eq!(game_state.tokens_missing(), None);
    game_state.poll_token_alert(clear + 60);
    assert_eq!(game_state.token_alerts, 0);
}

#[test]
fn a_summon_after_a_clear_keeps_the_alert() {
    let mut game_state = GameState::default();
    hall_with_pool(&mut game_state);
    feed_at(
        &mut game_state,
        "13:40:12",
        "Initializing Enemy POOL ID0 as ENEMY ID 3",
    );
    let clear = feed_at(&mut game_state, "13:40:24", "Retiring Enemy POOL ID0");
    feed_at(
        &mut game_state,
        "13:40:30",
        "Initializing Enemy POOL ID4 as ENEMY ID 9",
    );
    game_state.poll_token_alert(clear + 60);
    assert_eq!(game_state.token_alerts, 0);
    feed_at(
        &mut game_state,
        "13:40:30",
        "[Behaviour] No targets to encode on Neko3(Clone)",
    );
    assert_eq!(game_state.stage_clear(), Some(clear));
    game_state.poll_token_alert(clear + TOKEN_ALERT_SECS);
    assert_eq!(game_state.token_alerts, 1);
}
