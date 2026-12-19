mod opus_reader;
mod plan;
mod reader;

use super::com::Hresult;
use super::pcm::{Clip, ClipSplicer, MIN_FRAMES, Playback, SpliceOutcome};
use super::tracks::{CacheWindow, Track};
use opus_reader::OpusSource;
use plan::{FinishMode, finish_splicer, loop_frame_offset, ms_to_frames, post_skip_start_frame};
use reader::{Source, open_reader, read_range};
use std::ops::ControlFlow;
use std::path::Path;

pub(crate) use opus_reader::{TAG_END_MS, TAG_ORIGIN_MS, is_opus_file, opus_cache_window};
pub(crate) use reader::MediaFoundation;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum DecodeError {
    Startup(Hresult),
    Open(Hresult),
    Format(Hresult),
    Read(Hresult),
    StreamError,
    Opus(String),
    StaleTrim,
    Unsupported { rate_hz: u32, channels: u32 },
    TooLong,
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecodeError::Startup(hresult) => {
                write!(formatter, "Media Foundation didn't start ({hresult})")
            }
            DecodeError::Open(hresult) => write!(formatter, "couldn't open the file ({hresult})"),
            DecodeError::Format(hresult) => {
                write!(formatter, "couldn't convert to PCM ({hresult})")
            }
            DecodeError::Read(hresult) => write!(formatter, "couldn't read audio ({hresult})"),
            DecodeError::StreamError => write!(formatter, "audio stream reported a read error"),
            DecodeError::Opus(detail) => write!(formatter, "cached opus decode failed ({detail})"),
            DecodeError::StaleTrim => {
                write!(formatter, "cached opus trim doesn't cover this track range")
            }
            DecodeError::Unsupported { rate_hz, channels } => {
                write!(
                    formatter,
                    "decoder gave {rate_hz} Hz with {channels} channels"
                )
            }
            DecodeError::TooLong => write!(formatter, "track is longer than 15 minutes"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DecodeOutcome {
    Done,
    Cancelled,
    Silent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RangeStatus {
    Done,
    Cancelled,
    SeekFailed,
}

enum AudioSource {
    MediaFoundation(Source),
    Opus(Box<OpusSource>),
}

impl AudioSource {
    fn open(path: &Path, needed: CacheWindow) -> Result<AudioSource, DecodeError> {
        if is_opus_file(path) {
            OpusSource::open(path, needed).map(|source| AudioSource::Opus(Box::new(source)))
        } else {
            open_reader(path).map(AudioSource::MediaFoundation)
        }
    }

    fn read_range(
        &mut self,
        should_seek: bool,
        start_frame: usize,
        end_frame: Option<usize>,
        sink: impl FnMut(&[i16]) -> ControlFlow<()>,
    ) -> Result<(RangeStatus, usize), DecodeError> {
        match self {
            AudioSource::MediaFoundation(source) => {
                read_range(source, should_seek, start_frame, end_frame, sink)
            }
            AudioSource::Opus(source) => source.read_range(start_frame, end_frame, sink),
        }
    }
}

pub(crate) fn decode_m4a_window(
    path: &Path,
    window: CacheWindow,
    mut sink: impl FnMut(&[i16]) -> ControlFlow<()>,
) -> Result<DecodeOutcome, DecodeError> {
    let source = open_reader(path)?;
    let start_frame = ms_to_frames(window.start_ms);
    let end_frame = (window.end_ms > 0).then(|| ms_to_frames(window.end_ms));
    let (status, _) = read_range(&source, start_frame > 0, start_frame, end_frame, &mut sink)?;
    match status {
        RangeStatus::Done => Ok(DecodeOutcome::Done),
        RangeStatus::Cancelled => Ok(DecodeOutcome::Cancelled),
        RangeStatus::SeekFailed => {
            drop(source);
            let reopened = open_reader(path)?;
            let (fallback_status, _) = read_range(&reopened, false, start_frame, end_frame, sink)?;
            Ok(match fallback_status {
                RangeStatus::Done => DecodeOutcome::Done,
                RangeStatus::Cancelled => DecodeOutcome::Cancelled,
                RangeStatus::SeekFailed => DecodeOutcome::Silent,
            })
        }
    }
}

fn read_segment<OnAudio: FnMut()>(
    source: &mut AudioSource,
    should_seek: bool,
    segment_start_ms: u32,
    segment_end_ms: Option<u32>,
    track: Track,
    splicer: &mut ClipSplicer<'_, OnAudio>,
    is_wanted: &mut impl FnMut() -> bool,
) -> Result<(RangeStatus, usize), DecodeError> {
    let has_skip_overlap = track.has_skip()
        && track.skip_end_ms > segment_start_ms
        && segment_end_ms.is_none_or(|end| track.skip_start_ms < end);
    if !has_skip_overlap {
        return source.read_range(
            should_seek,
            ms_to_frames(segment_start_ms),
            segment_end_ms.map(ms_to_frames),
            |samples| {
                if !is_wanted() {
                    return ControlFlow::Break(());
                }
                splicer.push(samples);
                ControlFlow::Continue(())
            },
        );
    }
    let mut total = 0usize;
    let mut should_seek_next = should_seek;
    let mut pre_frames = 0usize;
    if track.skip_start_ms > segment_start_ms {
        let (status, frames) = source.read_range(
            should_seek_next,
            ms_to_frames(segment_start_ms),
            Some(ms_to_frames(track.skip_start_ms)),
            |samples| {
                if !is_wanted() {
                    return ControlFlow::Break(());
                }
                splicer.push(samples);
                ControlFlow::Continue(())
            },
        )?;
        total += frames;
        pre_frames = frames;
        if status != RangeStatus::Done {
            return Ok((status, total));
        }
        if frames > 0 {
            splicer.begin_splice();
        }
        should_seek_next = true;
    }
    if segment_end_ms.is_none_or(|end| track.skip_end_ms < end) {
        let post_start = post_skip_start_frame(track.skip_end_ms, pre_frames);
        let (status, frames) = source.read_range(
            should_seek_next,
            post_start,
            segment_end_ms.map(ms_to_frames),
            |samples| {
                if !is_wanted() {
                    return ControlFlow::Break(());
                }
                splicer.push(samples);
                ControlFlow::Continue(())
            },
        )?;
        total += frames;
        if status != RangeStatus::Done {
            return Ok((status, total));
        }
    }
    Ok((RangeStatus::Done, total))
}

fn decode_full(
    path: &Path,
    clip: &Clip,
    playback: Playback,
    is_wanted: &mut impl FnMut() -> bool,
    on_audio: &mut impl FnMut(),
) -> Result<DecodeOutcome, DecodeError> {
    let mut source = AudioSource::open(
        path,
        CacheWindow {
            start_ms: 0,
            end_ms: 0,
        },
    )?;
    let mut splicer = ClipSplicer::new(clip, true, 0, on_audio);
    let (status, _) = source.read_range(false, 0, None, |samples| {
        if !is_wanted() {
            return ControlFlow::Break(());
        }
        splicer.push(samples);
        ControlFlow::Continue(())
    })?;
    if status == RangeStatus::Cancelled {
        return Ok(DecodeOutcome::Cancelled);
    }
    Ok(match splicer.finish(0, true, playback) {
        SpliceOutcome::Done => DecodeOutcome::Done,
        SpliceOutcome::TooShort | SpliceOutcome::Silent => DecodeOutcome::Silent,
    })
}

pub(crate) fn decode_track(
    path: &Path,
    track: Track,
    clip: &Clip,
    mut is_wanted: impl FnMut() -> bool,
    mut on_audio: impl FnMut(),
) -> Result<DecodeOutcome, DecodeError> {
    let playback = Playback::from_looping(track.is_looping);
    let is_invalid_range = track.loop_end_ms > 0 && track.loop_end_ms <= track.start_ms;
    let is_plain = track.start_ms == 0
        && track.loop_start_ms == 0
        && track.loop_end_ms == 0
        && !track.has_skip();
    if is_plain || is_invalid_range {
        return decode_full(path, clip, playback, &mut is_wanted, &mut on_audio);
    }
    let mut source = AudioSource::open(path, track.needed_window())?;
    let end_ms = (track.loop_end_ms > 0).then_some(track.loop_end_ms);
    let should_trim_start = track.start_ms == 0 && track.loop_start_ms == 0;
    let should_trim_end = track.loop_end_ms == 0;
    let min_commit = if track.start_ms > 0 { MIN_FRAMES } else { 0 };
    let mut splicer = ClipSplicer::new(clip, should_trim_start, min_commit, &mut on_audio);
    if track.loop_start_ms >= track.start_ms {
        let (status, _) = read_segment(
            &mut source,
            track.start_ms > 0,
            track.start_ms,
            end_ms,
            track,
            &mut splicer,
            &mut is_wanted,
        )?;
        if status == RangeStatus::Cancelled {
            return Ok(DecodeOutcome::Cancelled);
        }
        let mode = if status == RangeStatus::SeekFailed {
            FinishMode::AbortIfEmpty
        } else {
            FinishMode::Commit
        };
        if let Some(done) = finish_splicer(
            clip,
            splicer,
            loop_frame_offset(track),
            should_trim_end,
            playback,
            mode,
        ) {
            return Ok(done);
        }
        drop(source);
        return decode_full(path, clip, playback, &mut is_wanted, &mut on_audio);
    }
    let (first_status, body_frames) = read_segment(
        &mut source,
        true,
        track.start_ms,
        end_ms,
        track,
        &mut splicer,
        &mut is_wanted,
    )?;
    if first_status == RangeStatus::Cancelled {
        return Ok(DecodeOutcome::Cancelled);
    }
    if first_status == RangeStatus::SeekFailed || body_frames < MIN_FRAMES {
        if let Some(done) = finish_splicer(
            clip,
            splicer,
            0,
            should_trim_end,
            playback,
            FinishMode::AbortIfEmpty,
        ) {
            return Ok(done);
        }
        drop(source);
        return decode_full(path, clip, playback, &mut is_wanted, &mut on_audio);
    }
    splicer.begin_splice();
    let (second_status, _) = read_segment(
        &mut source,
        true,
        track.loop_start_ms,
        Some(track.start_ms),
        track,
        &mut splicer,
        &mut is_wanted,
    )?;
    if second_status == RangeStatus::Cancelled {
        return Ok(DecodeOutcome::Cancelled);
    }
    if let Some(done) = finish_splicer(
        clip,
        splicer,
        0,
        should_trim_end,
        playback,
        FinishMode::Commit,
    ) {
        return Ok(done);
    }
    drop(source);
    decode_full(path, clip, playback, &mut is_wanted, &mut on_audio)
}
