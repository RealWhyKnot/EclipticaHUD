use super::com::Apartment;
use super::decode::{DecodeError, DecodeOutcome, MediaFoundation, decode_track};
use super::fetch::{
    Cancel, FetchError, cache_directory, cached, fetch, is_media, prune_unused, sweep_parts,
};
use super::output::Command;
use super::pcm::{Clip, Fill};
use super::resolve::ResolveError;
use super::tracks::{self, Track, VideoId};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};

const PREFETCH_GAP: Duration = Duration::from_millis(200);
const RATE_LIMIT_PAUSE: Duration = Duration::from_secs(60);
const PREFETCH_RETRY: Duration = Duration::from_mins(10);
const NEED_RETRY: Duration = Duration::from_secs(30);
const READY_CLIPS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LoadId(u64);

pub(crate) enum Job {
    Need(Track),
    Warm(Track),
    Resume,
    Pause,
    Quit,
    Started(Track),
    Finished(LoadId, Track, Result<(), LoadError>),
    Fetched(VideoId, Result<(), FetchError>),
}

#[derive(Debug)]
pub(crate) enum LoadError {
    Fetch(FetchError),
    Decode(DecodeError),
    Silent,
    Dropped,
    NoThread(std::io::Error),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Fetch(error) => write!(formatter, "{error}"),
            LoadError::Decode(error) => write!(formatter, "decoding failed: {error}"),
            LoadError::Silent => write!(formatter, "track is silent or too short"),
            LoadError::Dropped => write!(formatter, "nothing wanted the track anymore"),
            LoadError::NoThread(error) => {
                write!(formatter, "couldn't start a loader thread ({error})")
            }
        }
    }
}

impl LoadError {
    fn is_cancel(&self) -> bool {
        matches!(
            self,
            LoadError::Fetch(FetchError::Cancelled) | LoadError::Dropped
        )
    }
}

enum Start {
    Load(LoadId, Track, Arc<Clip>, Cancel),
    Prefetch(VideoId, Cancel),
}

pub(crate) fn fill(
    path: &Path,
    track: Track,
    clip: &Clip,
    is_wanted: impl FnMut() -> bool,
    on_audio: impl FnMut(),
) -> Result<(), LoadError> {
    let result = match decode_track(path, track, clip, is_wanted, on_audio) {
        Err(error) => Err(LoadError::Decode(error)),
        Ok(DecodeOutcome::Cancelled) => {
            clip.fail();
            return Err(LoadError::Dropped);
        }
        Ok(DecodeOutcome::Done) => Ok(()),
        Ok(DecodeOutcome::Silent) => Err(LoadError::Silent),
    };
    if result.is_err() {
        clip.fail();
        let _ = std::fs::remove_file(path);
    }
    result
}

fn load(
    directory: Option<&Path>,
    track: Track,
    clip: &Arc<Clip>,
    cancel: &Cancel,
    jobs: &Sender<Job>,
) -> Result<(), LoadError> {
    let directory = directory.ok_or(LoadError::Fetch(FetchError::NoFolder))?;
    let path = fetch(directory, track.id, cancel).map_err(LoadError::Fetch)?;
    let _apartment = Apartment::enter();
    let _media = MediaFoundation::start().map_err(LoadError::Decode)?;
    fill(
        &path,
        track,
        clip,
        || Arc::strong_count(clip) > 1,
        || {
            let _ = jobs.send(Job::Started(track));
        },
    )
}

fn spawn(start: Start, directory: Option<PathBuf>, jobs: &Sender<Job>) {
    let sender = jobs.clone();
    let failed = match start {
        Start::Load(serial, track, clip, cancel) => {
            let held = Arc::clone(&clip);
            std::thread::Builder::new()
                .name("ehud-music-load".into())
                .spawn(move || {
                    let result = load(directory.as_deref(), track, &clip, &cancel, &sender);
                    if result.is_err() {
                        clip.fail();
                    }
                    drop(clip);
                    let _ = sender.send(Job::Finished(serial, track, result));
                })
                .err()
                .map(|error| {
                    held.fail();
                    Job::Finished(serial, track, Err(LoadError::NoThread(error)))
                })
        }
        Start::Prefetch(id, cancel) => std::thread::Builder::new()
            .name("ehud-music-fetch".into())
            .spawn(move || {
                let result = directory
                    .as_deref()
                    .ok_or(FetchError::NoFolder)
                    .and_then(|folder| fetch(folder, id, &cancel))
                    .map(drop);
                let _ = sender.send(Job::Fetched(id, result));
            })
            .err()
            .map(|error| Job::Fetched(id, Err(FetchError::Disk(error)))),
    };
    if let Some(job) = failed {
        let _ = jobs.send(job);
    }
}

