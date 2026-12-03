use super::{History, PartyRecord, SavedRow, party_head};
use rusqlite::{OptionalExtension, params};

impl History {
    pub(crate) fn save_party(&mut self, record: &PartyRecord) {
        let _ = self.try_save_party(record);
    }

    fn try_save_party(&mut self, record: &PartyRecord) -> rusqlite::Result<()> {
        let transaction = self.database.transaction()?;
        let at = record.at.cast_signed();
        transaction.execute(
            "INSERT OR REPLACE INTO party_fights (at, boss, progress, secs, down, here) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                at,
                record.boss,
                f64::from(record.progress),
                record.secs.cast_signed(),
                record.is_down,
                crate::numeric::to_i64(record.present_count)
            ],
        )?;
        transaction.execute("INSERT INTO party_saves (at) VALUES (?1)", [at])?;
        transaction.execute("DELETE FROM party_rows WHERE at = ?1", [at])?;
        {
            let mut put = transaction.prepare_cached(
                "INSERT INTO party_rows (at, slot, name, you, dealt, taken) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for (slot, saved_row) in record.rows.iter().enumerate() {
                put.execute(params![
                    at,
                    crate::numeric::to_i64(slot),
                    saved_row.name,
                    saved_row.is_local_player,
                    saved_row.dealt.cast_signed(),
                    saved_row.taken.cast_signed()
                ])?;
            }
        }
        transaction.commit()
    }

    pub(super) fn party_rows(&self, at: u64, order: &str) -> Vec<SavedRow> {
        let Ok(mut query) = self.database.prepare(&format!(
            "SELECT name, you, dealt, taken FROM party_rows WHERE at = ?1 ORDER BY {order}"
        )) else {
            return Vec::new();
        };
        query
            .query_map([at.cast_signed()], |row| {
                Ok(SavedRow {
                    name: row.get(0)?,
                    is_local_player: row.get(1)?,
                    dealt: row.get::<_, i64>(2)?.cast_unsigned(),
                    taken: row.get::<_, i64>(3)?.cast_unsigned(),
                })
            })
            .map_or_default(|rows| rows.flatten().collect())
    }

    pub(crate) fn party_count(&self, skip: u64) -> usize {
        self.database
            .query_row(
                "SELECT COUNT(*) FROM party_fights WHERE at != ?1",
                [skip.cast_signed()],
                |row| row.get::<_, i64>(0),
            )
            .map_or(0, crate::numeric::to_usize)
    }

    pub(crate) fn party_page(&self, skip: u64, page: usize) -> Option<PartyRecord> {
        let head = self
            .database
            .query_row(
                "SELECT at, boss, progress, secs, down, here FROM party_fights \
                 WHERE at != ?1 ORDER BY at DESC LIMIT 1 OFFSET ?2",
                params![skip.cast_signed(), crate::numeric::to_i64(page)],
                party_head,
            )
            .optional()
            .ok()??;
        Some(PartyRecord {
            rows: self.party_rows(head.at, "dealt DESC, slot"),
            ..head
        })
    }
}
