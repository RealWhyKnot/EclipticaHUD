use super::{
    Body, CHANNELS, CHUNK_FRAMES, MIN_FRAMES, SEAM_FRAMES, SEAMLESS_LOOP_FRAMES, SILENCE, to_sample,
};

const MAX_LOOP_CROSSFADE_FRAMES: usize = 2 * CHUNK_FRAMES;
const SMART_TRIM_MIN_FRAMES: usize = 10 * CHUNK_FRAMES;
pub(super) const SMART_TRIM_WINDOW_FRAMES: usize = CHUNK_FRAMES / 10;
pub(super) const SMART_TRIM_TAIL_FRAMES: usize = CHUNK_FRAMES;
const SMART_TRIM_RMS_THRESHOLD: f32 = 1_036.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoopSeam {
    Continuous,
    Seamless,
    Crossfade(usize),
}

pub(super) fn crossfade_slices(tail: &mut [i16], head: &[i16]) {
    let frame_count = (tail.len() / CHANNELS).min(head.len() / CHANNELS);
    if frame_count == 0 {
        return;
    }
    let total = crate::numeric::to_f32(frame_count);
    for frame_index in 0..frame_count {
        let progress = (crate::numeric::to_f32(frame_index) + 0.5) / total;
        let angle = progress * std::f32::consts::FRAC_PI_2;
        let tail_gain = angle.cos();
        let head_gain = angle.sin();
        for channel in 0..CHANNELS {
            let sample_index = frame_index * CHANNELS + channel;
            let mixed = f32::from(tail[sample_index]) * tail_gain
                + f32::from(head[sample_index]) * head_gain;
            tail[sample_index] = to_sample(mixed);
        }
    }
}

pub(super) fn is_loud(frame: &[i16]) -> bool {
    frame
        .iter()
        .any(|sample| sample.unsigned_abs() > SILENCE.unsigned_abs())
}

fn window_rms(body: &Body, start: usize, end: usize) -> f32 {
    let sample_count = end.saturating_sub(start) * CHANNELS;
    if sample_count == 0 {
        return 0.0;
    }
    let mut sum_squares = 0.0_f64;
    for index in start..end {
        for sample in body.at(index) {
            let value = f64::from(sample);
            sum_squares += value * value;
        }
    }
    crate::numeric::to_f32((sum_squares / crate::numeric::to_f64(sample_count)).sqrt())
}

pub(super) fn trim_end(body: &Body) -> usize {
    let last_loud = (0..body.frames)
        .rev()
        .find(|&index| is_loud(&body.at(index)))
        .map_or(0, |index| index + 1);
    if body.frames < SMART_TRIM_MIN_FRAMES {
        return last_loud;
    }
    let mut window_end = last_loud;
    while window_end > 0 {
        let window_start = window_end.saturating_sub(SMART_TRIM_WINDOW_FRAMES);
        if window_rms(body, window_start, window_end) > SMART_TRIM_RMS_THRESHOLD {
            return window_end
                .saturating_add(SMART_TRIM_TAIL_FRAMES)
                .min(last_loud);
        }
        window_end = window_start;
    }
    last_loud
}

fn blend_tail_with(
    body: &mut Body,
    xfade: usize,
    mut head_at: impl FnMut(&Body, usize) -> [i16; CHANNELS],
) {
    let tail_start = body.frames - xfade;
    let total = crate::numeric::to_f32(xfade);
    for offset in 0..xfade {
        let progress = (crate::numeric::to_f32(offset) + 0.5) / total;
        let angle = progress * std::f32::consts::FRAC_PI_2;
        let tail_gain = angle.cos();
        let head_gain = angle.sin();
        let tail_frame = body.at(tail_start + offset);
        let head_frame = head_at(body, offset);
        let blended = std::array::from_fn(|channel| {
            let mixed = f32::from(tail_frame[channel]) * tail_gain
                + f32::from(head_frame[channel]) * head_gain;
            to_sample(mixed)
        });
        body.set(tail_start + offset, blended);
    }
    body.loop_crossfade_frames = xfade;
}

pub(super) fn apply_loop_seam(
    body: &mut Body,
    base: usize,
    seam: LoopSeam,
    pre_loop: &[[i16; CHANNELS]],
) -> usize {
    let loop_len = body.frames.saturating_sub(base);
    match seam {
        LoopSeam::Continuous => base,
        LoopSeam::Seamless => {
            let target = if loop_len < 2 * MIN_FRAMES {
                SEAM_FRAMES
            } else {
                SEAMLESS_LOOP_FRAMES
            };
            let xfade = target.min(loop_len / 4);
            if xfade == 0 || body.frames <= base.saturating_add(2 * xfade) {
                return base;
            }
            if base >= xfade {
                let pre_start = base - xfade;
                blend_tail_with(body, xfade, |clip_body, offset| {
                    clip_body.at(pre_start + offset)
                });
                base
            } else if pre_loop.len() >= xfade {
                let pre_start = pre_loop.len() - xfade;
                blend_tail_with(body, xfade, |_, offset| pre_loop[pre_start + offset]);
                base
            } else {
                blend_tail_with(body, xfade, |clip_body, offset| clip_body.at(base + offset));
                base + xfade
            }
        }
        LoopSeam::Crossfade(requested) => {
            let xfade = requested.min(MAX_LOOP_CROSSFADE_FRAMES).min(loop_len / 4);
            if xfade == 0 || body.frames <= base.saturating_add(2 * xfade) {
                return base;
            }
            blend_tail_with(body, xfade, |clip_body, offset| clip_body.at(base + offset));
            base + xfade
        }
    }
}