struct ActiveLoad {
    id: LoadId,
    track: Track,
    cancel: Cancel,
    is_demanded: bool,
}

struct Library {
    directory: Option<PathBuf>,
    queue: VecDeque<VideoId>,
    is_paused: bool,
    has_pruned: bool,
    next_at: Instant,
    failed_at: HashMap<VideoId, Instant>,
    warned: HashSet<VideoId>,
    ready: VecDeque<(Track, Arc<Clip>)>,
    loads: Vec<ActiveLoad>,
    next_load: u64,
    prefetching: Option<(VideoId, Cancel)>,
}

impl Library {
    fn new(directory: Option<PathBuf>) -> Library {
        Library {
            directory,
            queue: VecDeque::new(),
            is_paused: true,
            has_pruned: false,
            next_at: Instant::now(),
            failed_at: HashMap::new(),
            warned: HashSet::new(),
            ready: VecDeque::new(),
            loads: Vec::new(),
            next_load: 0,
            prefetching: None,
        }
    }

    fn handle(&mut self, job: Job, audio: &Sender<Command>) -> Option<Start> {
        match job {
            Job::Need(track) => return self.need(track, audio),
            Job::Warm(track) => return self.warm(track),
            Job::Resume => self.resume(),
            Job::Pause => self.pause(),
            Job::Quit => self.stop(),
            Job::Started(track) => self.started(track, audio),
            Job::Finished(serial, track, result) => {
                return self.finished(serial, track, result, audio);
            }
            Job::Fetched(id, result) => self.fetched(id, result),
        }
        None
    }

    fn is_cached(&self, id: VideoId) -> bool {
        self.directory
            .as_deref()
            .is_some_and(|folder| is_media(&cached(folder, id)))
    }

