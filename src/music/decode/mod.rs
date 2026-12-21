mod opus_reader;
mod plan;
mod reader;

use super::com::Hresult;
use super::pcm::{
    CHANNELS, Clip, ClipSplicer, LoopSeam, MICRO_ALIGN_PAD_MS, MIN_FRAMES, Playback, SEAM_FRAMES,
    SEAMLESS_LOOP_FRAMES, SEAMLESS_LOOP_MS, SpliceOutcome,
};
use super::tracks::{CacheWindow, Track};
use opus_reader::OpusSource;
use plan::{
    FinishMode, FinishPlan, finish_splicer_with_seam, loop_frame_offset, loop_seam, loop_splice_ms,
    ms_to_frames, post_skip_start_frame,
};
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

    fn origin_ms(&self) -> u32 {
        match self {
            AudioSource::MediaFoundation(_) => 0,
            AudioSource::Opus(source) => source.origin_ms(),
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

fn decode_forward_loop<OnAudio: FnMut()>(
    source: &mut AudioSource,
    track: Track,
    clip: &Clip,
    mut splicer: ClipSplicer<'_, OnAudio>,
    is_wanted: &mut impl FnMut() -> bool,
) -> Result<Option<DecodeOutcome>, DecodeError> {
    let end_ms = (track.loop_end_ms > 0).then_some(track.loop_end_ms);
    let should_trim_end = track.loop_end_ms == 0;
    let playback = Playback::from_looping(track.is_looping);
    let base = loop_frame_offset(track);
    let seam = loop_seam(track);
    let mut pre_loop: Vec<[i16; CHANNELS]> = Vec::new();
    let needs_pre_loop = track.is_looping
        && seam == LoopSeam::Seamless
        && base < SEAMLESS_LOOP_FRAMES
        && !track.has_skip()
        && track.loop_start_ms >= source.origin_ms().saturating_add(SEAMLESS_LOOP_MS);
    let (status, _) = if needs_pre_loop {
        let lead_start_ms = track.loop_start_ms - SEAMLESS_LOOP_MS;
        let pre_start = ms_to_frames(lead_start_ms);
        let mut pre_remaining = ms_to_frames(track.start_ms).saturating_sub(pre_start);
        source.read_range(
            lead_start_ms > 0,
            pre_start,
            end_ms.map(ms_to_frames),
            |samples| {
                if !is_wanted() {
                    return ControlFlow::Break(());
                }
                if pre_remaining > 0 {
                    let available = samples.len() / CHANNELS;
                    let take = pre_remaining.min(available);
                    for frame in samples[..take * CHANNELS].as_chunks::<CHANNELS>().0 {
                        pre_loop.push(*frame);
                    }
                    pre_remaining -= take;
                    if available > take {
                        splicer.push(&samples[take * CHANNELS..]);
                    }
                } else {
                    splicer.push(samples);
                }
                ControlFlow::Continue(())
            },
        )?
    } else {
        read_segment(
            source,
            track.start_ms > 0,
            track.start_ms,
            end_ms,
            track,
            &mut splicer,
            is_wanted,
        )?
    };
    if status == RangeStatus::Cancelled {
        return Ok(Some(DecodeOutcome::Cancelled));
    }
    let mode = if status == RangeStatus::SeekFailed {
        FinishMode::AbortIfEmpty
    } else {
        FinishMode::Commit
    };
    Ok(finish_splicer_with_seam(
        clip,
        splicer,
        FinishPlan {
            base_loop_start: base,
            should_trim_end,
            playback,
            mode,
            seam,
            pre_loop: &pre_loop,
        },
    ))
}

fn decode_wrapped_loop<OnAudio: FnMut()>(
    source: &mut AudioSource,
    track: Track,
    clip: &Clip,
    mut splicer: ClipSplicer<'_, OnAudio>,
    is_wanted: &mut impl FnMut() -> bool,
) -> Result<Option<DecodeOutcome>, DecodeError> {
    let end_ms = (track.loop_end_ms > 0).then_some(track.loop_end_ms);
    let should_trim_end = track.loop_end_ms == 0;
    let playback = Playback::from_looping(track.is_looping);
    let (first_status, body_frames) = read_segment(
        source,
        true,
        track.start_ms,
        end_ms,
        track,
        &mut splicer,
        is_wanted,
    )?;
    if first_status == RangeStatus::Cancelled {
        return Ok(Some(DecodeOutcome::Cancelled));
    }
    if first_status == RangeStatus::SeekFailed || body_frames < MIN_FRAMES {
        return Ok(finish_splicer_with_seam(
            clip,
            splicer,
            FinishPlan {
                base_loop_start: 0,
                should_trim_end,
                playback,
                mode: FinishMode::AbortIfEmpty,
                seam: loop_seam(track),
                pre_loop: &[],
            },
        ));
    }
    let splice_ms = loop_splice_ms(track);
    let can_aligned_pre = track.loop_fade_ms == 0
        && !track.has_skip()
        && body_frames >= ms_to_frames(splice_ms + MICRO_ALIGN_PAD_MS)
        && track.loop_start_ms
            >= source
                .origin_ms()
                .saturating_add(splice_ms + MICRO_ALIGN_PAD_MS);
    let can_pre_align = track.loop_fade_ms == 0
        && track.loop_start_ms >= source.origin_ms().saturating_add(splice_ms);
    let second_start_ms =
        if can_aligned_pre && splicer.begin_aligned_splice(ms_to_frames(splice_ms)) {
            track.loop_start_ms - splice_ms - MICRO_ALIGN_PAD_MS
        } else {
            if !can_aligned_pre {
                splicer.begin_splice_with(ms_to_frames(splice_ms));
            }
            if can_pre_align {
                track.loop_start_ms - splice_ms
            } else {
                track.loop_start_ms
            }
        };
    let expected_second = ms_to_frames(track.start_ms.saturating_sub(second_start_ms));
    let (second_status, second_frames) = read_segment(
        source,
        true,
        second_start_ms,
        Some(track.start_ms),
        track,
        &mut splicer,
        is_wanted,
    )?;
    if second_status == RangeStatus::Cancelled {
        return Ok(Some(DecodeOutcome::Cancelled));
    }
    let wrap_seam = if second_status == RangeStatus::Done
        && second_frames >= expected_second.saturating_sub(SEAM_FRAMES)
    {
        LoopSeam::Continuous
    } else {
        LoopSeam::Seamless
    };
    Ok(finish_splicer_with_seam(
        clip,
        splicer,
        FinishPlan {
            base_loop_start: 0,
            should_trim_end,
            playback,
            mode: FinishMode::Commit,
            seam: wrap_seam,
            pre_loop: &[],
        },
    ))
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
    let should_trim_start = track.start_ms == 0 && track.loop_start_ms == 0;
    let min_commit = if track.start_ms > 0 { MIN_FRAMES } else { 0 };
    let splicer = ClipSplicer::new(clip, should_trim_start, min_commit, &mut on_audio);
    let done = if track.loop_start_ms >= track.start_ms {
        decode_forward_loop(&mut source, track, clip, splicer, &mut is_wanted)?
    } else {
        decode_wrapped_loop(&mut source, track, clip, splicer, &mut is_wanted)?
    };
    if let Some(outcome) = done {
        return Ok(outcome);
    }
    drop(source);
    decode_full(path, clip, playback, &mut is_wanted, &mut on_audio)
}
