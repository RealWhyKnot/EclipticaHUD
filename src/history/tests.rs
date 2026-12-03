use super::*;

fn lines(messages: &[&str]) -> Vec<(u64, String)> {
    messages
        .iter()
        .enumerate()
        .map(|(index, message)| (100 + crate::numeric::to_u64(index), message.to_string()))
        .collect()
}

fn replayed(history: &History, name: &str) -> (Vec<(u64, String)>, u64) {
    let mut out = Vec::new();
    let end = history.replay(name, |timestamp, message| {
        out.push((timestamp, message.to_string()));
    });
    (out, end)
}

fn record(at: u64, names: &[(&str, bool, u64, u64)]) -> PartyRecord {
    PartyRecord {
        at,
        boss: "Kakarot".into(),
        progress: 0.25,
        secs: 95,
        is_down: true,
        present_count: 3,
        rows: names
            .iter()
            .map(|&(name, is_local_player, dealt, taken)| SavedRow {
                name: name.into(),
                is_local_player,
                dealt,
                taken,
            })
            .collect(),
    }
}

#[test]
fn archive_round_trip_keeps_order_and_end() {
    let mut history = History::in_memory().unwrap();
    let archived = lines(&["Dealing 25 STRIKE damage", "Boss Kakarot dead"]);
    history.archive("output_log_a.txt", 0, &archived, 150);
    assert_eq!(history.stored("output_log_a.txt"), 2);
    assert_eq!(replayed(&history, "output_log_a.txt"), (archived, 150));
    assert_eq!(history.logs(), vec!["output_log_a.txt".to_string()]);
    assert_eq!(replayed(&history, "missing"), (Vec::new(), 0));
}

#[test]
fn archive_is_idempotent_and_appends() {
    let mut history = History::in_memory().unwrap();
    let all = lines(&["one", "two", "three", "four"]);
    history.archive("l", 0, &all[..2], 101);
    history.archive("l", 0, &all[..3], 102);
    history.archive("l", 3, &all[3..], 103);
    history.archive("l", 0, &all, 90);
    assert_eq!(history.stored("l"), 4);
    assert_eq!(replayed(&history, "l"), (all, 103));
}

#[test]
fn logs_list_sorted_by_name() {
    let mut history = History::in_memory().unwrap();
    for name in [
        "output_log_2026-10-23",
        "output_log_2026-10-21",
        "output_log_2026-10-22",
    ] {
        history.archive(name, 0, &lines(&["x"]), 1);
    }
    assert_eq!(
        history.logs(),
        vec![
            "output_log_2026-10-21".to_string(),
            "output_log_2026-10-22".to_string(),
            "output_log_2026-10-23".to_string(),
        ]
    );
}

#[test]
fn odd_text_survives() {
    let mut history = History::in_memory().unwrap();
    let odd = "ownership of Boss transferred to Be\u{430}r\tHands\n'; DROP TABLE lines; --";
    let archived = vec![(5, odd.to_string())];
    history.archive("it's \"quoted\"", 0, &archived, 5);
    assert_eq!(replayed(&history, "it's \"quoted\"").0, archived);
    let party = record(7, &[(odd, false, 1, 2), ("me", true, 3, 4)]);
    history.save_party(&party);
    assert_eq!(history.party_page(0, 0).unwrap().rows[1].name, odd);
}

#[test]
fn party_upsert_replaces_rows() {
    let mut history = History::in_memory().unwrap();
    history.save_party(&record(
        10,
        &[("a", true, 5, 1), ("b", false, 4, 2), ("c", false, 1, 0)],
    ));
    let later = record(10, &[("a", true, 9, 1), ("b", false, 12, 3)]);
    history.save_party(&later);
    assert_eq!(history.party_count(0), 1);
    let got = history.party_page(0, 0).unwrap();
    assert_eq!(got.rows.len(), 2);
    assert_eq!(got.rows[0].name, "b");
    assert_eq!(got.rows[0].dealt, 12);
    assert_eq!(
        (got.at, got.secs, got.present_count, got.is_down),
        (10, 95, 3, true)
    );
    assert!((got.progress - 0.25).abs() < 1e-6);
}

#[test]
fn party_pages_newest_first_and_skip_current() {
    let mut history = History::in_memory().unwrap();
    for at in [30, 10, 20, 40] {
        history.save_party(&record(at, &[("a", true, at, 0), ("b", false, 1, 0)]));
    }
    assert_eq!(history.party_count(0), 4);
    let timestamps: Vec<u64> = (0..4)
        .map(|page| history.party_page(0, page).unwrap().at)
        .collect();
    assert_eq!(timestamps, vec![40, 30, 20, 10]);
    assert_eq!(history.party_count(40), 3);
    assert_eq!(history.party_page(40, 0).unwrap().at, 30);
    assert_eq!(history.party_page(40, 3), None);
}

