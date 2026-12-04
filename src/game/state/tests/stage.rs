use super::*;

#[test]
fn stage_counter() {
    const HALLOW: &str =
        "ECLIPTICA - now in stage: Stage_Hallow on phase: 0.1 as class: Spellhammer";
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:01", HALL);
    assert_eq!(game_state.stage_number, Some(1));
    assert_eq!(game_state.runs.len(), 1);
    assert_eq!(game_state.runs[0].stage_number, Some(1));
    feed_at(
        &mut game_state,
        "09:12:00",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0",
    );
    kill_at(&mut game_state, "09:15:00", "Nan", 500);
    feed_at(
        &mut game_state,
        "09:15:10",
        "ECLIPTICA - now in intermission",
    );
    assert_eq!(game_state.stage_number, Some(1));
    feed_at(&mut game_state, "09:20:00", HALLOW);
    assert_eq!(game_state.stage_number, Some(2));
    assert_eq!(game_state.runs[0].stage_number, Some(2));
    feed_at(&mut game_state, "09:20:30", HALLOW);
    assert_eq!(game_state.runs[0].stage_number, Some(2));
    feed_at(&mut game_state, "09:30:00", "ECLIPTICA - now in lobby");
    assert!(game_state.stage_number.is_none());
    assert_eq!(game_state.runs[0].stage_number, Some(2));
    game_state.log_rotated();
    assert!(game_state.stage_number.is_none());
}

#[test]
fn enemy_pool_clear_stops_the_stage_clock() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "14:13:29", RESET);
    spawn_level(&mut game_state, "14:13:32", HALL);
    let start = game_state.stage_stats.start_timestamp;
    feed_at(&mut game_state, "14:13:32", "Retiring Enemy POOL ID4");
    assert_eq!(game_state.stage_clear(), None);
    feed_at(
        &mut game_state,
        "14:13:40",
        "Initializing Enemy POOL ID1 as ENEMY ID 8",
    );
    feed_at(
        &mut game_state,
        "14:13:50",
        "Initializing Enemy POOL ID2 as ENEMY ID 8",
    );
    feed_at(&mut game_state, "14:14:10", "Dealing 580 NON-STRIKE damage");
    feed_at(&mut game_state, "14:14:20", "Retiring Enemy POOL ID1");
    assert_eq!(game_state.stage_clear(), None);
    assert_eq!(game_state.stage_secs(start + 50), 50);
    let clear = feed_at(&mut game_state, "14:14:30", "Retiring Enemy POOL ID2");
    assert_eq!(game_state.stage_clear(), Some(clear));
    assert_eq!(game_state.stage_secs(clear + 100), 58);
    assert_eq!(game_state.stage_dps(clear + 100), 10);
    feed_at(&mut game_state, "14:14:40", "Retiring Enemy POOL ID2");
    assert_eq!(game_state.stage_clear(), Some(clear));
    feed_at(
        &mut game_state,
        "14:14:45",
        "Initializing Enemy POOL ID0 as ENEMY ID 3",
    );
    assert_eq!(game_state.stage_clear(), None);
    assert_eq!(game_state.stage_secs(start + 80), 80);
    let clear = feed_at(&mut game_state, "14:14:52", "Retiring Enemy POOL ID0");
    assert_eq!(game_state.stage_secs(clear + 30), 80);
    feed_at(
        &mut game_state,
        "14:16:25",
        "Initializing Enemy POOL ID0 as ENEMY ID 47",
    );
    assert_eq!(game_state.stage_clear(), None);
    feed_at(
        &mut game_state,
        "14:16:26",
        "ECLIPTICA - now fighting boss: NX-Obsidian(Clone) on phase: 0.34",
    );
    assert_eq!(game_state.stage_clear(), None);
    assert_eq!(game_state.runs[0].stages[0].end_timestamp, Some(clear));
    feed_at(&mut game_state, "14:16:30", "Retiring Enemy POOL ID0");
    assert_eq!(game_state.stage_clear(), None);
    assert_eq!(game_state.token_alerts, 2);
}

#[test]
fn empty_class_keeps_previous() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:01", HALL);
    feed_at(
        &mut game_state,
        "09:20:00",
        "ECLIPTICA - now in stage: Stage_ProtoColony on phase: 0.1220348 as class: ",
    );
    assert_eq!(game_state.class, "Spellhammer");
    assert_eq!(game_state.runs[0].class, "Spellhammer");
    assert_eq!(game_state.stage, "ProtoColony");
}

