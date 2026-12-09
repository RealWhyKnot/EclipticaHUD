use super::{History, PartyRecord, party_head};
use crate::game::event::Event;
use rusqlite::params;
use std::collections::HashMap;

impl History {
    pub(crate) fn usage_start(&mut self) {
        let _ = self.try_usage_start();
    }

    fn try_usage_start(&mut self) -> rusqlite::Result<()> {
        let transaction = self.database.transaction()?;
        transaction.execute(
            "INSERT INTO usage_cursor (name, n) \
             SELECT name, upto + (name < (SELECT MAX(name) FROM logs)) FROM log_ends WHERE true \
             ON CONFLICT (name) DO UPDATE SET n = MAX(n, excluded.n)",
            [],
        )?;
        transaction.execute(
            "INSERT INTO usage_cursor (name, n) \
             SELECT '#party', COALESCE(MAX(seq), 0) FROM party_saves WHERE true \
             ON CONFLICT (name) DO UPDATE SET n = MAX(n, excluded.n)",
            [],
        )?;
        transaction.execute(
            "INSERT OR REPLACE INTO usage_floor (name, n) \
             SELECT name, n FROM usage_cursor WHERE name NOT IN ('', '#party')",
            [],
        )?;
        transaction.execute(
            "INSERT OR REPLACE INTO meta (key, value) \
             SELECT 'party_floor', COALESCE(MAX(end_ts), 0) FROM logs",
            [],
        )?;
        transaction.execute(
            "INSERT INTO usage_cursor (name, n) \
             SELECT '', MAX(COALESCE((SELECT MAX(at) FROM party_fights), 0), \
                 COALESCE((SELECT MAX(end_ts) FROM logs), 0)) WHERE true \
             ON CONFLICT (name) DO UPDATE SET n = MAX(n, excluded.n)",
            [],
        )?;
        transaction.commit()
    }

    pub(crate) fn log_ends(&self) -> Vec<(String, u64)> {
        let Ok(mut query) = self
            .database
            .prepare("SELECT name, upto FROM log_ends ORDER BY name")
        else {
            return Vec::new();
        };
        query
            .query_map([], |row| {
                Ok((row.get(0)?, row.get::<_, i64>(1)?.cast_unsigned()))
            })
            .map_or_default(|rows| rows.flatten().collect())
    }

    pub(crate) fn last_world_meta_before(&self, log_name: &str) -> Option<String> {
        self.database
            .query_row(
                "SELECT msgs.text FROM lines \
                 JOIN logs ON logs.id = lines.log \
                 JOIN msgs ON msgs.id = lines.msg \
                 WHERE logs.name < ?1 \
                 AND msgs.text GLOB 'ECLIPTICA_META *' \
                 AND msgs.text NOT GLOB 'ECLIPTICA_META version=0 *' \
                 ORDER BY logs.name DESC, lines.n DESC LIMIT 1",
                [log_name],
                |row| row.get(0),
            )
            .ok()
    }

    pub(crate) fn usage_cursors(&self) -> HashMap<String, u64> {
        let Ok(mut query) = self.database.prepare("SELECT name, n FROM usage_cursor") else {
            return HashMap::new();
        };
        query
            .query_map([], |row| {
                Ok((row.get(0)?, row.get::<_, i64>(1)?.cast_unsigned()))
            })
            .map_or_default(|rows| rows.flatten().collect())
    }

    pub(crate) fn usage_floors(&self) -> HashMap<String, u64> {
        let Ok(mut query) = self.database.prepare("SELECT name, n FROM usage_floor") else {
            return HashMap::new();
        };
        query
            .query_map([], |row| {
                Ok((row.get(0)?, row.get::<_, i64>(1)?.cast_unsigned()))
            })
            .map_or_default(|rows| rows.flatten().collect())
    }

    pub(crate) fn snapshot<Out>(&self, action: impl FnOnce() -> Out) -> Out {
        let has_begun = self.database.execute_batch("BEGIN").is_ok();
        let out = action();
        if has_begun && self.database.execute_batch("COMMIT").is_err() {
            let _ = self.database.execute_batch("ROLLBACK");
        }
        out
    }

