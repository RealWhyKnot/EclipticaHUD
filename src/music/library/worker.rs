use super::super::com::Apartment;
use super::super::compress::{CompressError, compress_m4a_to_opus_commit, lower_thread_priority};
use super::super::decode::{
    DecodeError, DecodeOutcome, MediaFoundation, decode_track, is_opus_file, opus_cache_window,
};
use super::super::fetch::{
    Cancel, FetchError, cached, cached_ready, fetch, is_media, with_cache_lock,
};
use super::super::pcm::Clip;
use super::super::tracks::{Track, VideoId};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Sender;
use tracing::debug;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LoadId(pub(super) u64);

pub(crate) enum Job {
    Need(Track, Option<u64>),
    Warm(Track),
    SetRedoneStageMusic(bool),
    ReloadCatalog,
    Resume,
    Pause,
    ClearCache,
    Quit,
    Started(LoadId, Track),
    Finished(LoadId, Track, Result<(), LoadError>),
    Fetched(VideoId, Result<(), FetchError>),
    Compressed(VideoId, Result<(), CompressError>),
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
    pub(super) fn is_cancel(&self) -> bool {
        matches!(
            self,
            LoadError::Fetch(FetchError::Cancelled) | LoadError::Dropped
        )
    }

    pub(super) fn should_delete_cache(&self) -> bool {
        match self {
            LoadError::Silent => true,
            LoadError::Decode(error) => !matches!(
                error,
                DecodeError::Startup(_) | DecodeError::Unsupported { .. }
            ),
            LoadError::Fetch(_) | LoadError::Dropped | LoadError::NoThread(_) => false,
        }
    }
}

pub(super) fn is_clip_wanted(cancel: &Cancel, clip: &Arc<Clip>) -> bool {
    !cancel.is_cancelled() && Arc::strong_count(clip) > 1
}

pub(super) enum Start {
    Load(LoadId, Track, Arc<Clip>, Cancel),
    Prefetch(VideoId, Cancel),
    Compress(VideoId, Cancel),
}

pub(crate) fn fill(
    directory: &Path,
    mut path: PathBuf,
    track: Track,
    clip: &Clip,
    mut is_wanted: impl FnMut() -> bool,
    mut on_audio: impl FnMut(),
) -> Result<(), LoadError> {
    let mut attempt = 0u8;
    loop {
        let _media = if is_opus_file(&path) {
            None
        } else {
            let apartment = Apartment::enter();
            let media = MediaFoundation::start().map_err(LoadError::Decode)?;
            Some((apartment, media))
        };
        let result = fill_once(&path, track, clip, &mut is_wanted, &mut on_audio);
        if attempt == 0
            && matches!(result, Err(LoadError::Decode(DecodeError::Open(_))))
            && !is_opus_file(&path)
            && is_wanted()
            && let Some(replacement) = with_cache_lock(|| cached_ready(directory, track.id))
            && replacement != path
        {
            path = replacement;
            attempt = 1;
            continue;
        }
        if result.is_err() {
            clip.fail();
        }
        return result;
    }
}

fn fill_once(
    path: &Path,
    track: Track,
    clip: &Clip,
    mut is_wanted: impl FnMut() -> bool,
    on_audio: impl FnMut(),
) -> Result<(), LoadError> {
    if !is_wanted() {
        return Err(LoadError::Dropped);
    }
    let result = match decode_track(path, track, clip, &mut is_wanted, on_audio) {
        Err(error) => Err(LoadError::Decode(error)),
        Ok(DecodeOutcome::Cancelled) => return Err(LoadError::Dropped),
        Ok(DecodeOutcome::Done) => Ok(()),
        Ok(DecodeOutcome::Silent) => Err(LoadError::Silent),
    };
    if let Err(error) = &result
        && error.should_delete_cache()
    {
        with_cache_lock(|| {
            if is_wanted() {
                let _ = std::fs::remove_file(path);
            }
        });
    }
    result
}

fn load(
    serial: LoadId,
    directory: Option<&Path>,
    track: Track,
    clip: &Arc<Clip>,
    cancel: &Cancel,
    jobs: &Sender<Job>,
) -> Result<(), LoadError> {
    let directory = directory.ok_or(LoadError::Fetch(FetchError::NoFolder))?;
    let mut path = fetch(directory, track.id, cancel).map_err(LoadError::Fetch)?;
    if is_opus_file(&path)
        && !opus_cache_window(&path).is_some_and(|window| window.covers(track.needed_window()))
    {
        with_cache_lock(|| {
            if !cancel.is_cancelled() {
                let _ = std::fs::remove_file(&path);
            }
        });
        path = fetch(directory, track.id, cancel).map_err(LoadError::Fetch)?;
    }
    fill(
        directory,
        path,
        track,
        clip,
        || is_clip_wanted(cancel, clip),
        || {
            let _ = jobs.send(Job::Started(serial, track));
        },
    )
}

pub(super) fn compress_and_cleanup(
    directory: &Path,
    id: VideoId,
    cancel: &Cancel,
) -> Result<(), CompressError> {
    if cancel.is_cancelled() {
        return Err(CompressError::Cancelled);
    }
    let m4a = cached(directory, id);
    if !is_media(&m4a) {
        return Ok(());
    }
    let _apartment = Apartment::enter();
    let _media = MediaFoundation::start().map_err(CompressError::Decode)?;
    compress_m4a_to_opus_commit(directory, id, &m4a, true, cancel)?;
    Ok(())
}

pub(super) fn spawn(start: Start, directory: Option<PathBuf>, jobs: &Sender<Job>) {
    let sender = jobs.clone();
    let failed = match start {
        Start::Load(serial, track, clip, cancel) => {
            let held = Arc::clone(&clip);
            std::thread::Builder::new()
                .name("ehud-music-load".into())
                .spawn(move || {
                    let result = load(serial, directory.as_deref(), track, &clip, &cancel, &sender);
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
                lower_thread_priority();
                let result = directory
                    .as_deref()
                    .ok_or(FetchError::NoFolder)
                    .and_then(|folder| {
                        let path = fetch(folder, id, &cancel)?;
                        if !is_opus_file(&path)
                            && !cancel.is_cancelled()
                            && let Err(error) = compress_and_cleanup(folder, id, &cancel)
                            && !matches!(error, CompressError::Cancelled)
                        {
                            debug!("{id} opus compression skipped after prefetch: {error}");
                        }
                        Ok(())
                    });
                let _ = sender.send(Job::Fetched(id, result));
            })
            .err()
            .map(|error| Job::Fetched(id, Err(FetchError::Disk(error)))),
        Start::Compress(id, cancel) => std::thread::Builder::new()
            .name("ehud-music-zip".into())
            .spawn(move || {
                lower_thread_priority();
                let result = directory
                    .as_deref()
                    .ok_or_else(|| {
                        CompressError::Disk(std::io::Error::new(
                            std::io::ErrorKind::NotFound,
                            "no cache folder",
                        ))
                    })
                    .and_then(|folder| compress_and_cleanup(folder, id, &cancel));
                let _ = sender.send(Job::Compressed(id, result));
            })
            .err()
            .map(|error| Job::Compressed(id, Err(CompressError::Disk(error)))),
    };
    if let Some(job) = failed {
        let _ = jobs.send(job);
    }
}
