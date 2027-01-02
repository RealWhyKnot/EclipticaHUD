use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

mod party;
mod usage;

mod schema;

use schema::{REOPENED, SCHEMA, TO_VERSION_2, TO_VERSION_3, TO_VERSION_4_COLUMNS, TO_VERSION_5};

const BUSY_WAIT: Duration = Duration::from_secs(2);

const WAL_LIMIT: i64 = 1 << 20;
const MAX_CACHED_IDS: usize = 16_384;

fn align(stored: &[(u64, String)], kept: &[(u64, String)]) -> u64 {
    let mut cursor = 0;
    for (index, row) in kept.iter().enumerate() {
        if cursor == stored.len() {
            return crate::numeric::to_u64(index);
        }
        if *row == stored[cursor] {
            cursor += 1;
        }
    }
    if cursor == stored.len() {
        return crate::numeric::to_u64(kept.len());
    }
    let last = stored.last().map_or(0, |last_row| last_row.0);
    crate::numeric::to_u64(
        kept.iter()
            .take_while(|last_row| last_row.0 <= last)
            .count(),
    )
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct PartyRecord {
    pub at: u64,
    pub boss: String,
    pub progress: f32,
    pub secs: u64,
    pub is_down: bool,
    pub present_count: usize,
    pub stage_here: usize,
    pub stage: String,
    pub adds: u32,
    pub outcome: u8,
    pub world_version: u32,
    pub session_id: u64,
    pub rows: Vec<SavedRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct SavedRow {
    pub name: String,
    pub is_local_player: bool,
    pub dealt: u64,
    pub taken: u64,
    pub boss_strike: u64,
    pub boss_non_strike: u64,
    pub max_dealt: u32,
    pub flags: u8,
    pub class_id: u8,
}

pub(crate) struct History {
    database: Connection,
    ids: HashMap<String, i64>,
    unsure: Option<(String, u64, u64)>,
}

impl Drop for History {
    fn drop(&mut self) {
        self.checkpoint();
    }
}

impl History {
    pub(crate) fn open(path: &Path) -> Option<History> {
        if let Some(directory) = path.parent() {
            let _ = std::fs::create_dir_all(directory);
        }
        let database = Connection::open(path).ok()?;
        let _ = database.busy_timeout(BUSY_WAIT);
        let _ = database.pragma_update(None, "journal_mode", "WAL");
        let _ = database.pragma_update(None, "synchronous", "NORMAL");
        let _ = database.pragma_update(None, "journal_size_limit", WAL_LIMIT);
        History::init(database)
    }

    pub(crate) fn checkpoint(&self) -> bool {
        let _ = self.database.busy_timeout(Duration::ZERO);
        let done = self
            .database
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| {
                row.get::<_, i64>(0)
            })
            .is_ok_and(|busy| busy == 0);
        let _ = self.database.busy_timeout(BUSY_WAIT);
        done
    }

    fn init(database: Connection) -> Option<History> {
        let version: i64 = database
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .ok()?;
        database.execute_batch(SCHEMA).ok()?;
        let marked: i64 = database
            .query_row(
                "SELECT COALESCE((SELECT CAST(value AS INTEGER) FROM meta WHERE key = 'schema'), 0)",
                [],
                |row| row.get(0),
            )
            .ok()?;
        if marked >= 3 && version < 3 {
            database
                .execute_batch(&format!(
                    "BEGIN; {REOPENED} PRAGMA user_version = 3; COMMIT;"
                ))
                .ok()?;
        }
        if marked < 3 && version < 2 {
            database
                .execute_batch(&format!(
                    "BEGIN; {TO_VERSION_2} PRAGMA user_version = 2; COMMIT;"
                ))
                .ok()?;
        }
        if marked < 3 && version < 3 {
            database
                .execute_batch(&format!(
                    "BEGIN; {TO_VERSION_3} PRAGMA user_version = 3; COMMIT;"
                ))
                .ok()?;
        }
        if version < 4 {
            migrate_v4(&database).ok()?;
        }
        if version < 5 || marked < 5 {
            database
                .execute_batch(&format!("BEGIN; {TO_VERSION_5} COMMIT;"))
                .ok()?;
        }
        database
            .execute(
                "INSERT OR REPLACE INTO meta (key, value) VALUES ('schema', '5')",
                [],
            )
            .ok()?;
        Some(History {
            database,
            ids: HashMap::new(),
            unsure: None,
        })
    }

    fn log_id(&self, name: &str) -> rusqlite::Result<i64> {
        self.database.execute(
            "INSERT OR IGNORE INTO logs (name, skew) VALUES (?1, 0)",
            [name],
        )?;
        self.database
            .query_row("SELECT id FROM logs WHERE name = ?1", [name], |row| {
                row.get(0)
            })
    }

    pub(crate) fn stored(&self, name: &str) -> u64 {
        self.database
            .query_row(
                "SELECT COUNT(*) FROM lines JOIN logs ON logs.id = lines.log WHERE logs.name = ?1",
                [name],
                |row| row.get::<_, i64>(0),
            )
            .map_or(0, i64::cast_unsigned)
    }

    pub(crate) fn resume(&mut self, name: &str, kept: &[(u64, String)]) -> (u64, u64) {
        let stored = self.stored(name);
        let skew = self
            .database
            .query_row("SELECT skew FROM logs WHERE name = ?1", [name], |row| {
                row.get::<_, Option<i64>>(0)
            })
            .optional()
            .ok()
            .flatten();
        let skew = match skew {
            Some(None) => {
                let mut rows = Vec::new();
                let seen = self.replay(name, |timestamp, message| {
                    rows.push((timestamp, message.to_string()));
                });
                let skew = align(&rows, kept).saturating_sub(stored);
                let have = crate::numeric::to_usize(stored + skew).min(kept.len());
                let unsure = crate::numeric::to_u64(
                    kept[have..].iter().take_while(|row| row.0 <= seen).count(),
                );
                let upto = stored + crate::numeric::to_u64(kept.len() - have);
                if self.try_realign(name, skew, (stored, upto)).is_ok() && unsure > 0 {
                    self.unsure = Some((name.to_string(), stored, stored + unsure));
                }
                skew
            }
            Some(Some(stored_skew)) => stored_skew.max(0).cast_unsigned(),
            None => 0,
        };
        (stored + skew, skew)
    }

    fn try_realign(
        &mut self,
        name: &str,
        skew: u64,
        (old, upto): (u64, u64),
    ) -> rusqlite::Result<()> {
        let transaction = self.database.transaction()?;
        transaction.execute(
            "UPDATE logs SET skew = ?2 WHERE name = ?1",
            params![name, skew.cast_signed()],
        )?;
        for table in ["usage_cursor", "usage_floor"] {
            transaction.execute(
                &format!("UPDATE {table} SET n = ?2 + 1 WHERE name = ?1 AND n > ?3"),
                params![name, upto.cast_signed(), old.cast_signed()],
            )?;
        }
        transaction.commit()
    }

    pub(crate) fn archive(
        &mut self,
        name: &str,
        first: u64,
        lines: &[(u64, String)],
        end_timestamp: u64,
    ) -> bool {
        self.try_archive(name, first, lines, end_timestamp).is_ok()
    }

    fn try_archive(
        &mut self,
        name: &str,
        first: u64,
        lines: &[(u64, String)],
        end_timestamp: u64,
    ) -> rusqlite::Result<()> {
        let id = self.log_id(name)?;
        let cached_ids = &self.ids;
        let mut batch_ids: HashMap<String, i64> = HashMap::new();
        let transaction = self.database.transaction()?;
        let count = |transaction: &rusqlite::Transaction| {
            transaction.query_row("SELECT COUNT(*) FROM lines WHERE log = ?1", [id], |row| {
                row.get::<_, i64>(0)
            })
        };
        let before = count(&transaction)?;
        {
            let mut put = transaction.prepare_cached(
                "INSERT OR IGNORE INTO lines (log, n, ts, msg) VALUES (?1, ?2, ?3, ?4)",
            )?;
            let mut add =
                transaction.prepare_cached("INSERT OR IGNORE INTO msgs (text) VALUES (?1)")?;
            let mut find = transaction.prepare_cached("SELECT id FROM msgs WHERE text = ?1")?;
            for (index, (timestamp, message)) in lines.iter().enumerate() {
                let message_id = if let Some(&message_id) =
                    cached_ids.get(message).or_else(|| batch_ids.get(message))
                {
                    message_id
                } else {
                    add.execute([message])?;
                    let message_id: i64 = find.query_row([message], |row| row.get(0))?;
                    batch_ids.insert(message.clone(), message_id);
                    message_id
                };
                put.execute(params![
                    id,
                    (first + crate::numeric::to_u64(index)).cast_signed(),
                    (*timestamp).cast_signed(),
                    message_id
                ])?;
            }
            transaction.execute(
                "UPDATE logs SET end_ts = MAX(end_ts, ?2) WHERE id = ?1 AND skew IS NOT NULL",
                params![id, end_timestamp.cast_signed()],
            )?;
        }
        let after = count(&transaction)?;
        if after > before {
            transaction.execute(
                "UPDATE usage_cursor SET n = ?3 + 1 WHERE name = ?1 AND n = ?2 + 1 \
                 AND EXISTS (SELECT 1 FROM usage_floor WHERE name = ?1 AND n = ?2 + 1)",
                params![name, before, after],
            )?;
            transaction.execute(
                "UPDATE usage_floor SET n = ?3 + 1 WHERE name = ?1 AND n = ?2 + 1",
                params![name, before, after],
            )?;
            transaction.execute(
                "UPDATE usage_cursor SET n = ?2 WHERE name = ?1 AND n = ?2 + 1",
                params![name, before],
            )?;
        }
        let had_unsure =
            if let Some((_, old, upto)) = self.unsure.as_ref().filter(|unsure| unsure.0 == name) {
                for table in ["usage_cursor", "usage_floor"] {
                    transaction.execute(
                        &format!("UPDATE {table} SET n = ?2 WHERE name = ?1 AND n = ?3"),
                        params![name, upto.cast_signed(), old.cast_signed()],
                    )?;
                }
                true
            } else {
                false
            };
        transaction.commit()?;
        if had_unsure {
            self.unsure = None;
        }
        if self.ids.len().saturating_add(batch_ids.len()) > MAX_CACHED_IDS {
            self.ids.clear();
        }
        self.ids.extend(batch_ids);
        Ok(())
    }

    pub(crate) fn logs(&self) -> Vec<String> {
        let Ok(mut query) = self.database.prepare("SELECT name FROM logs ORDER BY name") else {
            return Vec::new();
        };
        query
            .query_map([], |row| row.get(0))
            .map_or_default(|rows| rows.flatten().collect())
    }

    pub(crate) fn replay(&self, name: &str, mut visit: impl FnMut(u64, &str)) -> u64 {
        let Ok(mut query) = self.database.prepare(
            "SELECT lines.ts, msgs.text FROM lines \
             JOIN logs ON logs.id = lines.log JOIN msgs ON msgs.id = lines.msg \
             WHERE logs.name = ?1 ORDER BY lines.n",
        ) else {
            return 0;
        };
        if let Ok(mut rows) = query.query([name]) {
            while let Ok(Some(row)) = rows.next() {
                let timestamp: i64 = row.get(0).unwrap_or(0);
                if let Ok(message) = row
                    .get_ref(1)
                    .and_then(|value| value.as_str().map_err(Into::into))
                {
                    visit(timestamp.cast_unsigned(), message);
                }
            }
        }
        self.database
            .query_row(
                "SELECT end_ts FROM logs WHERE name = ?1",
                [name],
                |end_row| end_row.get::<_, i64>(0),
            )
            .map_or(0, i64::cast_unsigned)
    }
}

fn has_column(database: &Connection, table: &str, column: &str) -> rusqlite::Result<bool> {
    let mut statement = database.prepare(&format!("PRAGMA table_info({table})"))?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        if row.get::<_, String>(1)? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn migrate_v4(database: &Connection) -> rusqlite::Result<()> {
    database.execute_batch("BEGIN;")?;
    let step = (|| -> rusqlite::Result<()> {
        for &(table, column, definition) in TO_VERSION_4_COLUMNS {
            if !has_column(database, table, column)? {
                database.execute(
                    &format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"),
                    [],
                )?;
            }
        }
        database.execute_batch("UPDATE logs SET skew = NULL; PRAGMA user_version = 4;")?;
        Ok(())
    })();
    match step {
        Ok(()) => database.execute_batch("COMMIT;"),
        Err(err) => {
            let _ = database.execute_batch("ROLLBACK;");
            Err(err)
        }
    }
}

fn party_head(row: &rusqlite::Row) -> rusqlite::Result<PartyRecord> {
    let progress = row
        .get::<_, Option<f64>>(2)?
        .filter(|value| value.is_finite() && *value >= 0.0)
        .unwrap_or(0.0);
    Ok(PartyRecord {
        at: row.get::<_, i64>(0)?.cast_unsigned(),
        boss: row.get(1)?,
        progress: crate::numeric::to_f32(progress),
        secs: row.get::<_, i64>(3)?.cast_unsigned(),
        is_down: row.get(4)?,
        present_count: crate::numeric::to_usize(row.get::<_, i64>(5)?),
        stage_here: crate::numeric::to_usize(row.get::<_, i64>(6)?),
        stage: row.get(7)?,
        adds: crate::numeric::to_u32(row.get::<_, i64>(8)?),
        outcome: crate::numeric::to_u8(row.get::<_, i64>(9)?),
        world_version: crate::numeric::to_u32(row.get::<_, i64>(10)?),
        session_id: row.get::<_, i64>(11)?.cast_unsigned(),
        rows: Vec::new(),
    })
}
