use crate::game::state::GameState;
use crate::history::History;
use crate::vrchat::log::{all_logs, read_lines};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Archive {
    pub(super) database: Option<History>,
    key: Option<(String, u64)>,
    next: u64,
    have: Option<(u64, u64)>,
    end: u64,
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

    pub(super) fn flush(
        &mut self,
        path: Option<&Path>,
        pass: u64,
        kept: &[(u64, String)],
        end: u64,
    ) {
        let Some(database) = self.database.as_mut() else {
            return;
        };
        let Some(name) = path.and_then(log_name) else {
            return;
        };
        if self
            .key
            .as_ref()
            .is_none_or(|(saved_name, saved_pass)| *saved_name != name || *saved_pass != pass)
        {
            self.have = None;
            self.next = 0;
            self.end = 0;
            self.key = Some((name.clone(), pass));
        }
        if kept.is_empty() && self.have.is_none() {
            if end > self.end {
                database.archive(&name, 0, &[], end);
                self.end = end;
            }
            return;
        }
        let (have, skew) = *self
            .have
            .get_or_insert_with(|| database.resume(&name, kept));
        let count = crate::numeric::to_u64(kept.len());
        let skip = have.saturating_sub(self.next).min(count);
        let first = (self.next + skip).saturating_sub(skew);
        self.next += count;
        if skip < count || end > self.end {
            database.archive(&name, first, &kept[crate::numeric::to_usize(skip)..], end);
            self.end = self.end.max(end);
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
                    if let Some((timestamp, keep)) = game_state.feed_kept(line) {
                        end = end.max(timestamp);
                        if let Some(at) = keep {
                            kept.push((timestamp, line[at..].to_string()));
                        }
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