    fn has_failed_within(&self, id: VideoId, window: Duration) -> bool {
        self.failed_at
            .get(id)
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
                .retain(|(have, clip)| *have != track || clip.read().has_audio());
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
                .retain(|(have, clip)| *have != track || clip.read().has_audio());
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

    fn started(&self, track: Track, audio: &Sender<Command>) {
        if let Some((_, clip)) = self.ready.iter().find(|(have, _)| *have == track) {
            let _ = audio.send(Command::Loaded(track, Arc::clone(clip)));
        }
    }

    fn finished(
        &mut self,
        serial: LoadId,
        track: Track,
        result: Result<(), LoadError>,
        audio: &Sender<Command>,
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
                self.failed_at.remove(track.id);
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

    fn fetched(&mut self, id: VideoId, result: Result<(), FetchError>) {
        self.prefetching = None;
        self.next_at = self.next_at.max(Instant::now() + PREFETCH_GAP);
        match result {
            Ok(()) => debug!("{id} cached"),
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
        let Some(directory) = self.directory.as_deref() else {
            return;
        };
        sweep_parts(directory);
        if !self.has_pruned {
            self.has_pruned = true;
            prune_unused(directory);
        }
        let busy = self.prefetching.as_ref().map(|prefetch| prefetch.0);
        self.queue = tracks::prefetch_order()
            .into_iter()
            .filter(|id| Some(*id) != busy && !is_media(&cached(directory, id)))
            .collect();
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
        if let Some((_, cancel)) = &self.prefetching {
            cancel.cancel();
        }
        for load in &self.loads {
            load.cancel.cancel();
        }
    }

    fn stop(&mut self) {
        self.pause();
        self.ready.clear();
    }

    fn can_prefetch(&self) -> bool {
        !self.is_paused
            && self.prefetching.is_none()
            && self.loads.is_empty()
            && !self.queue.is_empty()
    }

    fn wait(&self) -> Option<Duration> {
        self.can_prefetch()
            .then(|| self.next_at.saturating_duration_since(Instant::now()))
    }

    fn next_prefetch(&mut self) -> Option<Start> {
        if !self.can_prefetch() || Instant::now() < self.next_at {
            return None;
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

pub(super) fn run(receiver: &Receiver<Job>, jobs: &Sender<Job>, audio: &Sender<Command>) {
    let _apartment = Apartment::enter();
    let media = MediaFoundation::start();
    if let Err(error) = &media {
        warn!("old music can't decode audio: {error}");
    }
    let mut library = Library::new(cache_directory());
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
        let started = job.and_then(|job| library.handle(job, audio));
        for start in started.into_iter().chain(library.next_prefetch()) {
            spawn(start, library.directory.clone(), jobs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{TryRecvError, channel};

    const FIRST: Track = Track::looped("_ysPpT7-f4o", 6_920, 6_920, 234_590);
    const SECOND: Track = Track::looped("_ysPpT7-f4o", 254_500, 234_590, 411_530);
    const OTHER: Track = Track::looped("-3rqQ2FshHE", 4_390, 60, 189_870);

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

    fn start_prefetch(library: &mut Library) -> (VideoId, Cancel) {
        match library.next_prefetch() {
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
        let (audio, _commands) = channel();
        let (busy, prefetch) = start_prefetch(&mut library);
        assert_ne!(busy, OTHER.id);
        let (_, track, _, _) = start_load(library.need(OTHER, &audio));
        assert_eq!(track, OTHER);
        assert!(prefetch.is_cancelled());
        assert_eq!(library.queue.front(), Some(&busy));
        assert!(library.next_prefetch().is_none());
    }

    #[test]
    fn a_cached_need_leaves_the_prefetch_running() {
        let directory = TestDirectory::new("cached");
        directory.cache(OTHER.id);
        let mut library = library(&directory);
        let (audio, _commands) = channel();
        let (_, prefetch) = start_prefetch(&mut library);
        start_load(library.need(OTHER, &audio));
        assert!(!prefetch.is_cancelled());
    }

    #[test]
    fn prefetching_waits_for_running_loads_and_the_gap() {
        let directory = TestDirectory::new("wait");
        let mut library = library(&directory);
        let (audio, _commands) = channel();
        let (serial, track, clip, _) = start_load(library.need(OTHER, &audio));
        assert_eq!(library.wait(), None);
        assert!(library.next_prefetch().is_none());
        loaded(&clip);
        assert!(clip.finish());
        library.finished(serial, track, Ok(()), &audio);
        assert!(library.wait().is_some());
        start_prefetch(&mut library);
        assert_eq!(library.wait(), None);
        let (busy, _) = library.prefetching.clone().expect("a prefetch is running");
        library.fetched(busy, Err(FetchError::Download(Some(22))));
        let wait = library.wait().expect("more tracks are queued");
        assert!(wait > Duration::ZERO && wait <= PREFETCH_GAP);
        assert!(library.next_prefetch().is_none());
    }

    #[test]
    fn resume_queues_tracks_in_encounter_priority_order() {
        let directory = TestDirectory::new("priority");
        let queued_library = library(&directory);
        let expected = tracks::prefetch_order();
        let actual: Vec<VideoId> = queued_library.queue.iter().copied().collect();
        assert_eq!(actual, expected);
        assert_eq!(actual.first().copied(), Some(tracks::LOBBY.id));
    }

    #[test]
    fn demanded_uncached_load_preempts_uncached_warm_load() {
        let directory = TestDirectory::new("preempt_warm");
        let mut uncached_library = library(&directory);
        let (audio, _commands) = channel();
        let (live_serial, live_track, live_clip, live_cancel) =
            start_load(uncached_library.need(SECOND, &audio));
        loaded(&live_clip);
        assert!(live_clip.finish());
        assert!(
            uncached_library
                .finished(live_serial, live_track, Ok(()), &audio)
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
        let (audio, commands) = channel();
        let (_, _, clip, _) = start_load(library.need(FIRST, &audio));
        assert!(library.need(FIRST, &audio).is_none());
        assert!(matches!(commands.try_recv(), Err(TryRecvError::Empty)));
        loaded(&clip);
        library.started(FIRST, &audio);
        assert!(matches!(commands.try_recv(), Ok(Command::Loaded(FIRST, _))));
        assert!(library.need(FIRST, &audio).is_none());
        assert!(matches!(commands.try_recv(), Ok(Command::Loaded(FIRST, _))));
    }

    #[test]
    fn a_finished_load_warms_the_next_phase_even_when_sharing_an_id() {
        let directory = TestDirectory::new("warm");
        let mut library = library(&directory);
        let (audio, _commands) = channel();
        let (serial, track, clip, _) = start_load(library.need(FIRST, &audio));
        loaded(&clip);
        assert!(clip.finish());
        let (_, next, _, _) = start_load(library.finished(serial, track, Ok(()), &audio));
        assert_eq!(next, SECOND);
        assert_eq!(library.ready.len(), 2);
    }

    #[test]
    fn a_warm_load_does_not_recursively_warm_the_next_phase() {
        let directory = TestDirectory::new("no_recursive_warm");
        let mut warm_library = library(&directory);
        let (audio, commands) = channel();
        let jim_phase_one = tracks::track_for("JimBringer", 1).expect("Jim P1");
        let jim_phase_two = tracks::track_for("JimBringer", 2).expect("Jim P2");
        let jim_phase_three = tracks::track_for("JimBringer", 3).expect("Jim P3");

        let (warm_serial, warm_track, warm_clip, _) =
            start_load(warm_library.handle(Job::Warm(jim_phase_one), &audio));
        assert_eq!(warm_track, jim_phase_one);
        loaded(&warm_clip);
        assert!(warm_clip.finish());
        assert!(
            warm_library
                .handle(Job::Finished(warm_serial, warm_track, Ok(())), &audio)
                .is_none()
        );
        assert_eq!(warm_library.ready.len(), 1);

        let chain_directory = TestDirectory::new("jim_chain");
        let mut chain_library = library(&chain_directory);
        let (phase_one_serial, phase_one_track, phase_one_clip, _) =
            start_load(chain_library.handle(Job::Need(jim_phase_one), &audio));
        loaded(&phase_one_clip);
        assert!(phase_one_clip.finish());
        let (phase_two_serial, phase_two_track, phase_two_clip, _) =
            start_load(chain_library.handle(
                Job::Finished(phase_one_serial, phase_one_track, Ok(())),
                &audio,
            ));
        assert_eq!(phase_two_track, jim_phase_two);
        loaded(&phase_two_clip);
        assert!(phase_two_clip.finish());
        assert!(
            chain_library
                .handle(
                    Job::Finished(phase_two_serial, phase_two_track, Ok(())),
                    &audio
                )
                .is_none()
        );
        assert_eq!(chain_library.ready.len(), 2);
        assert_eq!(chain_library.ready[0].0, jim_phase_one);
        assert_eq!(chain_library.ready[1].0, jim_phase_two);

        let (_, phase_three_track, _, _) =
            start_load(chain_library.handle(Job::Need(jim_phase_two), &audio));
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
        let (audio, commands) = channel();
        let (serial, track, clip, _) = start_load(library.need(OTHER, &audio));
        clip.fail();
        assert!(
            library
                .finished(serial, track, Err(LoadError::Silent), &audio)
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
        let (audio, commands) = channel();
        let queued = library.queue.len();
        let (busy, prefetch) = start_prefetch(&mut library);
        let (serial, track, clip, load) = start_load(library.need(OTHER, &audio));
        library.pause();
        assert!(prefetch.is_cancelled());
        assert!(load.is_cancelled());
        assert!(library.queue.is_empty());
        library.fetched(busy, Err(FetchError::Cancelled));
        clip.fail();
        library.finished(
            serial,
            track,
            Err(LoadError::Fetch(FetchError::Cancelled)),
            &audio,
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
        let (busy, prefetch) = start_prefetch(&mut library);
        library.pause();
        library.resume();
        assert!(prefetch.is_cancelled());
        assert!(!library.queue.contains(&busy));
        library.fetched(busy, Err(FetchError::Cancelled));
        assert_eq!(library.queue.front(), Some(&busy));
    }
}
