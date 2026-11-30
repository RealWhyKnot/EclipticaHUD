use super::com::Apartment;
use super::decode::{DecodeError, MediaFoundation, decode};
use super::fetch::{Cancel, FetchError, cache_dir, cached, fetch, is_media, sweep_parts};
use super::output::Cmd;
use super::pcm::{Clip, Fill};
use super::resolve::ResolveError;
use super::tracks::{self, VideoId};
use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};

const PREFETCH_GAP: Duration = Duration::from_secs(3);
const RATE_LIMIT_PAUSE: Duration = Duration::from_secs(60);
const PREFETCH_RETRY: Duration = Duration::from_mins(10);
const NEED_RETRY: Duration = Duration::from_secs(30);
const READY_CLIPS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LoadId(u64);

pub(crate) enum Job {
    Need(VideoId),
    Resume,
    Pause,
    Quit,
    Started(VideoId),
    Finished(LoadId, VideoId, Result<(), LoadError>),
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
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Fetch(e) => write!(f, "{e}"),
            LoadError::Decode(e) => write!(f, "decoding failed: {e}"),
            LoadError::Silent => write!(f, "track is silent or too short"),
            LoadError::Dropped => write!(f, "nothing wanted the track anymore"),
            LoadError::NoThread(e) => write!(f, "couldn't start a loader thread ({e})"),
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
    Load(LoadId, VideoId, Arc<Clip>, Cancel),
    Prefetch(VideoId, Cancel),
}

pub(crate) fn fill(
    path: &Path,
    clip: &Clip,
    mut is_wanted: impl FnMut() -> bool,
    mut on_audio: impl FnMut(),
) -> Result<(), LoadError> {
    let (mut has_audio, mut is_dropped) = (false, false);
    let decoded = decode(path, |samples| {
        if !is_wanted() {
            is_dropped = true;
            return ControlFlow::Break(());
        }
        clip.append(samples);
        if !has_audio && clip.read().has_audio() {
            has_audio = true;
            on_audio();
        }
        ControlFlow::Continue(())
    });
    let result = match decoded {
        Err(e) => Err(LoadError::Decode(e)),
        Ok(()) if is_dropped => {
            clip.fail();
            return Err(LoadError::Dropped);
        }
        Ok(()) if clip.finish() => Ok(()),
        Ok(()) => Err(LoadError::Silent),
    };
    if result.is_err() {
        clip.fail();
        let _ = std::fs::remove_file(path);
    }
    result
}

fn load(
    dir: Option<&Path>,
    id: VideoId,
    clip: &Arc<Clip>,
    cancel: &Cancel,
    jobs: &Sender<Job>,
) -> Result<(), LoadError> {
    let dir = dir.ok_or(LoadError::Fetch(FetchError::NoFolder))?;
    let path = fetch(dir, id, cancel).map_err(LoadError::Fetch)?;
    let _apartment = Apartment::enter();
    let _media = MediaFoundation::start().map_err(LoadError::Decode)?;
    fill(
        &path,
        clip,
        || Arc::strong_count(clip) > 1,
        || {
            let _ = jobs.send(Job::Started(id));
        },
    )
}

fn spawn(start: Start, dir: Option<PathBuf>, jobs: &Sender<Job>) {
    let sender = jobs.clone();
    let failed = match start {
        Start::Load(serial, id, clip, cancel) => {
            let held = Arc::clone(&clip);
            std::thread::Builder::new()
                .name("ehud-music-load".into())
                .spawn(move || {
                    let result = load(dir.as_deref(), id, &clip, &cancel, &sender);
                    if result.is_err() {
                        clip.fail();
                    }
                    drop(clip);
                    let _ = sender.send(Job::Finished(serial, id, result));
                })
                .err()
                .map(|e| {
                    held.fail();
                    Job::Finished(serial, id, Err(LoadError::NoThread(e)))
                })
        }
        Start::Prefetch(id, cancel) => std::thread::Builder::new()
            .name("ehud-music-fetch".into())
            .spawn(move || {
                let result = dir
                    .as_deref()
                    .ok_or(FetchError::NoFolder)
                    .and_then(|d| fetch(d, id, &cancel))
                    .map(drop);
                let _ = sender.send(Job::Fetched(id, result));
            })
            .err()
            .map(|e| Job::Fetched(id, Err(FetchError::Disk(e)))),
    };
    if let Some(job) = failed {
        let _ = jobs.send(job);
    }
}

