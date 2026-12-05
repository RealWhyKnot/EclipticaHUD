use super::*;

#[test]
fn archived_logs_replay_after_vrchat_deletes_them() {
    let directory = temporary_logs("archive");
    let first_log = directory.join("output_log_2026-01-01_00-00-00.txt");
    std::fs::write(&first_log, DEATHS).unwrap();
    let second_log = directory.join("output_log_2026-01-02_00-00-00.txt");
    std::fs::write(
        &second_log,
        format!(
            "2026.01.02 10:00:00 Debug      -  {SECOND_STAGE}
"
        ),
    )
    .unwrap();
    let mut database = crate::history::History::in_memory().unwrap();
    let mut from_file = GameState::default();
    archive::backfill(&mut from_file, Some(&directory), Some(&mut database));
    assert!(
        database.stored("output_log_2026-01-01_00-00-00.txt")
            < crate::numeric::to_u64(DEATHS.lines().count())
    );
    std::fs::remove_file(&first_log).unwrap();
    let mut from_db = GameState::default();
    archive::backfill(&mut from_db, Some(&directory), Some(&mut database));
    assert_eq!(snapshot(&from_db), snapshot(&from_file));
    assert_eq!(from_file.runs[0].deaths, 0);
    assert!(from_file.runs[0].end_timestamp.is_some());
    archive::backfill(
        &mut GameState::default(),
        Some(&directory),
        Some(&mut database),
    );
    assert_eq!(database.logs().len(), 1);
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn archives_from_older_builds_line_up_after_an_upgrade() {
    let directory = temporary_logs("upgrade");
    let world = |second: &str, message: &str| {
        format!("2026.01.01 10:00:{second} Debug      -  {message}\n")
    };
    let mut text = String::new();
    for (index, line) in DEATHS.lines().enumerate() {
        text.push_str(line);
        text.push('\n');
        if index == 1 {
            text.push_str(&world("01", "ECLIPTICA - some new message"));
        }
        if index == 4 {
            text.push_str(&world("08", "Removed player Bob"));
        }
    }
    let closed = "output_log_2026-01-01_00-00-00.txt";
    let live = "output_log_2026-01-02_00-00-00.txt";
    std::fs::write(directory.join(closed), &text).unwrap();
    std::fs::write(directory.join(live), &text).unwrap();
    let old = kept_of(&text, true);
    assert_eq!(kept_of(&text, false).len(), old.len() + 2);
    let mut database = crate::history::History::in_memory().unwrap();
    for name in [closed, live] {
        database.archive(name, 0, &old, old.last().unwrap().0);
    }
    database.forget_skew();
    let mut app = App::new(96);
    app.set_history(Some(database));
    archive::backfill(
        &mut app.game_state,
        Some(&directory),
        app.archive.database.as_mut(),
    );
    assert_eq!(
        app.archive.database.as_ref().unwrap().stored(closed),
        crate::numeric::to_u64(old.len())
    );
    app.watch = LogWatch::for_directory(directory.clone());
    app.tick();
    let tail = format!(
        "{}{}",
        world("40", "Dealing 5 STRIKE damage"),
        world("41", "ECLIPTICA - another new message")
    );
    std::fs::OpenOptions::new()
        .append(true)
        .open(directory.join(live))
        .unwrap()
        .write_all(tail.as_bytes())
        .unwrap();
    app.tick();
    let database = app.archive.database.as_mut().unwrap();
    let mut got = Vec::new();
    database.replay(closed, |timestamp, message| {
        got.push((timestamp, message.to_string()));
    });
    assert_eq!(got, old);
    let mut got = Vec::new();
    database.replay(live, |timestamp, message| {
        got.push((timestamp, message.to_string()));
    });
    let mut want = old.clone();
    want.extend(kept_of(&tail, false));
    assert_eq!(got.len(), old.len() + 2);
    assert_eq!(got, want);
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn lines_drained_from_the_old_log_are_archived_under_its_name() {
    let directory = temporary_logs("drain_archive");
    let old = "output_log_2026-01-01_00-00-00.txt";
    let new = "output_log_2026-01-02_00-00-00.txt";
    let (head, tail) = DEATHS.split_at(DEATHS.find("2026.01.01 10:00:10").unwrap());
    std::fs::write(directory.join(old), head).unwrap();
    let mut app = App::new(96);
    app.set_history(crate::history::History::in_memory());
    app.watch = LogWatch::for_directory(directory.clone());
    app.tick();
    let before = app.archive.database.as_ref().unwrap().stored(old);
    std::fs::write(directory.join(new), "").unwrap();
    std::fs::OpenOptions::new()
        .append(true)
        .open(directory.join(old))
        .unwrap()
        .write_all(tail.as_bytes())
        .unwrap();
    app.tick();
    assert_eq!(
        app.watch.path.as_deref(),
        Some(directory.join(old).as_path())
    );
    app.tick();
    assert_eq!(
        app.watch.path.as_deref(),
        Some(directory.join(new).as_path())
    );
    let database = app.archive.database.as_ref().unwrap();
    assert!(before < 10);
    assert_eq!(database.stored(old), 10);
    assert_eq!(database.stored(new), 0);
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn live_log_is_archived_as_it_is_read() {
    let directory = temporary_logs("live_archive");
    let first_log = directory.join("output_log_2026-01-01_00-00-00.txt");
    let (head, tail) = DEATHS.split_at(DEATHS.find("2026.01.01 10:00:10").unwrap());
    std::fs::write(&first_log, head).unwrap();
    let mut app = App::new(96);
    app.set_history(crate::history::History::in_memory());
    app.watch = LogWatch::for_directory(directory.clone());
    app.tick();
    std::fs::OpenOptions::new()
        .append(true)
        .open(&first_log)
        .unwrap()
        .write_all(tail.as_bytes())
        .unwrap();
    app.tick();
    let mut whole = GameState::default();
    for line in DEATHS.lines() {
        whole.feed(line);
    }
    whole.log_rotated();
    let database = app.archive.database.as_ref().unwrap();
    let mut replayed = GameState::default();
    let end = database.replay(
        "output_log_2026-01-01_00-00-00.txt",
        |timestamp, message| {
            replayed.feed_message(timestamp, message);
        },
    );
    replayed.seen(end);
    replayed.log_rotated();
    assert_eq!(snapshot(&replayed), snapshot(&whole));
    let mut again = App::new(96);
    again.set_history(app.archive.database.take());
    again.watch = LogWatch::for_directory(directory.clone());
    again.tick();
    let stored = again
        .archive
        .database
        .as_ref()
        .unwrap()
        .stored("output_log_2026-01-01_00-00-00.txt");
    let mut fresh_state = GameState::default();
    let kept = crate::numeric::to_u64(
        DEATHS
            .lines()
            .filter(|log_line| {
                fresh_state
                    .feed_kept(log_line)
                    .is_some_and(|(_, lines)| lines.is_any())
            })
            .count(),
    );
    assert_eq!(kept, 10);
    assert_eq!(stored, kept);
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
#[ignore = "needs real VRChat logs on this machine"]
fn real_logs_replay_the_same() {
    let directory = crate::vrchat::log::log_directory().unwrap();
    for path in crate::vrchat::log::all_logs(&directory) {
        let mut whole = GameState::default();
        let mut kept = Vec::new();
        let mut end = 0;
        let started = std::time::Instant::now();
        crate::vrchat::log::read_lines(&path, |line| {
            if let Some((timestamp, lines)) = whole.feed_kept(line) {
                end = end.max(timestamp);
                lines.push_to(timestamp, &mut kept);
            }
        })
        .unwrap();
        let file_ms = started.elapsed().as_millis();
        whole.log_rotated();
        let file = std::env::temp_dir().join(format!("ehud-size-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut database = crate::history::History::open(&file).unwrap();
        database.archive("x", 0, &kept, end);
        drop(database);
        let size = std::fs::metadata(&file).unwrap().len();
        let database = crate::history::History::open(&file).unwrap();
        let started = std::time::Instant::now();
        let mut replayed = GameState::default();
        let end = database.replay("x", |timestamp, message| {
            replayed.feed_message(timestamp, message);
        });
        replayed.seen(end);
        replayed.log_rotated();
        let db_ms = started.elapsed().as_millis();
        let bytes: usize = kept.iter().map(|(_, message)| message.len() + 8).sum();
        crate::console::say(format_args!(
            "{} kept={} bytes={} db={} runs={} file_ms={} db_ms={}",
            path.file_name().unwrap().to_string_lossy(),
            kept.len(),
            bytes,
            size,
            whole.runs.len(),
            file_ms,
            db_ms
        ));
        assert_eq!(snapshot(&replayed), snapshot(&whole), "{}", path.display());
        drop(database);
        let _ = std::fs::remove_file(&file);
    }
}

#[test]
#[ignore = "timing run, started by hand"]
fn many_sessions_load_cost() {
    let directory = crate::vrchat::log::log_directory().unwrap();
    let path = directory.join("output_log_2026-10-22_13-44-11.txt");
    let file = std::env::temp_dir().join("ehud-load-cost.db");
    let is_fresh = !file.exists();
    let mut database = crate::history::History::open(&file).unwrap();
    let mut probe = GameState::default();
    let mut kept = Vec::new();
    let mut end = 0;
    crate::vrchat::log::read_lines(&path, |line| {
        if let Some((timestamp, lines)) = probe.feed_kept(line) {
            end = end.max(timestamp);
            lines.push_to(timestamp, &mut kept);
        }
    })
    .unwrap();
    let session_count: usize = std::env::var("EHUD_SESSIONS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(365);
    for index in (0..session_count).filter(|_| is_fresh) {
        let shift = crate::numeric::to_u64(index) * 86400;
        let moved: Vec<(u64, String)> = kept
            .iter()
            .map(|(time, message)| (time + shift, message.clone()))
            .collect();
        database.archive(
            &format!("output_log_{index:05}.txt"),
            0,
            &moved,
            end + shift,
        );
    }
    let started = std::time::Instant::now();
    let mut game_state = GameState::default();
    archive::backfill(&mut game_state, None, Some(&mut database));
    crate::console::say(format_args!(
        "sessions={session_count} runs={} fights={} load_ms={} pid={}",
        game_state.runs.len(),
        game_state
            .runs
            .iter()
            .map(|run| run.fights.len())
            .sum::<usize>(),
        started.elapsed().as_millis(),
        std::process::id()
    ));
    std::thread::sleep(std::time::Duration::from_secs(4));
    drop(game_state);
}

#[test]
fn leaderboard_switch_sits_over_the_taken_card() {
    let mut app = headless();
    assert!(!app.is_hit_enabled(Hit::Board));
    app.render();
    assert!(app.renderer.hit_center_px(Hit::Board.attr_name()).is_none());
    assert!(app.is_hit_enabled(Hit::Info(Info::Taken(0))));
    app.activate(Hit::Settings);
    app.render();
    let (center_x, center_y) = app
        .renderer
        .hit_center_px(Hit::Board.attr_name())
        .expect("board hit");
    assert_eq!(app.enabled_hit(center_x, center_y), Some(Hit::Board));
    for index in 0..3 {
        assert!(!app.is_hit_enabled(Hit::Info(Info::Taken(index))));
    }
    assert!(!app.is_hit_enabled(Hit::Info(Info::TakenGraph)));
    assert!(app.is_hit_enabled(Hit::Info(Info::Status)));
    assert!(!app.board_header().should_share_name);
    assert!(app.activate(Hit::Board));
    assert!(app.flags.has(Flag::Board));
    assert!(crate::board::IS_ENABLED.load(std::sync::atomic::Ordering::Relaxed));
    assert!(app.board_header().should_share_name);
    assert!(app.activate(Hit::Board));
    assert!(!app.flags.has(Flag::Board));
    assert!(!crate::board::IS_ENABLED.load(std::sync::atomic::Ordering::Relaxed));
    assert!(!app.board_header().should_share_name);
}

#[test]
fn deleting_board_kills_does_not_share_the_name() {
    let mut app = headless();
    app.delete_board();
    assert!(!app.board_header().should_share_name);
    app.set_board(true);
    app.delete_board();
    assert!(app.board_header().should_share_name);
}

#[test]
fn board_delete_needs_a_second_click() {
    let mut app = headless();
    assert!(!app.is_hit_enabled(Hit::BoardDelete));
    app.activate(Hit::Settings);
    app.render();
    let (center_x, center_y) = app
        .renderer
        .hit_center_px(Hit::BoardDelete.attr_name())
        .expect("board delete hit");
    assert_eq!(app.enabled_hit(center_x, center_y), Some(Hit::BoardDelete));
    app.activate(Hit::Board);
    app.activate(Hit::Board);
    assert!(!app.flags.has(Flag::BoardDeleting));
    assert!(app.activate(Hit::BoardDelete));
    assert!(!app.flags.has(Flag::BoardDeleting));
    assert!(app.board_armed.is_some());
    assert!(app.activate(Hit::BoardDelete));
    assert!(app.flags.has(Flag::BoardDeleting));
    assert!(app.board_armed.is_none());
    assert!(crate::board::IS_DELETING.load(std::sync::atomic::Ordering::Relaxed));
    assert!(!app.is_hit_enabled(Hit::BoardDelete));
}

#[test]
fn world_meta_handles_pending_and_attached_timestamps_with_archive_resume() {
    let directory = temporary_logs("world_meta_archive");
    let log_name = "output_log_2026-11-02_22-26-00.txt";
    let meta_json = r#"{{"world":{{"description":"v0․61（playtest）","name":"Ecliptica - Demo Playtest","updated_at":"2026-11-02T22:26:02.207Z","version":54}},"worldId":"wrld_0fb88df3-2057-4c2f-8e06-e948864378fd"}}"#;
    let first_part = format!(
        "{meta_json}\n\
         2026.11.02 22:26:05 Debug      -  [Behaviour] Entering Room: Ecliptica - Demo Playtest\n\
         2026.11.02 22:26:06 Debug      -  ECLIPTICA - now in stage: Stage_Forest on phase: 0 as class: Thaumaturge\n"
    );
    std::fs::write(directory.join(log_name), &first_part).unwrap();

    let mut old_kept = Vec::new();
    let mut probe = GameState::default();
    for line in first_part.lines() {
        if let Some((timestamp, lines)) = probe.feed_kept(line) {
            let mut batch = Vec::new();
            lines.push_to(timestamp, &mut batch);
            for (timestamp, message) in batch {
                if !message.starts_with("ECLIPTICA_META ") {
                    old_kept.push((timestamp, message));
                }
            }
        }
    }
    let mut database = crate::history::History::in_memory().unwrap();
    database.archive(log_name, 0, &old_kept, old_kept.last().unwrap().0);
    database.forget_skew();

    let mut app = App::new(96);
    app.set_history(Some(database));
    app.watch = LogWatch::for_directory(directory.clone());
    app.tick();
    assert_eq!(app.game_state.world_version, 54);
    assert_eq!(app.game_state.world_label, "v0.61");
    assert_eq!(app.game_state.world_updated, "2026-11-02T22:26:02.207Z");

    let second_meta = r#"{{"world":{{"description":"v0․62","name":"Ecliptica - Demo Playtest","updated_at":"2026-11-03T00:00:00Z","version":55}},"worldId":"wrld_0fb88df3-2057-4c2f-8e06-e948864378fd"}}"#;
    std::fs::OpenOptions::new()
        .append(true)
        .open(directory.join(log_name))
        .unwrap()
        .write_all(format!("{second_meta}\n").as_bytes())
        .unwrap();
    app.tick();
    assert_eq!(app.game_state.world_version, 55);
    assert_eq!(app.game_state.world_label, "v0.62");

    let mut replayed = Vec::new();
    app.archive
        .database
        .as_ref()
        .unwrap()
        .replay(log_name, |timestamp, message| {
            replayed.push((timestamp, message.to_string()));
        });
    assert!(replayed.iter().any(|(_, message)| {
        message == "ECLIPTICA_META version=55 updated=2026-11-03T00:00:00Z label=v0.62"
    }));
    assert_eq!(replayed.len(), old_kept.len() + 1);
    std::fs::remove_dir_all(&directory).unwrap();
}
