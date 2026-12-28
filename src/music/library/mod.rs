mod worker;

use super::Status;
use super::com::Apartment;
use super::compress::CompressError;
#[cfg(test)]
use super::decode::DecodeError;
use super::decode::MediaFoundation;
use super::fetch::{
    Cancel, FetchError, cache_directory, cache_size_bytes, cached, cached_ready, clear_cache_dir,
    is_media, is_opus_cached, prune_unused, sweep_parts,
};
use super::output::Command;
use super::pcm::{Clip, Fill};
use super::resolve::ResolveError;
use super::tracks::{self, Track, VideoId};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};
#[cfg(test)]
use worker::is_clip_wanted;
pub(crate) use worker::{Job, fill};
use worker::{LoadError, LoadId, Start, spawn};

const PREFETCH_GAP: Duration = Duration::from_millis(200);
const COMPRESS_GAP: Duration = Duration::from_millis(1200);
const RATE_LIMIT_PAUSE: Duration = Duration::from_secs(60);
const PREFETCH_RETRY: Duration = Duration::from_mins(10);
const COMPRESS_RETRY: Duration = Duration::from_mins(10);
const NEED_RETRY: Duration = Duration::from_secs(30);
const READY_CLIPS: usize = 2;

struct ActiveLoad {
    id: LoadId,
    track: Track,
    cancel: Cancel,
    is_demanded: bool,
}

struct Library {
    directory: Option<PathBuf>,
    queue: VecDeque<VideoId>,
    compress_queue: VecDeque<VideoId>,
    is_paused: bool,
    use_redone_stage_music: bool,
    has_pruned: bool,
    next_at: Instant,
    failed_at: HashMap<VideoId, Instant>,
    compress_failed_at: HashMap<VideoId, Instant>,
    warned: HashSet<VideoId>,
    ready: VecDeque<(Track, Arc<Clip>)>,
    loads: Vec<ActiveLoad>,
    next_load: u64,
    prefetching: Option<(VideoId, Cancel)>,
    compressing: Option<(VideoId, Cancel)>,
}

impl Library {
    fn new(directory: Option<PathBuf>) -> Library {
        Library {
            directory,
            queue: VecDeque::new(),
            compress_queue: VecDeque::new(),
            is_paused: true,
            use_redone_stage_music: true,
            has_pruned: false,
            next_at: Instant::now(),
            failed_at: HashMap::new(),
            compress_failed_at: HashMap::new(),
            warned: HashSet::new(),
            ready: VecDeque::new(),
            loads: Vec::new(),
            next_load: 0,
            prefetching: None,
            compressing: None,
        }
    }

    fn handle(&mut self, job: Job, audio: &Sender<Command>, status: &Status) -> Option<Start> {
        match job {
            Job::Need(track) => return self.need(track, audio),
            Job::Warm(track) => return self.warm(track),
            Job::SetRedoneStageMusic(is_enabled) => self.set_redone_stage_music(is_enabled),
            Job::ReloadCatalog => self.reload_catalog(),
            Job::Resume => self.resume(),
            Job::Pause => self.pause(),
            Job::ClearCache => self.clear_cache(status),
            Job::Quit => self.stop(),
            Job::Started(track) => self.started(track, audio, status),
            Job::Finished(serial, track, result) => {
                return self.finished(serial, track, result, audio, status);
            }
            Job::Fetched(id, result) => self.fetched(id, result, status),
            Job::Compressed(id, result) => self.compressed(id, result, status),
        }
        None
    }

    fn set_redone_stage_music(&mut self, is_enabled: bool) {
        if self.use_redone_stage_music == is_enabled {
            return;
        }
        self.use_redone_stage_music = is_enabled;
        if !self.is_paused {
            self.rebuild_prefetch_queue();
        }
    }

    fn reload_catalog(&mut self) {
        self.has_pruned = false;
        self.failed_at.clear();
        self.compress_failed_at.clear();
        if !self.is_paused {
            self.rebuild_prefetch_queue();
            self.rebuild_compress_queue();
        }
    }

