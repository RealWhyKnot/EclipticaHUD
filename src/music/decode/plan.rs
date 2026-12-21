use super::super::pcm::{
    CHANNELS, Clip, ClipSplicer, LoopSeam, Playback, RATE_HZ, SEAMLESS_LOOP_MS, SPLICE_FRAMES,
    SpliceOutcome,
};
use super::super::tracks::Track;
use super::DecodeOutcome;

pub(super) fn ms_to_frames(milliseconds: u32) -> usize {
    crate::numeric::to_usize(u64::from(milliseconds) * u64::from(RATE_HZ) / 1000)
}

pub(super) fn frames_to_ms(frames: usize) -> u32 {
    crate::numeric::to_u32(crate::numeric::to_u64(frames) * 1000 / u64::from(RATE_HZ))
}

fn stamp_to_frame(stamp_100ns: i64) -> i64 {
    let rate = i128::from(RATE_HZ);
    let stamp = i128::from(stamp_100ns);
    let frame = if stamp >= 0 {
        (stamp * rate + 5_000_000) / 10_000_000
    } else {
        -((-stamp * rate + 5_000_000) / 10_000_000)
    };
    crate::numeric::to_i64(frame)
}

fn skipped_before(time_ms: u32, track: Track) -> u32 {
    if track.has_skip() && time_ms > track.skip_start_ms {
        time_ms.min(track.skip_end_ms) - track.skip_start_ms
    } else {
        0
    }
}

pub(super) fn loop_frame_offset(track: Track) -> usize {
    let skipped = skipped_before(track.loop_start_ms, track)
        .saturating_sub(skipped_before(track.start_ms, track));
    let offset_ms = track
        .loop_start_ms
        .saturating_sub(track.start_ms)
        .saturating_sub(skipped);
    ms_to_frames(offset_ms)
}