#[test]
fn file_store_reopens() {
    let directory = std::env::temp_dir().join(format!("ehud-hist-{}", std::process::id()));
    let path = directory.join("history.db");
    {
        let mut history = History::open(&path).unwrap();
        history.archive("l", 0, &lines(&["kept"]), 9);
        history.save_party(&record(1, &[("a", true, 1, 1), ("b", false, 2, 2)]));
    }
    let history = History::open(&path).unwrap();
    assert_eq!(replayed(&history, "l"), (lines(&["kept"]), 9));
    assert_eq!(history.party_count(0), 1);
    drop(history);
    let _ = std::fs::remove_dir_all(&directory);
}

fn rows(items: &[(u64, &str)]) -> Vec<(u64, String)> {
    items
        .iter()
        .map(|&(timestamp, message)| (timestamp, message.to_string()))
        .collect()
}

#[test]
fn old_archives_line_up_with_new_kept_lines() {
    let mut history = History::in_memory().unwrap();
    history.archive("l", 0, &rows(&[(100, "a"), (101, "b"), (102, "c")]), 102);
    history.forget_skew();
    let kept = rows(&[
        (100, "a"),
        (100, "w1"),
        (101, "b"),
        (101, "w2"),
        (102, "c"),
        (102, "w3"),
        (103, "d"),
    ]);
    assert_eq!(history.resume("l", &kept), (5, 2));
    history.archive("l", 3, &kept[5..], 103);
    assert_eq!(history.resume("l", &kept), (7, 2));
    assert_eq!(
        replayed(&history, "l").0,
        rows(&[(100, "a"), (101, "b"), (102, "c"), (102, "w3"), (103, "d")])
    );
    history.archive("m", 0, &kept, 103);
    assert_eq!(history.resume("m", &kept), (7, 0));
    assert_eq!(history.resume("new", &kept), (0, 0));
    history.archive("z", 0, &rows(&[(100, "q")]), 100);
    history.forget_skew();
    let moved = rows(&[(100, "x"), (100, "y"), (101, "z")]);
    assert_eq!(history.resume("z", &moved), (2, 1));
    assert_eq!(history.resume("m", &kept), (7, 0));
}

