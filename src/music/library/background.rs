use super::super::Status;
use super::super::compress::CompressError;
use super::super::fetch::{
    Cancel, FetchError, cache_size_bytes, cached, cached_ready, is_media, is_opus_cached,
    prune_unused, sweep_parts,
};
use super::super::tracks::{self, VideoId};
use super::worker::{LoadError, Start};
use super::{COMPRESS_GAP, COMPRESS_RETRY, Library, PREFETCH_GAP, PREFETCH_RETRY};
use std::time::{Duration, Instant};
use tracing::{debug, info};

impl Library {
    pub(super) fn rebuild_prefetch_queue(&mut self) {
        let Some(directory) = self.directory.as_deref() else {
            return;
        };
        let busy = self.prefetching.as_ref().map(|prefetch| prefetch.0);
        let order = tracks::prefetch_order_for(self.use_redone_stage_music);
        self.queue = order
            .into_iter()
            .filter(|&id| Some(id) != busy && cached_ready(directory, id).is_none())
            .collect();
    }

    pub(super) fn rebuild_compress_queue(&mut self) {
        let Some(directory) = self.directory.as_deref() else {
            return;
        };
        let busy_compress = self.compressing.as_ref().map(|compress| compress.0);
        let mut to_compress: Vec<(u64, VideoId)> = tracks::all()
            .into_iter()
            .filter(|&id| {
                Some(id) != busy_compress
                    && !is_opus_cached(directory, id.as_str())
                    && is_media(&cached(directory, id))
            })
            .map(|id| {
                let bytes =
                    std::fs::metadata(cached(directory, id)).map_or(0, |metadata| metadata.len());
                (bytes, id)
            })
            .collect();
        to_compress.sort_by_key(|(bytes, _)| std::cmp::Reverse(*bytes));
        self.compress_queue = to_compress.into_iter().map(|(_, id)| id).collect();
    }

    pub(super) fn refresh_cache_bytes(&self, status: &Status) {
        let bytes = self.directory.as_deref().map_or(0, cache_size_bytes);
        status.set_cache_bytes(bytes);
    }

    pub(super) fn maybe_prune(&mut self, status: &Status) {
        if self.has_pruned || self.is_paused {
            return;
        }
        self.has_pruned = true;
        let removed = self.directory.as_deref().is_some_and(prune_unused);
        if removed {
            self.rebuild_prefetch_queue();
            self.rebuild_compress_queue();
        }
        if self.directory.is_some() {
            self.refresh_cache_bytes(status);
        }
    }

    pub(super) fn needs_compression(&self, id: VideoId) -> bool {
        self.directory.as_deref().is_some_and(|folder| {
            !is_opus_cached(folder, id.as_str()) && is_media(&cached(folder, id))
        })
    }

    pub(super) fn has_compress_failed_within(&self, id: VideoId, window: Duration) -> bool {
        self.compress_failed_at
            .get(&id)
            .is_some_and(|failed_at| failed_at.elapsed() < window)
    }

    pub(super) fn enqueue_compress(&mut self, id: VideoId) {
        if !self.is_paused
            && self.needs_compression(id)
            && self
                .compressing
                .as_ref()
                .is_none_or(|(busy, _, _)| *busy != id)
            && !self.compress_queue.contains(&id)
        {
            self.compress_queue.push_back(id);
        }
    }

    pub(super) fn fetched(&mut self, id: VideoId, result: Result<(), FetchError>, status: &Status) {
        let entry_epoch = self.prefetching.take().map(|(_, _, epoch)| epoch);
        self.next_at = self.next_at.max(Instant::now() + PREFETCH_GAP);
        let was_cleared = entry_epoch.is_some_and(|epoch| epoch != self.cache_epoch);
        match result {
            Ok(()) => {
                if !was_cleared {
                    self.failed_at.remove(&id);
                    debug!("{id} cached");
                    self.enqueue_compress(id);
                }
                self.refresh_cache_bytes(status);
            }
            Err(FetchError::Cancelled) => {
                if !self.is_paused && !was_cleared && !self.queue.contains(&id) {
                    self.queue.push_front(id);
                }
            }
            Err(error) => {
                if !was_cleared {
                    self.report(id, &LoadError::Fetch(error));
                }
            }
        }
        if self.queue.is_empty() && !self.is_paused {
            info!("music track cache pass finished");
        }
    }

    pub(super) fn compressed(
        &mut self,
        id: VideoId,
        result: Result<(), CompressError>,
        status: &Status,
    ) {
        let entry_epoch = self.compressing.take().map(|(_, _, epoch)| epoch);
        self.next_at = self.next_at.max(Instant::now() + COMPRESS_GAP);
        let was_cleared = entry_epoch.is_some_and(|epoch| epoch != self.cache_epoch);
        match result {
            Ok(()) => {
                if !was_cleared {
                    self.compress_failed_at.remove(&id);
                    debug!("{id} compressed to opus");
                }
                self.refresh_cache_bytes(status);
            }
            Err(CompressError::Cancelled) => {
                if !self.is_paused && !was_cleared && !self.compress_queue.contains(&id) {
                    self.compress_queue.push_front(id);
                }
            }
            Err(error) => {
                if !was_cleared {
                    self.compress_failed_at.insert(id, Instant::now());
                    debug!("{id} opus compression deferred: {error}");
                }
            }
        }
        if self.compress_queue.is_empty() && !self.is_paused {
            info!("music cache compression pass finished");
        }
    }

    pub(super) fn resume(&mut self) {
        self.is_paused = false;
        self.rebuild_prefetch_queue();
        let Some(directory) = self.directory.as_deref() else {
            return;
        };
        sweep_parts(directory);
        self.rebuild_compress_queue();
        if !self.compress_queue.is_empty() {
            info!(
                "compressing {} cached music tracks to opus in the background",
                self.compress_queue.len()
            );
        }
        if !self.queue.is_empty() {
            info!(
                "caching {} music tracks in the background",
                self.queue.len()
            );
        }
    }

    pub(super) fn next_prefetch(&mut self, status: &Status) -> Option<Start> {
        if !self.can_prefetch() || Instant::now() < self.next_at {
            return None;
        }
        self.maybe_prune(status);
        while let Some(id) = self.compress_queue.pop_front() {
            if !self.needs_compression(id) || self.has_compress_failed_within(id, COMPRESS_RETRY) {
                continue;
            }
            let cancel = Cancel::default();
            self.compressing = Some((id, cancel.clone(), self.cache_epoch));
            return Some(Start::Compress(id, cancel));
        }
        while let Some(id) = self.queue.pop_front() {
            if self.is_cached(id) || self.has_failed_within(id, PREFETCH_RETRY) {
                continue;
            }
            let cancel = Cancel::default();
            self.prefetching = Some((id, cancel.clone(), self.cache_epoch));
            return Some(Start::Prefetch(id, cancel));
        }
        None
    }
}