#[test]
fn stage_stats_before_the_boss() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:01", HALL);
    assert!(game_state.is_pre_boss());
    feed_at(&mut game_state, "09:10:05", "Dealing 40 STRIKE damage");
    feed_at(
        &mut game_state,
        "09:10:06",
        "damage has been taken: 7, from source: machinegunShooter1",
    );
    feed_at(
        &mut game_state,
        "09:10:07",
        "damage has been taken: 9, from source: machinegunShooter1",
    );
    feed_at(&mut game_state, "09:10:08", DEAD);
    feed_at(
        &mut game_state,
        "09:10:30",
        "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0.05 as class: Spellhammer",
    );
    feed_at(&mut game_state, "09:10:31", "Dealing 60 STRIKE damage");
    let stats = &game_state.stage_stats;
    assert_eq!(
        (
            stats.damage,
            stats.taken,
            stats.hits,
            stats.max_hit,
            stats.deaths
        ),
        (100, 16, 2, 9, 0)
    );
    assert_eq!(stats.attacks.len(), 1);
    assert_eq!(game_state.fight_damage, 0);
    let timestamp = feed_at(&mut game_state, "09:10:41", "Dealing 0 STRIKE damage");
    assert_eq!(game_state.stage_dps(timestamp), 100 / 40);
    feed_at(
        &mut game_state,
        "09:11:01",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0.05",
    );
    assert!(!game_state.is_pre_boss());
    assert_eq!(game_state.stage_stats.start_timestamp, 0);
    let run = game_state.live_run().unwrap();
    assert_eq!(run.stages.len(), 1);
    assert_eq!(run.stages[0].end_timestamp, Some(timestamp + 20));
    assert_eq!(run.stages[0].damage, 100);
    feed_at(&mut game_state, "09:11:05", "Dealing 500 STRIKE damage");
    feed_at(
        &mut game_state,
        "09:11:06",
        "damage has been taken: 30, from source: (Nan) slam",
    );
    feed_at(
        &mut game_state,
        "09:11:07",
        "damage has been taken: 10, from source: (Nan) slam",
    );
    assert_eq!(game_state.fight_damage, 500);
    kill_at(&mut game_state, "09:12:00", "Nan", 500);
    feed_at(
        &mut game_state,
        "09:12:05",
        "ECLIPTICA - now in intermission",
    );
    let run = game_state.live_run().unwrap();
    assert_eq!(run.damage(), 600);
    assert_eq!(run.taken(), 56);
    assert_eq!(run.hit_count(), 4);
    assert_eq!(run.max_hit(), 30);
    assert_eq!(run.kills(), 1);
    assert_eq!(run.attacks().len(), 2);
    assert_eq!(run.active_secs(0), 60 + 59);
    feed_at(
        &mut game_state,
        "09:13:00",
        "ECLIPTICA - now in stage: Stage_GMFuncFlat on phase: 0.1 as class: Spellhammer",
    );
    assert_eq!(game_state.stage, "GMFuncFlat");
    assert_eq!(game_state.stage_stats.damage, 0);
    feed_at(&mut game_state, "09:13:10", "Dealing 5 STRIKE damage");
    feed_at(&mut game_state, "09:14:00", LOBBY);
    assert_eq!(game_state.runs[0].stages.len(), 2);
    assert_eq!(game_state.runs[0].stages[1].damage, 5);
    assert_eq!(game_state.stage_stats.start_timestamp, 0);
}

#[test]
fn player_summons_are_not_enemies() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "04:21:30", RESET);
    spawn_level(&mut game_state, "04:21:36", HALL);
    let line = |game_state: &mut GameState, time: &str, message: &str| {
        feed_at(game_state, time, message);
    };
    line(
        &mut game_state,
        "04:23:46",
        "Initializing Enemy POOL ID1 as ENEMY ID 2",
    );
    line(&mut game_state, "04:23:46", "Backup Active, swapping...");
    line(
        &mut game_state,
        "04:23:46",
        "[Behaviour] No targets to encode on Roboorb(Clone)",
    );
    line(
        &mut game_state,
        "04:23:52",
        "Initializing Enemy POOL ID17 as ENEMY ID 87",
    );
    line(&mut game_state, "04:23:52", "Dealing 47 STRIKE damage");
    line(
        &mut game_state,
        "04:23:52",
        "[Behaviour] No targets to encode on Neko1(Clone)",
    );
    let clear = feed_at(&mut game_state, "04:24:07", "Retiring Enemy POOL ID1");
    assert_eq!(game_state.stage_clear(), Some(clear));
    line(
        &mut game_state,
        "04:24:10",
        "Initializing Enemy POOL ID19 as ENEMY ID 87",
    );
    assert_eq!(game_state.stage_clear(), Some(clear));
    line(
        &mut game_state,
        "04:24:15",
        "Initializing Enemy POOL ID18 as ENEMY ID 88",
    );
    assert_eq!(game_state.stage_clear(), None);
    line(
        &mut game_state,
        "04:24:15",
        "[Behaviour] No targets to encode on Neko2(Clone)",
    );
    assert_eq!(game_state.stage_clear(), Some(clear));
    line(
        &mut game_state,
        "04:24:19",
        "Initializing Enemy POOL ID0 as ENEMY ID 1",
    );
    line(
        &mut game_state,
        "04:24:19",
        "[Behaviour] No targets to encode on Fly(Clone)",
    );
    assert_eq!(game_state.stage_clear(), None);
    let clear = feed_at(&mut game_state, "04:24:40", "Retiring Enemy POOL ID0");
    line(&mut game_state, "04:25:00", "Retiring Enemy POOL ID17");
    line(
        &mut game_state,
        "04:25:03",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0",
    );
    assert_eq!(game_state.runs[0].stages[0].end_timestamp, Some(clear));
}