pub(super) fn post_skip_start_frame(skip_end_ms: u32, pre_frames: usize) -> usize {
    ms_to_frames(skip_end_ms).saturating_sub(pre_frames.min(SPLICE_FRAMES))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SampleWindow {
    pub(super) next_frame: i64,
    pub(super) start_offset: usize,
    pub(super) end_offset: usize,
    pub(super) has_reached_end: bool,
}

pub(super) fn trim_sample_window(
    current_frame: Option<i64>,
    stamp_100ns: i64,
    frame_count: usize,
    start_frame: i64,
    end_frame: Option<i64>,
) -> SampleWindow {
    let anchored = stamp_to_frame(stamp_100ns);
    let frame_position = match current_frame {
        Some(expected) if anchored.abs_diff(expected) <= 2 => expected,
        _ => anchored,
    };
    let frame_count_i64 = crate::numeric::to_i64(frame_count);
    let next_frame = frame_position.saturating_add(frame_count_i64);
    let start_offset = if frame_position < start_frame {
        crate::numeric::to_usize(
            start_frame
                .saturating_sub(frame_position)
                .min(frame_count_i64),
        )
    } else {
        0
    };
    let end_offset = match end_frame {
        Some(limit) if next_frame > limit => crate::numeric::to_usize(
            limit
                .saturating_sub(frame_position)
                .clamp(0, frame_count_i64),
        ),
        _ => frame_count,
    };
    let has_reached_end = end_frame.is_some_and(|limit| next_frame >= limit);
    SampleWindow {
        next_frame,
        start_offset,
        end_offset,
        has_reached_end,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FinishMode {
    Commit,
    AbortIfEmpty,
}

pub(super) fn loop_seam(track: Track) -> LoopSeam {
    if track.loop_fade_ms > 0 {
        LoopSeam::Crossfade(ms_to_frames(track.loop_fade_ms))
    } else {
        LoopSeam::Seamless
    }
}

pub(super) fn loop_splice_ms(track: Track) -> u32 {
    if track.loop_fade_ms > 0 {
        track.loop_fade_ms.min(250)
    } else {
        SEAMLESS_LOOP_MS
    }
}

#[derive(Clone, Copy)]
pub(super) struct FinishPlan<'samples> {
    pub(super) base_loop_start: usize,
    pub(super) should_trim_end: bool,
    pub(super) playback: Playback,
    pub(super) mode: FinishMode,
    pub(super) seam: LoopSeam,
    pub(super) pre_loop: &'samples [[i16; CHANNELS]],
}

#[cfg(test)]
pub(super) fn finish_splicer<OnAudio: FnMut()>(
    clip: &Clip,
    splicer: ClipSplicer<'_, OnAudio>,
    base_loop_start: usize,
    should_trim_end: bool,
    playback: Playback,
    mode: FinishMode,
) -> Option<DecodeOutcome> {
    finish_splicer_with_seam(
        clip,
        splicer,
        FinishPlan {
            base_loop_start,
            should_trim_end,
            playback,
            mode,
            seam: LoopSeam::Seamless,
            pre_loop: &[],
        },
    )
}

pub(super) fn finish_splicer_with_seam<OnAudio: FnMut()>(
    clip: &Clip,
    splicer: ClipSplicer<'_, OnAudio>,
    plan: FinishPlan<'_>,
) -> Option<DecodeOutcome> {
    if plan.mode == FinishMode::AbortIfEmpty && !clip.read().has_audio() {
        drop(splicer);
        return None;
    }
    match splicer.finish_with_seam(
        plan.base_loop_start,
        plan.should_trim_end,
        plan.playback,
        plan.seam,
        plan.pre_loop,
    ) {
        SpliceOutcome::Done => Some(DecodeOutcome::Done),
        SpliceOutcome::TooShort if !clip.read().has_audio() => None,
        SpliceOutcome::TooShort | SpliceOutcome::Silent => Some(DecodeOutcome::Silent),
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::pcm::{CHANNELS, MIN_FRAMES};
    use super::*;

    #[test]
    fn stamp_to_frame_handles_zero_rounding_negative_and_extremes() {
        assert_eq!(stamp_to_frame(0), 0);
        assert_eq!(stamp_to_frame(10_000_000), i64::from(RATE_HZ));
        assert_eq!(stamp_to_frame(-10_000_000), -i64::from(RATE_HZ));
        assert_eq!(stamp_to_frame(104), 0);
        assert_eq!(stamp_to_frame(105), 1);
        assert_eq!(stamp_to_frame(-104), 0);
        assert_eq!(stamp_to_frame(-105), -1);
        assert_eq!(stamp_to_frame(i64::MAX), 44_272_185_776_902_924);
        assert_eq!(stamp_to_frame(i64::MIN), -44_272_185_776_902_924);
    }

    #[test]
    fn skipped_before_tracks_no_skip_and_skip_boundaries() {
        let plain = Track::looped("VKfyq_hOL0c", 240, 31_050, 103_070);
        assert_eq!(skipped_before(50_000, plain), 0);

        let cone = Track::with_skip("4d6WNmJo--E", 600, 16_440, 240_150, 12_100, 16_440);
        assert_eq!(skipped_before(0, cone), 0);
        assert_eq!(skipped_before(12_100, cone), 0);
        assert_eq!(skipped_before(13_500, cone), 1_400);
        assert_eq!(skipped_before(16_440, cone), 4_340);
        assert_eq!(skipped_before(240_150, cone), 4_340);
    }

    #[test]
    fn loop_frame_offset_and_post_skip_read_start_align_cleanly() {
        let cone = Track::with_skip("4d6WNmJo--E", 600, 16_440, 240_150, 12_100, 16_440);
        assert_eq!(loop_frame_offset(cone), ms_to_frames(11_500));

        let jim_phase_three =
            Track::with_skip("kxrsAVfW4Nw", 30_290, 30_170, 386_000, 271_140, 311_350);
        assert_eq!(loop_frame_offset(jim_phase_three), 0);
        assert_eq!(skipped_before(386_000, jim_phase_three), 40_210);

        let looped_track = Track::looped("VKfyq_hOL0c", 240, 31_050, 103_070);
        assert_eq!(loop_frame_offset(looped_track), ms_to_frames(31_050 - 240));

        let late_loop = Track::with_skip("test_track0", 500, 8_000, 20_000, 2_000, 5_000);
        assert_eq!(
            loop_frame_offset(late_loop),
            ms_to_frames(8_000 - 500 - 3_000)
        );

        assert_eq!(
            post_skip_start_frame(16_440, ms_to_frames(11_500)),
            ms_to_frames(16_440) - SPLICE_FRAMES
        );
        assert_eq!(post_skip_start_frame(16_440, 0), ms_to_frames(16_440));
        assert_eq!(post_skip_start_frame(5, 5_000), 0);

        let synth = Track::with_skip("test_track1", 100, 800, 1_200, 500, 800);
        let pre_start = ms_to_frames(synth.start_ms);
        let skip_start = ms_to_frames(synth.skip_start_ms);
        let skip_end = ms_to_frames(synth.skip_end_ms);
        let end = ms_to_frames(synth.loop_end_ms);
        let lead_in_len = skip_start - pre_start;
        let post_start = post_skip_start_frame(synth.skip_end_ms, lead_in_len);
        assert_eq!(post_start, skip_end - SPLICE_FRAMES);

        let source_sample = |frame: usize| -> [i16; CHANNELS] {
            let sample = crate::numeric::to_i16((frame % 10_000) + 100);
            [sample, sample]
        };
        let clip = Clip::default();
        let mut splicer = ClipSplicer::new(&clip, false, 0, || {});
        let lead_in: Vec<i16> = (pre_start..skip_start).flat_map(source_sample).collect();
        splicer.push(&lead_in);
        splicer.begin_splice();
        let post: Vec<i16> = (post_start..end).flat_map(source_sample).collect();
        splicer.push(&post);
        let loop_base = loop_frame_offset(synth);
        assert_eq!(loop_base, lead_in_len);
        assert_eq!(
            splicer.finish(loop_base, false, Playback::Loop),
            SpliceOutcome::Done
        );

        let body = clip.read();
        assert_eq!(body.frames(), lead_in_len + (end - skip_end));
        assert_eq!(
            body.frame(lead_in_len).map(|frame| frame.0),
            Some(source_sample(skip_end))
        );
    }

    #[test]
    fn trim_sample_window_clamps_and_tracks_continuity() {
        let initial_window = trim_sample_window(None, 0, 1000, 2000, Some(5000));
        assert_eq!(
            initial_window,
            SampleWindow {
                next_frame: 1000,
                start_offset: 1000,
                end_offset: 1000,
                has_reached_end: false,
            }
        );

        let continued_window =
            trim_sample_window(Some(1000), 10_000_000 / 48, 1500, 2000, Some(5000));
        assert_eq!(
            continued_window,
            SampleWindow {
                next_frame: 2500,
                start_offset: 1000,
                end_offset: 1500,
                has_reached_end: false,
            }
        );

        let jitter_anchored_window = trim_sample_window(
            Some(2500),
            2502 * 10_000_000 / 48_000,
            1000,
            2000,
            Some(5000),
        );
        assert_eq!(
            jitter_anchored_window,
            SampleWindow {
                next_frame: 3500,
                start_offset: 0,
                end_offset: 1000,
                has_reached_end: false,
            }
        );

        let reanchored_window = trim_sample_window(Some(4500), 0, 1000, 2000, Some(5000));
        assert_eq!(
            reanchored_window,
            SampleWindow {
                next_frame: 1000,
                start_offset: 1000,
                end_offset: 1000,
                has_reached_end: false,
            }
        );

        let trimmed_end_window =
            trim_sample_window(None, 4500 * 10_000_000 / 48_000, 1000, 2000, Some(5000));
        assert_eq!(
            trimmed_end_window,
            SampleWindow {
                next_frame: 5500,
                start_offset: 0,
                end_offset: 500,
                has_reached_end: true,
            }
        );

        let spanning_window =
            trim_sample_window(None, 1500 * 10_000_000 / 48_000, 4000, 2000, Some(5000));
        assert_eq!(
            spanning_window,
            SampleWindow {
                next_frame: 5500,
                start_offset: 500,
                end_offset: 3500,
                has_reached_end: true,
            }
        );

        let past_end_window = trim_sample_window(
            Some(5000),
            5000 * 10_000_000 / 48_000,
            1000,
            2000,
            Some(5000),
        );
        assert_eq!(
            past_end_window,
            SampleWindow {
                next_frame: 6000,
                start_offset: 0,
                end_offset: 0,
                has_reached_end: true,
            }
        );

        let max_stamp_window = trim_sample_window(None, i64::MAX, 1024, 0, None);
        assert!(!max_stamp_window.has_reached_end);
        assert_eq!(max_stamp_window.start_offset, 0);
        assert_eq!(max_stamp_window.end_offset, 1024);

        let min_stamp_window = trim_sample_window(None, i64::MIN, 1024, 0, Some(100));
        assert!(!min_stamp_window.has_reached_end);
        assert_eq!(min_stamp_window.start_offset, 1024);
        assert_eq!(min_stamp_window.end_offset, 1024);
    }

    #[test]
    fn finish_splicer_skips_full_fallback_once_frames_are_committed() {
        let committed_clip = Clip::default();
        let mut splicer = ClipSplicer::new(&committed_clip, false, MIN_FRAMES, || {});
        let samples = vec![500i16; (MIN_FRAMES + SPLICE_FRAMES) * CHANNELS];
        splicer.push(&samples);
        assert!(committed_clip.read().has_audio());
        splicer.begin_splice();
        assert_eq!(
            finish_splicer(
                &committed_clip,
                splicer,
                0,
                false,
                Playback::Loop,
                FinishMode::AbortIfEmpty
            ),
            Some(DecodeOutcome::Done)
        );
        assert_eq!(committed_clip.read().frames(), MIN_FRAMES + SPLICE_FRAMES);

        let empty_clip = Clip::default();
        let mut empty_splicer = ClipSplicer::new(&empty_clip, false, MIN_FRAMES, || {});
        empty_splicer.push(&vec![500i16; 128 * CHANNELS]);
        assert!(!empty_clip.read().has_audio());
        assert_eq!(
            finish_splicer(
                &empty_clip,
                empty_splicer,
                0,
                false,
                Playback::Loop,
                FinishMode::AbortIfEmpty
            ),
            None
        );
        assert_eq!(empty_clip.read().frames(), 0);
    }

    #[test]
    fn loop_seam_and_splice_respect_explicit_loop_fade() {
        let plain = Track::looped("test_fade00", 1_000, 5_000, 20_000);
        assert_eq!(loop_seam(plain), LoopSeam::Seamless);
        assert_eq!(loop_splice_ms(plain), SEAMLESS_LOOP_MS);

        let faded = plain.with_loop_fade(350);
        assert_eq!(loop_seam(faded), LoopSeam::Crossfade(ms_to_frames(350)));
        assert_eq!(loop_splice_ms(faded), 250);
    }
}