    pub(crate) fn usage_commit(&mut self, cursors: &[(String, u64)]) -> bool {
        self.try_usage_commit(cursors).is_ok()
    }

    fn try_usage_commit(&mut self, cursors: &[(String, u64)]) -> rusqlite::Result<()> {
        let transaction = self.database.transaction()?;
        {
            let mut put = transaction.prepare_cached(
                "INSERT INTO usage_cursor (name, n) VALUES (?1, ?2) \
                 ON CONFLICT (name) DO UPDATE SET n = MAX(n, excluded.n)",
            )?;
            for (name, cursor) in cursors {
                put.execute(params![name, (*cursor).cast_signed()])?;
            }
        }
        transaction.commit()
    }

    pub(crate) fn party_saved_after(&self, sequence: u64, limit: usize) -> Vec<(u64, PartyRecord)> {
        let Ok(mut query) = self.database.prepare(
            "SELECT party_fights.at, boss, progress, secs, down, here, \
             stage_here, stage, adds, outcome, world_ver, session_id, last FROM party_fights \
             JOIN (SELECT at, MAX(seq) AS last FROM party_saves GROUP BY at) AS s \
             ON s.at = party_fights.at WHERE last > ?1 AND party_fights.at > COALESCE( \
             (SELECT CAST(value AS INTEGER) FROM meta WHERE key = 'party_floor'), 0) \
             ORDER BY last LIMIT ?2",
        ) else {
            return Vec::new();
        };
        let heads: Vec<(u64, PartyRecord)> = query
            .query_map(
                params![sequence.cast_signed(), crate::numeric::to_i64(limit)],
                |row| Ok((row.get::<_, i64>(12)?.cast_unsigned(), party_head(row)?)),
            )
            .map_or_default(|rows| rows.flatten().collect());
        heads
            .into_iter()
            .map(|(sequence, head)| {
                let rows = self.party_rows(head.at, "slot");
                (sequence, PartyRecord { rows, ..head })
            })
            .collect()
    }

    pub(crate) fn known_names(&self) -> (Vec<String>, Vec<String>) {
        let mut own_names = Vec::new();
        let mut names = Vec::new();
        if let Ok(mut query) = self.database.prepare(
            "SELECT text FROM msgs WHERE text LIKE 'User Authenticated: %' \
             OR text LIKE '[Behaviour] OnPlayerJoined %' OR text LIKE '[Behaviour] OnPlayerLeft %' \
             OR text LIKE 'ownership of % transferred to %'",
        ) && let Ok(rows) = query.query_map([], |row| row.get::<_, String>(0))
        {
            for message in rows.flatten() {
                match crate::game::event::parse_message(&message) {
                    Some(Event::SelfName { name, .. }) => own_names.push(name),
                    Some(
                        Event::PlayerJoined { name, .. }
                        | Event::PlayerLeft { name, .. }
                        | Event::Ownership { player: name, .. },
                    ) => names.push(name),
                    _ => {}
                }
            }
        }
        if let Ok(mut query) = self
            .database
            .prepare("SELECT DISTINCT name, you FROM party_rows")
            && let Ok(rows) = query.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
            })
        {
            for (name, is_local_player) in rows.flatten() {
                if is_local_player {
                    own_names.push(name);
                } else {
                    names.push(name);
                }
            }
        }
        own_names.sort();
        own_names.dedup();
        names.sort();
        names.dedup();
        names.retain(|known| own_names.binary_search(known).is_err());
        (own_names, names)
    }

    pub(crate) fn salt(&self) -> String {
        let found = self
            .database
            .query_row("SELECT value FROM meta WHERE key = 'salt'", [], |row| {
                row.get::<_, String>(0)
            })
            .ok();
        if let Some(salt) = found {
            return salt;
        }
        let salt = format!(
            "{:016x}{:016x}",
            crate::relay::random(),
            crate::relay::random()
        );
        let _ = self.database.execute(
            "INSERT OR IGNORE INTO meta (key, value) VALUES ('salt', ?1)",
            [&salt],
        );
        self.database
            .query_row("SELECT value FROM meta WHERE key = 'salt'", [], |row| {
                row.get(0)
            })
            .unwrap_or(salt)
    }
}