#[test]
fn stage_without_a_pool_reset_has_no_clear() {
    let mut game_state = GameState::default();
    feed_at(
        &mut game_state,
        "11:49:05",
        "[Behaviour] Entering Room: Ecliptica - Demo Playtest",
    );
    spawn_level(&mut game_state, "11:49:20", HALL);
    feed_at(
        &mut game_state,
        "11:49:25",
        "Initializing Enemy POOL ID3 as ENEMY ID 1",
    );
    feed_at(&mut game_state, "11:49:30", "Retiring Enemy POOL ID3");
    assert_eq!(game_state.stage_clear(), None);
    assert_eq!(game_state.token_alerts, 0);
    feed_at(
        &mut game_state,
        "11:52:00",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0",
    );
    kill_at(&mut game_state, "11:54:00", "Nan", 100);
    feed_at(
        &mut game_state,
        "11:54:10",
        "ECLIPTICA - now in intermission",
    );
    feed_at(&mut game_state, "11:54:13", RESET);
    spawn_level(
        &mut game_state,
        "11:56:00",
        "ECLIPTICA - now in stage: Stage_GMFuncFlat on phase: 0.1 as class: Spellhammer",
    );
    feed_at(
        &mut game_state,
        "11:56:05",
        "Initializing Enemy POOL ID3 as ENEMY ID 1",
    );
    let clear = feed_at(&mut game_state, "11:56:30", "Retiring Enemy POOL ID3");
    assert_eq!(game_state.stage_clear(), Some(clear));
    game_state.poll_token_alert(clear + TOKEN_ALERT_SECS);
    assert_eq!(game_state.token_alerts, 1);
}

#[test]
fn stage_clears_get_their_own_pages_with_graphs() {
    use crate::game::run::Page;
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:00", HALL);
    feed_at(&mut game_state, "09:10:01", "Dealing 300 STRIKE damage");
    feed_at(&mut game_state, "09:10:03", "Dealing 200 STRIKE damage");
    feed_at(
        &mut game_state,
        "09:10:04",
        "damage has been taken: 80, from source: (Gildhorn) Rock Slam",
    );
    feed_at(
        &mut game_state,
        "09:10:10",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0",
    );
    feed_at(&mut game_state, "09:10:11", "Dealing 900 STRIKE damage");
    kill_at(&mut game_state, "09:10:20", "Nan", 900);
    feed_at(
        &mut game_state,
        "09:10:30",
        "ECLIPTICA - now in intermission",
    );
    feed_at(
        &mut game_state,
        "09:11:00",
        "ECLIPTICA - now in stage: Stage_Hallow on phase: 0.1 as class: Spellhammer",
    );
    feed_at(&mut game_state, "09:12:00", LOBBY);
    let run = &game_state.runs[0];
    assert_eq!(run.stages.len(), 2);
    assert_eq!(run.pages(), vec![Page::Stage(0), Page::Boss(0..1)]);
    let stage = run.page(0).unwrap();
    assert!(stage.is_stage());
    assert_eq!(stage.result(), "cleared");
    assert_eq!((stage.damage, stage.taken, stage.hits), (500, 80, 1));
    assert_eq!(
        stage.graph(0, 77).columns,
        vec![0, 300, 0, 200, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(stage.taken_graph(0, 77).columns[4], 80);
    let boss = run.page(1).unwrap();
    assert!(!boss.is_stage());
    assert_eq!(boss.result(), "killed");
    assert!(run.page(2).is_none());
}

#[test]
fn pre_boss_hits_record_stage_max_dealt() {
    let mut game_state = GameState::default();
    feed_at(&mut game_state, "09:10:00", HALL);
    feed_at(&mut game_state, "09:10:02", "Dealing 420 STRIKE damage");
    feed_at(
        &mut game_state,
        "09:10:04",
        "Dealing 1350 NON-STRIKE damage",
    );
    feed_at(&mut game_state, "09:10:06", "Dealing 900 STRIKE damage");
    assert_eq!(game_state.stage_stats.max_dealt, 1350);
    feed_at(
        &mut game_state,
        "09:10:15",
        "ECLIPTICA - now fighting boss: Nan(Clone) on phase: 0",
    );
    assert_eq!(game_state.stage_stats.max_dealt, 0);
    assert_eq!(game_state.live_run().unwrap().stages[0].max_dealt, 1350);
}