struct Library {
    dir: Option<PathBuf>,
    queue: VecDeque<VideoId>,
    is_paused: bool,
    next_at: Instant,
    failed_at: HashMap<VideoId, Instant>,
    warned: HashSet<VideoId>,
    ready: VecDeque<(VideoId, Arc<Clip>)>,
    loads: Vec<(LoadId, VideoId, Cancel)>,
    next_load: u64,
    prefetching: Option<(VideoId, Cancel)>,
}

impl Library {
    fn new(dir: Option<PathBuf>) -> Library {
        Library {
            dir,
            queue: VecDeque::new(),
            is_paused: true,
            next_at: Instant::now(),
            failed_at: HashMap::new(),
            warned: HashSet::new(),
            ready: VecDeque::new(),
            loads: Vec::new(),
            next_load: 0,
            prefetching: None,
        }
    }

    fn handle(&mut self, job: Job, audio: &Sender<Cmd>) -> Option<Start> {
        match job {
            Job::Need(id) => return self.need(id, audio),
            Job::Resume => self.resume(),
            Job::Pause => self.pause(),
            Job::Quit => self.stop(),
            Job::Started(id) => self.started(id, audio),
            Job::Finished(serial, id, result) => return self.finished(serial, id, result, audio),
            Job::Fetched(id, result) => self.fetched(id, result),
        }
        None
    }

    fn is_cached(&self, id: VideoId) -> bool {
        self.dir
            .as_deref()
            .is_some_and(|d| is_media(&cached(d, id)))
    }

    fn has_failed_within(&self, id: VideoId, window: Duration) -> bool {
        self.failed_at.get(id).is_some_and(|t| t.elapsed() < window)
    }

    fn ready_clip(&mut self, id: VideoId) -> Option<Arc<Clip>> {
        let at = self.ready.iter().position(|(have, _)| *have == id)?;
        let entry = self.ready.remove(at)?;
        let clip = Arc::clone(&entry.1);
        self.ready.push_back(entry);
        Some(clip)
    }

    fn is_load_cancelled(&self, id: VideoId) -> bool {
        self.loads
            .iter()
            .any(|(_, have, cancel)| *have == id && cancel.is_cancelled())
    }

    fn need(&mut self, id: VideoId, audio: &Sender<Cmd>) -> Option<Start> {
        if self.is_load_cancelled(id) {
            self.ready
                .retain(|(have, clip)| *have != id || clip.read().has_audio());
        }
        if let Some(clip) = self.ready_clip(id) {
            if clip.read().has_audio() {
                let _ = audio.send(Cmd::Loaded(id, clip));
            }
            return None;
        }
        if self.has_failed_within(id, NEED_RETRY) {
            let _ = audio.send(Cmd::Failed(id));
            return None;
        }
        Some(self.load(id))
    }

    fn load(&mut self, id: VideoId) -> Start {
        if !self.is_cached(id)
            && let Some((busy, cancel)) = &self.prefetching
        {
            cancel.cancel();
            if *busy != id && !self.queue.contains(busy) {
                self.queue.push_front(*busy);
            }
        }
        let (clip, cancel) = (Arc::new(Clip::default()), Cancel::default());
        self.ready.push_back((id, Arc::clone(&clip)));
        if self.ready.len() > READY_CLIPS
            && let Some((old, _)) = self.ready.pop_front()
        {
            for (_, _, cancel) in self.loads.iter().filter(|load| load.1 == old) {
                cancel.cancel();
            }
        }
        let serial = LoadId(self.next_load);
        self.next_load += 1;
        self.loads.push((serial, id, cancel.clone()));
        Start::Load(serial, id, clip, cancel)
    }

    fn started(&self, id: VideoId, audio: &Sender<Cmd>) {
        if let Some((_, clip)) = self.ready.iter().find(|(have, _)| *have == id) {
            let _ = audio.send(Cmd::Loaded(id, Arc::clone(clip)));
        }
    }

