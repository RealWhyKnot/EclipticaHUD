use super::{History, PartyRecord, SavedRow, party_head};
use rusqlite::{OptionalExtension, params};

impl History {
    pub(crate) fn save_party(&mut self, record: &PartyRecord) {
        let _ = self.try_save_party(record);
    }

    fn try_save_party(&mut self, record: &PartyRecord) -> rusqlite::Result<()> {
        let transaction = self.database.transaction()?;
        let at = record.at.cast_signed();
        let progress = if record.progress.is_finite() && record.progress >= 0.0 {
            f64::from(record.progress)
        } else {
            0.0
        };
        transaction.execute(
            "INSERT OR REPLACE INTO party_fights \
             (at, boss, progress, secs, down, here, stage_here, stage, adds, outcome, world_ver, session_id) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                at,
                record.boss,
                progress,
                record.secs.cast_signed(),
                record.is_down,
                crate::numeric::to_i64(record.present_count),
                crate::numeric::to_i64(record.stage_here),
                record.stage,
                i64::from(record.adds),
                i64::from(record.outcome),
                i64::from(record.world_version),
                record.session_id.cast_signed(),
            ],
        )?;
        transaction.execute("INSERT INTO party_saves (at) VALUES (?1)", [at])?;
        transaction.execute("DELETE FROM party_rows WHERE at = ?1", [at])?;
        {
            let mut put = transaction.prepare_cached(
                "INSERT INTO party_rows \
                 (at, slot, name, you, dealt, taken, boss_strike, boss_non_strike, max_dealt, flags, class_id) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )?;
            for (slot, saved_row) in record.rows.iter().enumerate() {
                put.execute(params![
                    at,
                    crate::numeric::to_i64(slot),
                    saved_row.name,
                    saved_row.is_local_player,
                    saved_row.dealt.cast_signed(),
                    saved_row.taken.cast_signed(),
                    saved_row.boss_strike.cast_signed(),
                    saved_row.boss_non_strike.cast_signed(),
                    i64::from(saved_row.max_dealt),
                    i64::from(saved_row.flags),
                    i64::from(saved_row.class_id),
                ])?;
            }
        }
        transaction.commit()
    }

    pub(super) fn party_rows(&self, at: u64, order: &str) -> Vec<SavedRow> {
        let Ok(mut query) = self.database.prepare(&format!(
            "SELECT name, you, dealt, taken, boss_strike, boss_non_strike, max_dealt, flags, class_id \
             FROM party_rows WHERE at = ?1 ORDER BY {order}"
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
                    boss_strike: row.get::<_, i64>(4)?.cast_unsigned(),
                    boss_non_strike: row.get::<_, i64>(5)?.cast_unsigned(),
                    max_dealt: crate::numeric::to_u32(row.get::<_, i64>(6)?),
                    flags: crate::numeric::to_u8(row.get::<_, i64>(7)?),
                    class_id: crate::numeric::to_u8(row.get::<_, i64>(8)?),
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
                "SELECT at, boss, progress, secs, down, here, stage_here, stage, adds, outcome, world_ver, session_id \
                 FROM party_fights WHERE at != ?1 ORDER BY at DESC LIMIT 1 OFFSET ?2",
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