#[test]
fn upgrading_keeps_upload_cursors_in_place() {
    let directory = std::env::temp_dir().join(format!("ehud-v1-{}", std::process::id()));
    let path = directory.join("history.db");
    {
        let mut history = History::open(&path).unwrap();
        history.archive("a", 0, &lines(&["x", "y"]), 99);
        history.archive("b", 0, &lines(&["x", "y", "z"]), 9);
        history.archive("c", 0, &lines(&["x"]), 9);
        history.save_party(&record(50, &[("a", true, 1, 1)]));
        history.save_party(&record(60, &[("a", true, 1, 1)]));
        history.save_party(&record(70, &[("a", true, 1, 1)]));
        history
            .database
            .execute_batch(
                "DELETE FROM party_saves; DELETE FROM sqlite_sequence;
             INSERT INTO usage_cursor (name, n) VALUES ('', 60), ('a', 2), ('b', 1), ('c', 1);
             ALTER TABLE logs DROP COLUMN skew; DROP TABLE usage_floor; DELETE FROM meta;
             PRAGMA user_version = 1;",
            )
            .unwrap();
    }
    let mut history = History::open(&path).unwrap();
    let mut got: Vec<(String, u64)> = history.usage_cursors().into_iter().collect();
    got.sort();
    let want = [("", 60), ("#party", 2), ("a", 3), ("b", 1), ("c", 1)];
    assert_eq!(
        got,
        want.map(|(name, cursor)| (name.to_string(), cursor))
            .to_vec()
    );
    assert_eq!(history.party_saved_after(2, 10).len(), 1);
    let mut floors: Vec<(String, u64)> = history.usage_floors().into_iter().collect();
    floors.sort();
    assert_eq!(floors, got[2..].to_vec());
    let floor: String = history
        .database
        .query_row(
            "SELECT value FROM meta WHERE key = 'party_floor'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(floor, "60");
    let wider = rows(&[(100, "x"), (100, "new"), (101, "y")]);
    assert_eq!(history.resume("a", &wider), (3, 1));
    drop(history);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn an_older_build_opening_the_file_leaves_it_working() {
    let directory = std::env::temp_dir().join(format!("ehud-back-{}", std::process::id()));
    let path = directory.join("history.db");
    {
        let mut history = History::open(&path).unwrap();
        history.archive("a", 0, &lines(&["x", "y"]), 40);
        history.save_party(&record(50, &[("a", true, 1, 1)]));
        history.usage_start();
        history.save_party(&record(60, &[("a", true, 1, 1)]));
        history
            .database
            .execute_batch(
                "UPDATE usage_cursor SET n = 60 WHERE name = '';
             INSERT INTO party_fights (at, boss, progress, secs, down, here)
                 VALUES (70, 'Kakarot', 0.5, 9, 0, 3);
             UPDATE logs SET skew = 5;
             PRAGMA user_version = 1;",
            )
            .unwrap();
    }
    let history = History::open(&path).unwrap();
    let count = |sql: &str| {
        history
            .database
            .query_row(sql, [], |row| row.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(count("PRAGMA user_version"), 3);
    assert_eq!(count("SELECT COUNT(*) FROM party_saves"), 3);
    assert_eq!(count("SELECT COUNT(*) FROM logs WHERE skew IS NOT NULL"), 0);
    let cursor = history.usage_cursors()["#party"];
    assert_eq!(cursor, 1);
    let timestamps: Vec<u64> = history
        .party_saved_after(cursor, 10)
        .into_iter()
        .map(|(_, row)| row.at)
        .collect();
    assert_eq!(timestamps, vec![70]);
    assert_eq!(replayed(&history, "a").0, lines(&["x", "y"]));
    drop(history);
    let history = History::open(&path).unwrap();
    assert_eq!(history.usage_cursors()["#party"], 1);
    assert_eq!(history.usage_cursors()[""], 60);
    assert_eq!(history.party_saved_after(1, 10).len(), 1);
    drop(history);
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn opting_in_on_an_older_build_still_keeps_earlier_data_out() {
    let directory = std::env::temp_dir().join(format!("ehud-v1-in-{}", std::process::id()));
    let path = directory.join("history.db");
    {
        let mut history = History::open(&path).unwrap();
        history.archive("a", 0, &lines(&["x", "y"]), 101);
        history.archive("b", 0, &lines(&["x"]), 100);
        history.save_party(&record(50, &[("a", true, 1, 1)]));
        history
            .database
            .execute_batch(
                "INSERT INTO usage_cursor (name, n) VALUES ('', 50), ('a', 2), ('b', 1);
             PRAGMA user_version = 1;",
            )
            .unwrap();
    }
    let history = History::open(&path).unwrap();
    let mut got: Vec<(String, u64)> = history.usage_cursors().into_iter().collect();
    got.sort();
    let want = [("", 50), ("#party", 1), ("a", 3), ("b", 1)];
    assert_eq!(
        got,
        want.map(|(name, cursor)| (name.to_string(), cursor))
            .to_vec()
    );
    let mut floors: Vec<(String, u64)> = history.usage_floors().into_iter().collect();
    floors.sort();
    assert_eq!(floors, got[2..].to_vec());
    assert_eq!(history.party_saved_after(0, 10).len(), 0);
    drop(history);
    let _ = std::fs::remove_dir_all(&directory);
}

fn wal_size(path: &Path) -> u64 {
    let mut wal_path = path.as_os_str().to_owned();
    wal_path.push("-wal");
    std::fs::metadata(wal_path).map_or(0, |metadata| metadata.len())
}

fn fill(history: &mut History, path: &Path, name: &str, batches: u64) -> u64 {
    let mut biggest = 0;
    for batch in 0..batches {
        let kept: Vec<(u64, String)> = (0..400)
            .map(|index| {
                let number = batch * 400 + index;
                (number, format!("{name} line {number} {}", "x".repeat(200)))
            })
            .collect();
        history.archive(name, batch * 400, &kept, batch * 400 + 399);
        biggest = biggest.max(wal_size(path));
    }
    biggest
}

#[test]
fn wal_is_capped_and_truncated() {
    let directory = std::env::temp_dir().join(format!("ehud-wal-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    let path = directory.join("history.db");
    let mut history = History::open(&path).unwrap();
    let limit: i64 = history
        .database
        .query_row("PRAGMA journal_size_limit", [], |row| row.get(0))
        .unwrap();
    assert_eq!(limit, WAL_LIMIT);
    let biggest = fill(&mut history, &path, "a", 60);
    assert!(
        biggest > crate::numeric::to_u64(WAL_LIMIT) * 2,
        "wal only reached {biggest}"
    );
    let grown = wal_size(&path);
    assert!(grown > 0);

    let other = History::open(&path).unwrap();
    let reading = other.database.unchecked_transaction().unwrap();
    let _: i64 = reading
        .query_row("SELECT COUNT(*) FROM lines", [], |row| row.get(0))
        .unwrap();
    fill(&mut history, &path, "b", 2);
    let started = std::time::Instant::now();
    assert!(!history.checkpoint());
    assert!(started.elapsed() < Duration::from_millis(500));
    drop(reading);

    let started = std::time::Instant::now();
    assert!(history.checkpoint());
    let took = started.elapsed();
    assert_eq!(wal_size(&path), 0);
    crate::console::say(format_args!(
        "wal peaked at {biggest} bytes, {grown} before the checkpoint, truncate took {took:?}"
    ));
    assert_eq!(history.stored("a"), 60 * 400);
    assert_eq!(history.stored("b"), 2 * 400);

    fill(&mut history, &path, "c", 3);
    assert!(wal_size(&path) > 0);
    drop(history);
    assert_eq!(wal_size(&path), 0);
    assert_eq!(other.stored("c"), 3 * 400);
    drop(other);
    let _ = std::fs::remove_dir_all(&directory);
}