    fn rebuild_prefetch_queue(&mut self) {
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

    fn rebuild_compress_queue(&mut self) {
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

    fn refresh_cache_bytes(&self, status: &Status) {
        let bytes = self.directory.as_deref().map_or(0, cache_size_bytes);
        status.set_cache_bytes(bytes);
    }

    fn maybe_prune(&mut self, status: &Status) {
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

    fn is_cached(&self, id: VideoId) -> bool {
        self.directory
            .as_deref()
            .is_some_and(|folder| cached_ready(folder, id).is_some())
    }

    fn needs_compression(&self, id: VideoId) -> bool {
        self.directory.as_deref().is_some_and(|folder| {
            !is_opus_cached(folder, id.as_str()) && is_media(&cached(folder, id))
        })
    }

    fn has_compress_failed_within(&self, id: VideoId, window: Duration) -> bool {
        self.compress_failed_at
            .get(&id)
            .is_some_and(|failed_at| failed_at.elapsed() < window)
    }

    fn enqueue_compress(&mut self, id: VideoId) {
        if !self.is_paused
            && self.needs_compression(id)
            && self
                .compressing
                .as_ref()
                .is_none_or(|(busy, _)| *busy != id)
            && !self.compress_queue.contains(&id)
        {
            self.compress_queue.push_back(id);
        }
    }

    fn has_failed_within(&self, id: VideoId, window: Duration) -> bool {
        self.failed_at
            .get(&id)
            .is_some_and(|failed_at| failed_at.elapsed() < window)
    }

    fn ready_clip(&mut self, track: Track) -> Option<Arc<Clip>> {
        let at = self.ready.iter().position(|(have, _)| *have == track)?;
        let entry = self.ready.remove(at)?;
        let clip = Arc::clone(&entry.1);
        self.ready.push_back(entry);
        Some(clip)
    }

    fn is_load_cancelled(&self, track: Track) -> bool {
        self.loads
            .iter()
            .any(|load| load.track == track && load.cancel.is_cancelled())
            && !self
                .loads
                .iter()
                .any(|load| load.track == track && !load.cancel.is_cancelled())
    }

    fn warm(&mut self, track: Track) -> Option<Start> {
        if self.is_load_cancelled(track) {
            self.ready
                .retain(|(have, clip)| *have != track || clip.read().fill() == Fill::Done);
        }
        if self.ready.iter().any(|(have, _)| *have == track)
            || self.has_failed_within(track.id, NEED_RETRY)
        {
            return None;
        }
        Some(self.load(track, false))
    }

    fn need(&mut self, track: Track, audio: &Sender<Command>) -> Option<Start> {
        if self.is_load_cancelled(track) {
            self.ready
                .retain(|(have, clip)| *have != track || clip.read().fill() == Fill::Done);
        }
        if let Some(clip) = self.ready_clip(track) {
            if clip.read().has_audio() {
                let _ = audio.send(Command::Loaded(track, clip));
            }
            if let Some(active) = self
                .loads
                .iter_mut()
                .find(|load| load.track == track && !load.cancel.is_cancelled())
            {
                active.is_demanded = true;
                return None;
            }
            return self.warm_next_phase(track);
        }
        if self.has_failed_within(track.id, NEED_RETRY) {
            let _ = audio.send(Command::Failed(track));
            return None;
        }
        Some(self.load(track, true))
    }

    fn load(&mut self, track: Track, is_demanded: bool) -> Start {
        if let Some((busy, cancel)) = &self.compressing {
            cancel.cancel();
            if !self.compress_queue.contains(busy) {
                self.compress_queue.push_front(*busy);
            }
        }
        if !self.is_cached(track.id) {
            if let Some((busy, cancel)) = &self.prefetching {
                cancel.cancel();
                if *busy != track.id && !self.queue.contains(busy) {
                    self.queue.push_front(*busy);
                }
            }
            if is_demanded {
                let mut cancelled = Vec::new();
                for load in &self.loads {
                    if !load.is_demanded
                        && !load.cancel.is_cancelled()
                        && load.track != track
                        && !self.is_cached(load.track.id)
                    {
                        load.cancel.cancel();
                        cancelled.push(load.track);
                    }
                }
                for stale in cancelled {
                    if !self
                        .loads
                        .iter()
                        .any(|load| load.track == stale && !load.cancel.is_cancelled())
                    {
                        self.ready
                            .retain(|(have, clip)| *have != stale || clip.read().has_audio());
                    }
                }
            }
        }
        let (clip, cancel) = (Arc::new(Clip::default()), Cancel::default());
        self.ready.push_back((track, Arc::clone(&clip)));
        if self.ready.len() > READY_CLIPS
            && let Some((old, _)) = self.ready.pop_front()
        {
            for load in self.loads.iter().filter(|load| load.track == old) {
                load.cancel.cancel();
            }
        }
        let serial = LoadId(self.next_load);
        self.next_load += 1;
        self.loads.push(ActiveLoad {
            id: serial,
            track,
            cancel: cancel.clone(),
            is_demanded,
        });
        Start::Load(serial, track, clip, cancel)
    }

    fn warm_next_phase(&mut self, track: Track) -> Option<Start> {
        tracks::next_phase(track)
            .filter(|next| {
                !self.is_paused
                    && !self.ready.iter().any(|(have, _)| have == next)
                    && !self.has_failed_within(next.id, NEED_RETRY)
            })
            .map(|next| self.load(next, false))
    }

    fn started(&mut self, track: Track, audio: &Sender<Command>, status: &Status) {
        if let Some((_, clip)) = self.ready.iter().find(|(have, _)| *have == track) {
            let _ = audio.send(Command::Loaded(track, Arc::clone(clip)));
        }
        self.maybe_prune(status);
    }

    fn finished(
        &mut self,
        serial: LoadId,
        track: Track,
        result: Result<(), LoadError>,
        audio: &Sender<Command>,
        status: &Status,
    ) -> Option<Start> {
        let is_demanded = self
            .loads
            .iter()
            .find(|load| load.id == serial)
            .is_some_and(|load| load.is_demanded);
        self.loads.retain(|load| load.id != serial);
        self.ready
            .retain(|(_, clip)| clip.read().fill() != Fill::Failed);
        match result {
            Ok(()) => {
                self.failed_at.remove(&track.id);
                self.enqueue_compress(track.id);
                self.refresh_cache_bytes(status);
                if is_demanded {
                    return self.warm_next_phase(track);
                }
            }
            Err(error) if error.is_cancel() => {}
            Err(error) => {
                self.report(track.id, &error);
                let _ = audio.send(Command::Failed(track));
            }
        }
        None
    }

    fn fetched(&mut self, id: VideoId, result: Result<(), FetchError>, status: &Status) {
        self.prefetching = None;
        self.next_at = self.next_at.max(Instant::now() + PREFETCH_GAP);
        match result {
            Ok(()) => {
                self.failed_at.remove(&id);
                debug!("{id} cached");
                self.enqueue_compress(id);
                self.refresh_cache_bytes(status);
            }
            Err(FetchError::Cancelled) => {
                if !self.is_paused && !self.queue.contains(&id) {
                    self.queue.push_front(id);
                }
            }
            Err(error) => self.report(id, &LoadError::Fetch(error)),
        }
        if self.queue.is_empty() && !self.is_paused {
            info!("music track cache pass finished");
        }
    }

    fn compressed(&mut self, id: VideoId, result: Result<(), CompressError>, status: &Status) {
        self.compressing = None;
        self.next_at = self.next_at.max(Instant::now() + COMPRESS_GAP);
        match result {
            Ok(()) => {
                self.compress_failed_at.remove(&id);
                debug!("{id} compressed to opus");
                self.refresh_cache_bytes(status);
            }
            Err(CompressError::Cancelled) => {
                if !self.is_paused && !self.compress_queue.contains(&id) {
                    self.compress_queue.push_front(id);
                }
            }
            Err(error) => {
                self.compress_failed_at.insert(id, Instant::now());
                debug!("{id} opus compression deferred: {error}");
            }
        }
        if self.compress_queue.is_empty() && !self.is_paused {
            info!("music cache compression pass finished");
        }
    }

    fn report(&mut self, id: VideoId, error: &LoadError) {
        self.failed_at.insert(id, Instant::now());
        if matches!(
            error,
            LoadError::Fetch(FetchError::Resolve(ResolveError::RateLimited))
        ) {
            self.next_at = Instant::now() + RATE_LIMIT_PAUSE;
        }
        if self.warned.insert(id) {
            warn!("music track {id} unavailable: {error}");
        }
    }

    fn resume(&mut self) {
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

    fn pause(&mut self) {
        self.is_paused = true;
        self.queue.clear();
        self.compress_queue.clear();
        if let Some((_, cancel)) = &self.prefetching {
            cancel.cancel();
        }
        if let Some((_, cancel)) = &self.compressing {
            cancel.cancel();
        }
        for load in &self.loads {
            load.cancel.cancel();
        }
    }

    fn clear_cache(&mut self, status: &Status) {
        self.queue.clear();
        self.compress_queue.clear();
        if let Some((_, cancel)) = &self.prefetching {
            cancel.cancel();
        }
        if let Some((_, cancel)) = &self.compressing {
            cancel.cancel();
        }
        for load in &self.loads {
            load.cancel.cancel();
        }
        self.ready.clear();
        self.failed_at.clear();
        self.compress_failed_at.clear();
        self.warned.clear();
        let remaining = self.directory.as_deref().map_or(0, clear_cache_dir);
        status.set_cache_bytes(remaining);
    }

    fn stop(&mut self) {
        self.pause();
        self.ready.clear();
    }

    fn can_prefetch(&self) -> bool {
        !self.is_paused
            && self.prefetching.is_none()
            && self.compressing.is_none()
            && self.loads.is_empty()
            && (!self.queue.is_empty() || !self.compress_queue.is_empty())
    }

    fn wait(&self) -> Option<Duration> {
        self.can_prefetch()
            .then(|| self.next_at.saturating_duration_since(Instant::now()))
    }

    fn next_prefetch(&mut self, status: &Status) -> Option<Start> {
        if !self.can_prefetch() || Instant::now() < self.next_at {
            return None;
        }
        self.maybe_prune(status);
        while let Some(id) = self.compress_queue.pop_front() {
            if !self.needs_compression(id) || self.has_compress_failed_within(id, COMPRESS_RETRY) {
                continue;
            }
            let cancel = Cancel::default();
            self.compressing = Some((id, cancel.clone()));
            return Some(Start::Compress(id, cancel));
        }
        while let Some(id) = self.queue.pop_front() {
            if self.is_cached(id) || self.has_failed_within(id, PREFETCH_RETRY) {
                continue;
            }
            let cancel = Cancel::default();
            self.prefetching = Some((id, cancel.clone()));
            return Some(Start::Prefetch(id, cancel));
        }
        None
    }
}

pub(super) fn run(
    receiver: &Receiver<Job>,
    jobs: &Sender<Job>,
    audio: &Sender<Command>,
    status: &Status,
) {
    let _apartment = Apartment::enter();
    let media = MediaFoundation::start();
    if let Err(error) = &media {
        warn!("old music can't decode audio: {error}");
    }
    let mut library = Library::new(cache_directory());
    library.refresh_cache_bytes(status);
    loop {
        let job = match library.wait() {
            Some(limit) => match receiver.recv_timeout(limit) {
                Ok(job) => Some(job),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => Some(Job::Quit),
            },
            None => Some(receiver.recv().unwrap_or(Job::Quit)),
        };
        if matches!(job, Some(Job::Quit)) {
            library.stop();
            return;
        }
        let started = job.and_then(|job| library.handle(job, audio, status));
        for start in started.into_iter().chain(library.next_prefetch(status)) {
            spawn(start, library.directory.clone(), jobs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{TryRecvError, channel};

    const FIRST: Track =
        Track::looped("_ysPpT7-f4o", 6_920, 9_921, 144_841).with_entry(3_200, 2_200);
    const SECOND: Track =
        Track::looped("_ysPpT7-f4o", 254_500, 313_417, 388_004).with_entry(3_200, 2_200);
    const OTHER: Track =
        Track::looped("-3rqQ2FshHE", 4_390, 43_234, 165_689).with_entry(12_700, 1_200);

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new(name: &str) -> TestDirectory {
            let path =
                std::env::temp_dir().join(format!("ehud-library-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&path).expect("temp dir is writable");
            TestDirectory(path)
        }

        fn cache(&self, id: VideoId) {
            std::fs::write(cached(&self.0, id), b"\0\0\0\x18ftypdash")
                .expect("temp file is writable");
        }

        fn cache_opus(&self, id: VideoId) {
            let pcm = vec![1_000i16; super::super::pcm::MIN_FRAMES * super::super::pcm::CHANNELS];
            super::super::compress::encode_pcm_to_opus(
                &pcm,
                tracks::cache_window(id.as_str()),
                &super::super::fetch::cached_opus(&self.0, id.as_str()),
            )
            .expect("test opus writes");
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn library(directory: &TestDirectory) -> Library {
        let mut library = Library::new(Some(directory.0.clone()));
        library.resume();
        library
    }

    fn loaded(clip: &Clip) {
        clip.append(&vec![1000; 4 * 2400]);
    }

    fn start_prefetch(library: &mut Library, status: &Status) -> (VideoId, Cancel) {
        match library.next_prefetch(status) {
            Some(Start::Prefetch(id, cancel)) => (id, cancel),
            _ => panic!("a prefetch should start"),
        }
    }

    fn start_load(start: Option<Start>) -> (LoadId, Track, Arc<Clip>, Cancel) {
        match start {
            Some(Start::Load(serial, track, clip, cancel)) => (serial, track, clip, cancel),
            _ => panic!("a load should start"),
        }
    }

    #[test]
    fn a_need_starts_loading_at_once_while_a_prefetch_downloads() {
        let directory = TestDirectory::new("need");
        let mut library = library(&directory);
        let status = Status::default();
        let (audio, _commands) = channel();
        let (busy, prefetch) = start_prefetch(&mut library, &status);
        assert_ne!(busy, OTHER.id);
        let (_, track, _, _) = start_load(library.need(OTHER, &audio));
        assert_eq!(track, OTHER);
        assert!(prefetch.is_cancelled());
        assert_eq!(library.queue.front(), Some(&busy));
        assert!(library.next_prefetch(&status).is_none());
    }

    #[test]
    fn a_cached_need_leaves_the_prefetch_running() {
        let directory = TestDirectory::new("cached");
        directory.cache_opus(OTHER.id);
        let mut library = library(&directory);
        let status = Status::default();
        let (audio, _commands) = channel();
        let (_, prefetch) = start_prefetch(&mut library, &status);
        start_load(library.need(OTHER, &audio));
        assert!(!prefetch.is_cancelled());
    }

    #[test]
    fn existing_m4a_queues_compression_and_need_preempts_it() {
        let directory = TestDirectory::new("compress_preempt");
        directory.cache(OTHER.id);
        let mut library = library(&directory);
        let status = Status::default();
        let (audio, _commands) = channel();
        let Some(Start::Compress(compress_id, compress_cancel)) = library.next_prefetch(&status)
        else {
            panic!("existing m4a should start background compression");
        };
        assert_eq!(compress_id, OTHER.id);
        start_load(library.need(FIRST, &audio));
        assert!(compress_cancel.is_cancelled());
        assert_eq!(library.compress_queue.front(), Some(&OTHER.id));
    }

    #[test]
    fn prefetching_waits_for_running_loads_and_the_gap() {
        let directory = TestDirectory::new("wait");
        let mut library = library(&directory);
        let status = Status::default();
        let (audio, _commands) = channel();
        let (serial, track, clip, _) = start_load(library.need(OTHER, &audio));
        assert_eq!(library.wait(), None);
        assert!(library.next_prefetch(&status).is_none());
        loaded(&clip);
        assert!(clip.finish());
        library.finished(serial, track, Ok(()), &audio, &status);
        assert!(library.wait().is_some());
        start_prefetch(&mut library, &status);
        assert_eq!(library.wait(), None);
        let (busy, _) = library.prefetching.clone().expect("a prefetch is running");
        library.fetched(busy, Err(FetchError::Download(Some(22))), &status);
        let wait = library.wait().expect("more tracks are queued");
        assert!(wait > Duration::ZERO && wait <= PREFETCH_GAP);
        assert!(library.next_prefetch(&status).is_none());
    }

    #[test]
    fn resume_queues_tracks_in_encounter_priority_order() {
        let directory = TestDirectory::new("priority");
        let queued_library = library(&directory);
        let expected = tracks::prefetch_order();
        let actual: Vec<VideoId> = queued_library.queue.iter().copied().collect();
        assert_eq!(actual, expected);
        assert_eq!(actual.first().copied(), Some(tracks::lobby().id));
    }

    #[test]
    fn demanded_uncached_load_preempts_uncached_warm_load() {
        let directory = TestDirectory::new("preempt_warm");
        let mut uncached_library = library(&directory);
        let status = Status::default();
        let (audio, _commands) = channel();
        let (live_serial, live_track, live_clip, live_cancel) =
            start_load(uncached_library.need(SECOND, &audio));
        loaded(&live_clip);
        assert!(live_clip.finish());
        assert!(
            uncached_library
                .finished(live_serial, live_track, Ok(()), &audio, &status)
                .is_none()
        );
        let (_, _, warm_clip, warm_cancel) = start_load(uncached_library.warm(FIRST));
        assert_eq!(uncached_library.ready.len(), READY_CLIPS);
        let (_, track, _, _) = start_load(uncached_library.need(OTHER, &audio));
        assert_eq!(track, OTHER);
        assert!(warm_cancel.is_cancelled());
        assert_eq!(Arc::strong_count(&warm_clip), 1);
        assert!(
            !uncached_library
                .ready
                .iter()
                .any(|(have, _)| *have == FIRST)
        );
        assert!(
            uncached_library
                .ready
                .iter()
                .any(|(have, _)| *have == SECOND)
        );
        assert!(!live_cancel.is_cancelled());
        assert_eq!(uncached_library.ready.len(), READY_CLIPS);

        let cached_directory = TestDirectory::new("keep_cached_warm");
        cached_directory.cache(FIRST.id);
        let mut cached_library = library(&cached_directory);
        let (_, _, _, cached_warm_cancel) = start_load(cached_library.warm(FIRST));
        start_load(cached_library.need(OTHER, &audio));
        assert!(!cached_warm_cancel.is_cancelled());
    }

    #[test]
    fn audio_is_handed_over_once_the_first_chunk_is_decoded() {
        let directory = TestDirectory::new("started");
        let mut library = library(&directory);
        let status = Status::default();
        let (audio, commands) = channel();
        let (_, _, clip, _) = start_load(library.need(FIRST, &audio));
        assert!(library.need(FIRST, &audio).is_none());
        assert!(matches!(commands.try_recv(), Err(TryRecvError::Empty)));
        loaded(&clip);
        library.started(FIRST, &audio, &status);
        assert!(matches!(commands.try_recv(), Ok(Command::Loaded(FIRST, _))));
        assert!(library.need(FIRST, &audio).is_none());
        assert!(matches!(commands.try_recv(), Ok(Command::Loaded(FIRST, _))));
    }

    #[test]
    fn a_finished_load_warms_the_next_phase_even_when_sharing_an_id() {
        let directory = TestDirectory::new("warm");
        let mut library = library(&directory);
        let status = Status::default();
        let (audio, _commands) = channel();
        let (serial, track, clip, _) = start_load(library.need(FIRST, &audio));
        loaded(&clip);
        assert!(clip.finish());
        let (_, next, _, _) = start_load(library.finished(serial, track, Ok(()), &audio, &status));
        assert_eq!(next, SECOND);
        assert_eq!(library.ready.len(), 2);
    }

    #[test]
    fn a_warm_load_does_not_recursively_warm_the_next_phase() {
        let directory = TestDirectory::new("no_recursive_warm");
        let mut warm_library = library(&directory);
        let status = Status::default();
        let (audio, commands) = channel();
        let jim_phase_one = tracks::track_for("JimBringer", 1).expect("Jim P1");
        let jim_phase_two = tracks::track_for("JimBringer", 2).expect("Jim P2");
        let jim_phase_three = tracks::track_for("JimBringer", 3).expect("Jim P3");

        let (warm_serial, warm_track, warm_clip, _) =
            start_load(warm_library.handle(Job::Warm(jim_phase_one), &audio, &status));
        assert_eq!(warm_track, jim_phase_one);
        loaded(&warm_clip);
        assert!(warm_clip.finish());
        assert!(
            warm_library
                .handle(
                    Job::Finished(warm_serial, warm_track, Ok(())),
                    &audio,
                    &status
                )
                .is_none()
        );
        assert_eq!(warm_library.ready.len(), 1);

        let chain_directory = TestDirectory::new("jim_chain");
        let mut chain_library = library(&chain_directory);
        let (phase_one_serial, phase_one_track, phase_one_clip, _) =
            start_load(chain_library.handle(Job::Need(jim_phase_one), &audio, &status));
        loaded(&phase_one_clip);
        assert!(phase_one_clip.finish());
        let (phase_two_serial, phase_two_track, phase_two_clip, _) =
            start_load(chain_library.handle(
                Job::Finished(phase_one_serial, phase_one_track, Ok(())),
                &audio,
                &status,
            ));
        assert_eq!(phase_two_track, jim_phase_two);
        loaded(&phase_two_clip);
        assert!(phase_two_clip.finish());
        assert!(
            chain_library
                .handle(
                    Job::Finished(phase_two_serial, phase_two_track, Ok(())),
                    &audio,
                    &status,
                )
                .is_none()
        );
        assert_eq!(chain_library.ready.len(), 2);
        assert_eq!(chain_library.ready[0].0, jim_phase_one);
        assert_eq!(chain_library.ready[1].0, jim_phase_two);

        let (_, phase_three_track, _, _) =
            start_load(chain_library.handle(Job::Need(jim_phase_two), &audio, &status));
        assert_eq!(phase_three_track, jim_phase_three);
        assert!(matches!(
            commands.try_recv(),
            Ok(Command::Loaded(track, _)) if track == jim_phase_two
        ));
    }

    #[test]
    fn a_failed_load_is_reported_and_not_retried_at_once() {
        let directory = TestDirectory::new("failed");
        let mut library = library(&directory);
        let status = Status::default();
        let (audio, commands) = channel();
        let (serial, track, clip, _) = start_load(library.need(OTHER, &audio));
        clip.fail();
        assert!(
            library
                .finished(serial, track, Err(LoadError::Silent), &audio, &status)
                .is_none()
        );
        assert!(matches!(commands.try_recv(), Ok(Command::Failed(OTHER))));
        assert!(library.ready.is_empty());
        assert!(library.need(OTHER, &audio).is_none());
        assert!(matches!(commands.try_recv(), Ok(Command::Failed(OTHER))));
    }

    #[test]
    fn pausing_cancels_downloads_and_resuming_queues_them_again() {
        let directory = TestDirectory::new("pause");
        let mut library = library(&directory);
        let status = Status::default();
        let (audio, commands) = channel();
        let queued = library.queue.len();
        let (busy, prefetch) = start_prefetch(&mut library, &status);
        let (serial, track, clip, load) = start_load(library.need(OTHER, &audio));
        library.pause();
        assert!(prefetch.is_cancelled());
        assert!(load.is_cancelled());
        assert!(library.queue.is_empty());
        library.fetched(busy, Err(FetchError::Cancelled), &status);
        clip.fail();
        library.finished(
            serial,
            track,
            Err(LoadError::Fetch(FetchError::Cancelled)),
            &audio,
            &status,
        );
        assert!(matches!(commands.try_recv(), Err(TryRecvError::Empty)));
        assert!(library.failed_at.is_empty());
        assert_eq!(library.wait(), None);
        library.resume();
        assert_eq!(library.queue.len(), queued);
        assert!(library.wait().is_some());
    }

    #[test]
    fn the_oldest_ready_clip_is_dropped_and_its_download_cancelled() {
        let directory = TestDirectory::new("evict");
        let mut library = library(&directory);
        let (audio, _commands) = channel();
        let (_, _, first, cancel) = start_load(library.need(FIRST, &audio));
        start_load(library.need(SECOND, &audio));
        start_load(library.need(OTHER, &audio));
        assert_eq!(library.ready.len(), READY_CLIPS);
        assert!(cancel.is_cancelled());
        assert_eq!(Arc::strong_count(&first), 1);
    }

    #[test]
    fn a_need_after_a_quick_toggle_replaces_the_cancelled_load() {
        let directory = TestDirectory::new("reneed");
        let mut library = library(&directory);
        let (audio, _commands) = channel();
        let (old, _, _, cancel) = start_load(library.need(OTHER, &audio));
        library.pause();
        library.resume();
        assert!(cancel.is_cancelled());
        let (fresh, track, fresh_clip, _) = start_load(library.need(OTHER, &audio));
        assert_eq!(track, OTHER);
        assert_ne!(fresh, old);
        assert_eq!(library.ready.len(), 1);
        assert!(!library.is_load_cancelled(OTHER));
        assert!(library.need(OTHER, &audio).is_none());
        assert_eq!(library.ready.len(), 1);
        assert_eq!(Arc::strong_count(&fresh_clip), 2);
    }

    #[test]
    fn a_prefetch_cancelled_by_a_quick_toggle_is_queued_again() {
        let directory = TestDirectory::new("toggle");
        let mut library = library(&directory);
        let status = Status::default();
        let (busy, prefetch) = start_prefetch(&mut library, &status);
        library.pause();
        library.resume();
        assert!(prefetch.is_cancelled());
        assert!(!library.queue.contains(&busy));
        library.fetched(busy, Err(FetchError::Cancelled), &status);
        assert_eq!(library.queue.front(), Some(&busy));
    }

    #[test]
    fn should_delete_cache_keeps_file_on_startup_and_unsupported_errors() {
        use super::super::com::Hresult;
        assert!(!LoadError::Decode(DecodeError::Startup(Hresult(1))).should_delete_cache());
        assert!(
            !LoadError::Decode(DecodeError::Unsupported {
                rate_hz: 44_100,
                channels: 2,
            })
            .should_delete_cache()
        );
        assert!(!LoadError::Dropped.should_delete_cache());
        assert!(LoadError::Silent.should_delete_cache());
        assert!(LoadError::Decode(DecodeError::Open(Hresult(1))).should_delete_cache());
        assert!(LoadError::Decode(DecodeError::Read(Hresult(1))).should_delete_cache());
        assert!(LoadError::Decode(DecodeError::StreamError).should_delete_cache());
    }

    #[test]
    fn is_clip_wanted_stops_when_cancelled_and_partial_cancelled_clip_is_not_reused() {
        let cancel = Cancel::default();
        let clip = Arc::new(Clip::default());
        let _holder = Arc::clone(&clip);
        assert!(is_clip_wanted(&cancel, &clip));
        cancel.cancel();
        assert!(!is_clip_wanted(&cancel, &clip));

        let directory = TestDirectory::new("partial-cancel");
        let mut library = library(&directory);
        let (audio, _commands) = channel();
        let (old, _, old_clip, old_cancel) = start_load(library.need(OTHER, &audio));
        loaded(&old_clip);
        library.pause();
        library.resume();
        assert!(old_cancel.is_cancelled());
        let (fresh, track, _, _) = start_load(library.need(OTHER, &audio));
        assert_eq!(track, OTHER);
        assert_ne!(fresh, old);
    }

    #[test]
    fn prune_unused_is_deferred_until_first_track_starts_or_worker_is_idle() {
        let directory = TestDirectory::new("defer-prune-started");
        let obsolete = directory.0.join("lhuJa0xypYc.m4a");
        std::fs::write(&obsolete, b"old-data").expect("temp file is writable");
        let mut lib = library(&directory);
        let status = Status::default();
        assert!(obsolete.exists(), "resume must not prune eagerly");
        let (audio, _commands) = channel();
        let (_, _, clip, _) = start_load(lib.need(OTHER, &audio));
        loaded(&clip);
        lib.started(OTHER, &audio, &status);
        assert!(!obsolete.exists(), "started triggers deferred prune");

        let idle_dir = TestDirectory::new("defer-prune-idle");
        let idle_obsolete = idle_dir.0.join("lhuJa0xypYc.m4a");
        std::fs::write(&idle_obsolete, b"old-data").expect("temp file is writable");
        let mut idle_lib = library(&idle_dir);
        assert!(idle_obsolete.exists());
        let _ = start_prefetch(&mut idle_lib, &status);
        assert!(
            !idle_obsolete.exists(),
            "idle prefetch triggers deferred prune"
        );
    }

    #[test]
    fn clear_cache_cancels_inflight_resets_state_and_zeroes_cache_bytes() {
        let directory = TestDirectory::new("clear-cache");
        directory.cache_opus(OTHER.id);
        let mut lib = library(&directory);
        let status = Status::default();
        lib.refresh_cache_bytes(&status);
        assert!(status.cache_bytes() > 0);
        let (audio, _commands) = channel();
        let (_, prefetch) = start_prefetch(&mut lib, &status);
        let (_, _, _, load) = start_load(lib.need(FIRST, &audio));
        lib.handle(Job::ClearCache, &audio, &status);
        assert!(prefetch.is_cancelled());
        assert!(load.is_cancelled());
        assert!(lib.queue.is_empty());
        assert!(lib.compress_queue.is_empty());
        assert!(lib.ready.is_empty());
        assert!(lib.failed_at.is_empty());
        assert!(lib.compress_failed_at.is_empty());
        assert!(lib.warned.is_empty());
        assert_eq!(status.cache_bytes(), 0);
        assert!(!super::super::fetch::cached_opus(&directory.0, OTHER.id.as_str()).exists());

        let zip_dir = TestDirectory::new("clear-cache-compress");
        zip_dir.cache(OTHER.id);
        let mut zip_lib = library(&zip_dir);
        zip_lib.next_at = Instant::now()
            .checked_sub(Duration::from_secs(1))
            .expect("test instant");
        let Some(Start::Compress(zip_id, zip_cancel)) = zip_lib.next_prefetch(&status) else {
            panic!("compression should start for cached m4a");
        };
        assert_eq!(zip_id, OTHER.id);
        zip_lib.compress_failed_at.insert(FIRST.id, Instant::now());
        zip_lib.handle(Job::ClearCache, &audio, &status);
        assert!(zip_cancel.is_cancelled());
        assert!(zip_lib.compress_queue.is_empty());
        assert!(zip_lib.compress_failed_at.is_empty());
        assert!(!cached(&zip_dir.0, OTHER.id).exists());
    }

    #[test]
    fn maybe_prune_requeues_pruned_stale_opus_and_fetched_enqueues_uncompressed_m4a() {
        let directory = TestDirectory::new("prune-requeue");
        let stale_opus = super::super::fetch::cached_opus(&directory.0, OTHER.id.as_str());
        let pcm = vec![1_000i16; super::super::pcm::MIN_FRAMES * super::super::pcm::CHANNELS];
        super::super::compress::encode_pcm_to_opus(
            &pcm,
            tracks::CacheWindow {
                start_ms: 50_000,
                end_ms: 60_000,
            },
            &stale_opus,
        )
        .expect("stale opus writes");
        let mut lib = library(&directory);
        let status = Status::default();
        lib.queue.retain(|id| *id != OTHER.id);
        lib.maybe_prune(&status);
        assert!(!stale_opus.exists());
        assert!(lib.queue.contains(&OTHER.id));

        directory.cache(FIRST.id);
        lib.fetched(FIRST.id, Ok(()), &status);
        assert!(lib.compress_queue.contains(&FIRST.id));
    }
}