    fn finished(
        &mut self,
        serial: LoadId,
        id: VideoId,
        result: Result<(), LoadError>,
        audio: &Sender<Cmd>,
    ) -> Option<Start> {
        self.loads.retain(|load| load.0 != serial);
        self.ready
            .retain(|(_, clip)| clip.read().fill() != Fill::Failed);
        match result {
            Ok(()) => {
                self.failed_at.remove(id);
                let next = tracks::next_phase(id).filter(|next| {
                    !self.is_paused
                        && !self.ready.iter().any(|(have, _)| have == next)
                        && !self.has_failed_within(next, NEED_RETRY)
                });
                return next.map(|next| self.load(next));
            }
            Err(e) if e.is_cancel() => {}
            Err(e) => {
                self.report(id, &e);
                let _ = audio.send(Cmd::Failed(id));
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
            Err(e) => self.report(id, &LoadError::Fetch(e)),
        }
        if self.queue.is_empty() && !self.is_paused {
            info!("boss track cache pass finished");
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
            warn!("boss track {id} unavailable: {error}");
        }
    }

    fn resume(&mut self) {
        self.is_paused = false;
        let Some(dir) = self.dir.as_deref() else {
            return;
        };
        sweep_parts(dir);
        let busy = self.prefetching.as_ref().map(|p| p.0);
        self.queue = tracks::all()
            .into_iter()
            .filter(|id| Some(*id) != busy && !is_media(&cached(dir, id)))
            .collect();
        if !self.queue.is_empty() {
            info!("caching {} boss tracks in the background", self.queue.len());
        }
    }

    fn pause(&mut self) {
        self.is_paused = true;
        self.queue.clear();
        if let Some((_, cancel)) = &self.prefetching {
            cancel.cancel();
        }
        for (_, _, cancel) in &self.loads {
            cancel.cancel();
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

pub(super) fn run(rx: &Receiver<Job>, jobs: &Sender<Job>, audio: &Sender<Cmd>) {
    let _apartment = Apartment::enter();
    let media = MediaFoundation::start();
    if let Err(e) = &media {
        warn!("boss music can't decode audio: {e}");
    }
    let mut library = Library::new(cache_dir());
    loop {
        let job = match library.wait() {
            Some(limit) => match rx.recv_timeout(limit) {
                Ok(job) => Some(job),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => Some(Job::Quit),
            },
            None => Some(rx.recv().unwrap_or(Job::Quit)),
        };
        if matches!(job, Some(Job::Quit)) {
            library.stop();
            return;
        }
        let started = job.and_then(|job| library.handle(job, audio));
        for start in started.into_iter().chain(library.next_prefetch()) {
            spawn(start, library.dir.clone(), jobs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{TryRecvError, channel};

    const FIRST: VideoId = "lhuJa0xypYc";
    const SECOND: VideoId = "y-aXXWtoQYc";
    const OTHER: VideoId = "-3rqQ2FshHE";

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Dir {
            let path =
                std::env::temp_dir().join(format!("ehud-library-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&path).expect("temp dir is writable");
            Dir(path)
        }

        fn cache(&self, id: VideoId) {
            std::fs::write(cached(&self.0, id), b"\0\0\0\x18ftypdash")
                .expect("temp file is writable");
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn library(dir: &Dir) -> Library {
        let mut library = Library::new(Some(dir.0.clone()));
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

    fn start_load(start: Option<Start>) -> (LoadId, VideoId, Arc<Clip>, Cancel) {
        match start {
            Some(Start::Load(serial, id, clip, cancel)) => (serial, id, clip, cancel),
            _ => panic!("a load should start"),
        }
    }

    #[test]
    fn a_need_starts_loading_at_once_while_a_prefetch_downloads() {
        let dir = Dir::new("need");
        let mut library = library(&dir);
        let (audio, _commands) = channel();
        let (busy, prefetch) = start_prefetch(&mut library);
        assert_ne!(busy, OTHER);
        let (_, id, _, _) = start_load(library.need(OTHER, &audio));
        assert_eq!(id, OTHER);
        assert!(prefetch.is_cancelled());
        assert_eq!(library.queue.front(), Some(&busy));
        assert!(library.next_prefetch().is_none());
    }

    #[test]
    fn a_cached_need_leaves_the_prefetch_running() {
        let dir = Dir::new("cached");
        dir.cache(OTHER);
        let mut library = library(&dir);
        let (audio, _commands) = channel();
        let (_, prefetch) = start_prefetch(&mut library);
        start_load(library.need(OTHER, &audio));
        assert!(!prefetch.is_cancelled());
    }

    #[test]
    fn prefetching_waits_for_running_loads_and_the_gap() {
        let dir = Dir::new("wait");
        let mut library = library(&dir);
        let (audio, _commands) = channel();
        let (serial, id, clip, _) = start_load(library.need(OTHER, &audio));
        assert_eq!(library.wait(), None);
        assert!(library.next_prefetch().is_none());
        loaded(&clip);
        assert!(clip.finish());
        library.finished(serial, id, Ok(()), &audio);
        assert!(library.wait().is_some());
        start_prefetch(&mut library);
        assert_eq!(library.wait(), None);
        let (busy, _) = library.prefetching.clone().expect("a prefetch is running");
        library.fetched(busy, Err(FetchError::Download(Some(22))));
        assert!(library.wait().expect("more tracks are queued") > Duration::from_secs(1));
        assert!(library.next_prefetch().is_none());
    }

    #[test]
    fn audio_is_handed_over_once_the_first_chunk_is_decoded() {
        let dir = Dir::new("started");
        let mut library = library(&dir);
        let (audio, commands) = channel();
        let (_, _, clip, _) = start_load(library.need(FIRST, &audio));
        assert!(library.need(FIRST, &audio).is_none());
        assert!(matches!(commands.try_recv(), Err(TryRecvError::Empty)));
        loaded(&clip);
        library.started(FIRST, &audio);
        assert!(matches!(commands.try_recv(), Ok(Cmd::Loaded(FIRST, _))));
        assert!(library.need(FIRST, &audio).is_none());
        assert!(matches!(commands.try_recv(), Ok(Cmd::Loaded(FIRST, _))));
    }

    #[test]
    fn a_finished_load_warms_the_next_phase() {
        let dir = Dir::new("warm");
        let mut library = library(&dir);
        let (audio, _commands) = channel();
        let (serial, id, clip, _) = start_load(library.need(FIRST, &audio));
        loaded(&clip);
        assert!(clip.finish());
        let (_, next, _, _) = start_load(library.finished(serial, id, Ok(()), &audio));
        assert_eq!(next, SECOND);
    }

    #[test]
    fn a_failed_load_is_reported_and_not_retried_at_once() {
        let dir = Dir::new("failed");
        let mut library = library(&dir);
        let (audio, commands) = channel();
        let (serial, id, clip, _) = start_load(library.need(OTHER, &audio));
        clip.fail();
        assert!(
            library
                .finished(serial, id, Err(LoadError::Silent), &audio)
                .is_none()
        );
        assert!(matches!(commands.try_recv(), Ok(Cmd::Failed(OTHER))));
        assert!(library.ready.is_empty());
        assert!(library.need(OTHER, &audio).is_none());
        assert!(matches!(commands.try_recv(), Ok(Cmd::Failed(OTHER))));
    }

    #[test]
    fn pausing_cancels_downloads_and_resuming_queues_them_again() {
        let dir = Dir::new("pause");
        let mut library = library(&dir);
        let (audio, commands) = channel();
        let queued = library.queue.len();
        let (busy, prefetch) = start_prefetch(&mut library);
        let (serial, id, clip, load) = start_load(library.need(OTHER, &audio));
        library.pause();
        assert!(prefetch.is_cancelled());
        assert!(load.is_cancelled());
        assert!(library.queue.is_empty());
        library.fetched(busy, Err(FetchError::Cancelled));
        clip.fail();
        library.finished(
            serial,
            id,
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
        let dir = Dir::new("evict");
        let mut library = library(&dir);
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
        let dir = Dir::new("reneed");
        let mut library = library(&dir);
        let (audio, _commands) = channel();
        let (old, _, _, cancel) = start_load(library.need(OTHER, &audio));
        library.pause();
        library.resume();
        assert!(cancel.is_cancelled());
        let (fresh, id, _, _) = start_load(library.need(OTHER, &audio));
        assert_eq!(id, OTHER);
        assert_ne!(fresh, old);
        assert_eq!(library.ready.len(), 1);
    }

    #[test]
    fn a_prefetch_cancelled_by_a_quick_toggle_is_queued_again() {
        let dir = Dir::new("toggle");
        let mut library = library(&dir);
        let (busy, prefetch) = start_prefetch(&mut library);
        library.pause();
        library.resume();
        assert!(prefetch.is_cancelled());
        assert!(!library.queue.contains(&busy));
        library.fetched(busy, Err(FetchError::Cancelled));
        assert_eq!(library.queue.front(), Some(&busy));
    }
}
