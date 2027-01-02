use crate::game::state::GameState;
use crate::history::History;
use crate::vrchat::log::{all_logs, read_lines};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const MAX_PENDING_LINES: usize = 50_000;

#[derive(Default)]
pub(super) struct Archive {
    pub(super) database: Option<History>,
    key: Option<(String, u64)>,
    next: u64,
    have: Option<(u64, u64)>,
    end: u64,
    pending: Vec<(u64, String)>,
    pending_end: u64,
    is_live: bool,
}

pub(super) fn log_name(path: &Path) -> Option<String> {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
}

impl Archive {
    pub(super) fn settle(&mut self, is_live: bool) {
        if std::mem::replace(&mut self.is_live, is_live)
            && !is_live
            && let Some(database) = self.database.as_ref()
        {
            database.checkpoint();
        }
    }

    fn retry_pending(&mut self) {
        let Some(database) = self.database.as_mut() else {
            return;
        };
        let Some((name, _)) = self.key.as_ref() else {
            return;
        };
        if self.pending.is_empty() && self.pending_end <= self.end {
            return;
        }
        let skew = self.have.map_or(0, |(_, saved_skew)| saved_skew);
        let first = self.next.saturating_sub(skew);
        if database.archive(name, first, &self.pending, self.pending_end) {
            self.next += crate::numeric::to_u64(self.pending.len());
            self.pending.clear();
            self.end = self.end.max(self.pending_end);
        }
    }

    pub(super) fn flush(
        &mut self,
        path: Option<&Path>,
        pass: u64,
        kept: &[(u64, String)],
        end: u64,
    ) {
        if self.database.is_none() {
            return;
        }
        let Some(name) = path.and_then(log_name) else {
            return;
        };
        if self
            .key
            .as_ref()
            .is_none_or(|(saved_name, saved_pass)| *saved_name != name || *saved_pass != pass)
        {
            self.retry_pending();
            self.have = None;
            self.next = 0;
            self.end = 0;
            self.pending.clear();
            self.pending_end = 0;
            self.key = Some((name.clone(), pass));
        }
        if kept.is_empty() && self.pending.is_empty() && self.have.is_none() {
            if end > self.end {
                self.pending_end = self.pending_end.max(end);
                if let Some(database) = self.database.as_mut()
                    && database.archive(&name, 0, &[], self.pending_end)
                {
                    self.end = self.pending_end;
                }
            }
            return;
        }
        let Some(database) = self.database.as_mut() else {
            return;
        };
        let (have, skew) = *self
            .have
            .get_or_insert_with(|| database.resume(&name, kept));
        let count = crate::numeric::to_u64(kept.len());
        let stream_pos = self.next + crate::numeric::to_u64(self.pending.len());
        let skip = have.saturating_sub(stream_pos).min(count);
        if self.pending.is_empty() {
            self.next += skip;
        }
        self.pending
            .extend_from_slice(&kept[crate::numeric::to_usize(skip)..]);
        if self.pending.len() > MAX_PENDING_LINES {
            let overflow = self.pending.len() - MAX_PENDING_LINES;
            self.pending.drain(..overflow);
            self.next += crate::numeric::to_u64(overflow);
        }
        self.pending_end = self.pending_end.max(end);
        if !self.pending.is_empty() || self.pending_end > self.end {
            let first = self.next.saturating_sub(skew);
            if database.archive(&name, first, &self.pending, self.pending_end) {
                self.next += crate::numeric::to_u64(self.pending.len());
                self.pending.clear();
                self.end = self.end.max(self.pending_end);
            }
        }
    }
}

pub(super) fn backfill(
    game_state: &mut GameState,
    directory: Option<&Path>,
    mut database: Option<&mut History>,
) {
    let files = directory.map_or_default(all_logs);
    let newest = files.last().and_then(|file| log_name(file));
    let mut logs: BTreeMap<String, Option<PathBuf>> = files
        .iter()
        .filter_map(|file| Some((log_name(file)?, Some(file.clone()))))
        .collect();
    if let Some(database) = database.as_deref() {
        for name in database.logs() {
            logs.entry(name).or_insert(None);
        }
    }
    for (name, path) in logs {
        if newest.as_ref() == Some(&name) {
            continue;
        }
        match path {
            Some(path) => {
                let mut kept = Vec::new();
                let mut end = 0;
                let read = read_lines(&path, |line| {
                    if let Some((timestamp, lines)) = game_state.feed_kept(line) {
                        end = end.max(timestamp);
                        lines.push_to(timestamp, &mut kept);
                    }
                });
                if read.is_ok() {
                    if let Some(database) = database.as_deref_mut() {
                        let (have, skew) = database.resume(&name, &kept);
                        let have = crate::numeric::to_usize(have).min(kept.len());
                        let first = crate::numeric::to_u64(have).saturating_sub(skew);
                        database.archive(&name, first, &kept[have..], end);
                    }
                    game_state.log_rotated();
                }
            }
            None => {
                if let Some(database) = database.as_deref() {
                    let end = database.replay(&name, |timestamp, message| {
                        game_state.feed_message(timestamp, message);
                    });
                    game_state.seen(end);
                    game_state.log_rotated();
                }
            }
        }
    }
}
