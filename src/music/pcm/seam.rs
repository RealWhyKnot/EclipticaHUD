use super::{
    Body, CHANNELS, CHUNK_FRAMES, MIN_FRAMES, SEAM_FRAMES, SEAMLESS_LOOP_FRAMES, SILENCE, to_sample,
};

const MAX_LOOP_CROSSFADE_FRAMES: usize = 2 * CHUNK_FRAMES;
pub(super) const MICRO_ALIGN_HALF_FRAMES: usize = 48;
const MICRO_ALIGN_MIN_GAIN: f32 = 0.04;
const MICRO_ALIGN_MIN_CORR: f32 = 0.25;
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

fn seam_gains(progress: f32, correlation: f32) -> (f32, f32) {
    let tail_weight = 1.0 - progress;
    let head_weight = progress;
    let corr = correlation.clamp(0.0, 1.0);
    let power = tail_weight * tail_weight
        + head_weight * head_weight
        + 2.0 * corr * tail_weight * head_weight;
    let inv_norm = power.max(1e-6).sqrt().recip();
    (tail_weight * inv_norm, head_weight * inv_norm)
}

fn stereo_correlation(
    frame_count: usize,
    mut tail_at: impl FnMut(usize) -> [i16; CHANNELS],
    mut head_at: impl FnMut(usize) -> [i16; CHANNELS],
) -> (f32, f64, f64) {
    if frame_count < 8 {
        return (0.0, 0.0, 0.0);
    }
    let mut sum_t = [0.0_f64; CHANNELS];
    let mut sum_h = [0.0_f64; CHANNELS];
    for offset in 0..frame_count {
        let tail_frame = tail_at(offset);
        let head_frame = head_at(offset);
        for channel in 0..CHANNELS {
            sum_t[channel] += f64::from(tail_frame[channel]);
            sum_h[channel] += f64::from(head_frame[channel]);
        }
    }
    let inv_n = 1.0 / crate::numeric::to_f64(frame_count);
    let mean_t = [sum_t[0] * inv_n, sum_t[1] * inv_n];
    let mean_h = [sum_h[0] * inv_n, sum_h[1] * inv_n];
    let (mut dot, mut energy_t, mut energy_h) = (0.0_f64, 0.0_f64, 0.0_f64);
    for offset in 0..frame_count {
        let tail_frame = tail_at(offset);
        let head_frame = head_at(offset);
        for channel in 0..CHANNELS {
            let dt = f64::from(tail_frame[channel]) - mean_t[channel];
            let dh = f64::from(head_frame[channel]) - mean_h[channel];
            dot += dt * dh;
            energy_t += dt * dt;
            energy_h += dh * dh;
        }
    }
    let denom = (energy_t * energy_h).sqrt();
    if denom < 1e-6 {
        return (0.0, energy_t, energy_h);
    }
    (
        crate::numeric::to_f32((dot / denom).clamp(-1.0, 1.0)),
        energy_t,
        energy_h,
    )
}

pub(super) fn crossfade_slices_with_corr(tail: &mut [i16], head: &[i16], corr: f32) {
    let frame_count = (tail.len() / CHANNELS).min(head.len() / CHANNELS);
    if frame_count == 0 {
        return;
    }
    let total = crate::numeric::to_f32(frame_count);
    for frame_index in 0..frame_count {
        let progress = (crate::numeric::to_f32(frame_index) + 0.5) / total;
        let (tail_gain, head_gain) = seam_gains(progress, corr);
        for channel in 0..CHANNELS {
            let sample_index = frame_index * CHANNELS + channel;
            let mixed = f32::from(tail[sample_index]) * tail_gain
                + f32::from(head[sample_index]) * head_gain;
            tail[sample_index] = to_sample(mixed);
        }
    }
}

pub(super) fn crossfade_slices(tail: &mut [i16], head: &[i16]) {
    let frame_count = (tail.len() / CHANNELS).min(head.len() / CHANNELS);
    if frame_count == 0 {
        return;
    }
    let (corr, _, _) = stereo_correlation(
        frame_count,
        |offset| [tail[offset * CHANNELS], tail[offset * CHANNELS + 1]],
        |offset| [head[offset * CHANNELS], head[offset * CHANNELS + 1]],
    );
    crossfade_slices_with_corr(tail, head, corr);
}

pub(super) fn micro_align_slices(
    tail: &[i16],
    head: &[i16],
    xfade: usize,
    pad: usize,
) -> (usize, usize, f32) {
    let tail_frames = tail.len() / CHANNELS;
    let head_frames = head.len() / CHANNELS;
    if pad == 0 || tail_frames < xfade + pad || head_frames < xfade + pad {
        return (0, 0, 0.0);
    }
    let tail_base = tail_frames - xfade;
    let slice_frame =
        |buf: &[i16], index: usize| [buf[index * CHANNELS], buf[index * CHANNELS + 1]];
    let (corr_zero, _, _) = stereo_correlation(
        xfade,
        |offset| slice_frame(tail, tail_base + offset),
        |offset| slice_frame(head, pad + offset),
    );
    let mut best_corr = corr_zero;
    let mut best_trim = 0usize;
    let mut best_head_back = 0usize;
    for trim in 1..=pad {
        let (corr, energy_t, energy_h) = stereo_correlation(
            xfade,
            |offset| slice_frame(tail, tail_base - trim + offset),
            |offset| slice_frame(head, pad + offset),
        );
        if corr > best_corr && energies_compatible(energy_t, energy_h) {
            best_corr = corr;
            best_trim = trim;
            best_head_back = 0;
        }
    }
    for shift in 1..=pad {
        let (corr, energy_t, energy_h) = stereo_correlation(
            xfade,
            |offset| slice_frame(tail, tail_base + offset),
            |offset| slice_frame(head, pad - shift + offset),
        );
        if corr > best_corr && energies_compatible(energy_t, energy_h) {
            best_corr = corr;
            best_trim = 0;
            best_head_back = shift;
        }
    }
    if best_corr >= corr_zero + MICRO_ALIGN_MIN_GAIN && best_corr >= MICRO_ALIGN_MIN_CORR {
        (best_trim, best_head_back, best_corr)
    } else {
        (0, 0, corr_zero)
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

fn pre_loop_frame(
    body: &Body,
    pre_loop: &[[i16; CHANNELS]],
    end_index: usize,
    xfade: usize,
    offset: usize,
) -> [i16; CHANNELS] {
    let total_index = pre_loop.len() + end_index - xfade + offset;
    if total_index < pre_loop.len() {
        pre_loop[total_index]
    } else {
        body.at(total_index - pre_loop.len())
    }
}

fn micro_align_seam(
    body: &Body,
    base: usize,
    xfade: usize,
    pre_loop: &[[i16; CHANNELS]],
) -> (usize, usize, f32) {
    let (corr_zero, _, _) = stereo_correlation(
        xfade,
        |offset| body.at(body.frames - xfade + offset),
        |offset| pre_loop_frame(body, pre_loop, base, xfade, offset),
    );
    let max_trim = MICRO_ALIGN_HALF_FRAMES.min(
        body.frames
            .saturating_sub(base.saturating_add(2 * xfade).max(MIN_FRAMES)),
    );
    let max_head_back = MICRO_ALIGN_HALF_FRAMES
        .min(base)
        .min((pre_loop.len() + base).saturating_sub(xfade));
    let mut best_corr = corr_zero;
    let mut best_trim = 0usize;
    let mut best_head_back = 0usize;

    for trim in 1..=max_trim {
        let tail_start = body.frames - trim - xfade;
        let (corr, energy_t, energy_h) = stereo_correlation(
            xfade,
            |offset| body.at(tail_start + offset),
            |offset| pre_loop_frame(body, pre_loop, base, xfade, offset),
        );
        if corr > best_corr && energies_compatible(energy_t, energy_h) {
            best_corr = corr;
            best_trim = trim;
            best_head_back = 0;
        }
    }
    for shift in 1..=max_head_back {
        let shifted_base = base - shift;
        let tail_start = body.frames - xfade;
        let (corr, energy_t, energy_h) = stereo_correlation(
            xfade,
            |offset| body.at(tail_start + offset),
            |offset| pre_loop_frame(body, pre_loop, shifted_base, xfade, offset),
        );
        if corr > best_corr && energies_compatible(energy_t, energy_h) {
            best_corr = corr;
            best_trim = 0;
            best_head_back = shift;
        }
    }
    if best_corr >= corr_zero + MICRO_ALIGN_MIN_GAIN && best_corr >= MICRO_ALIGN_MIN_CORR {
        (best_trim, best_head_back, best_corr)
    } else {
        (0, 0, corr_zero)
    }
}

fn energies_compatible(energy_tail: f64, energy_head: f64) -> bool {
    let hi = energy_tail.max(energy_head);
    let lo = energy_tail.min(energy_head);
    hi > 1e-6 && lo * 4.0 >= hi
}

fn blend_tail_with(
    body: &mut Body,
    xfade: usize,
    correlation: f32,
    mut head_at: impl FnMut(&Body, usize) -> [i16; CHANNELS],
) {
    let tail_start = body.frames - xfade;
    let total = crate::numeric::to_f32(xfade);
    for offset in 0..xfade {
        let progress = (crate::numeric::to_f32(offset) + 0.5) / total;
        let (tail_gain, head_gain) = seam_gains(progress, correlation);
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
            if pre_loop.len().saturating_add(base) >= xfade {
                let (trim, head_back, corr) = micro_align_seam(body, base, xfade, pre_loop);
                if trim > 0 {
                    body.frames -= trim;
                    body.chunks.truncate(body.frames.div_ceil(CHUNK_FRAMES));
                }
                let aligned_base = base - head_back;
                blend_tail_with(body, xfade, corr, |clip_body, offset| {
                    pre_loop_frame(clip_body, pre_loop, aligned_base, xfade, offset)
                });
                aligned_base
            } else {
                let tail_start = body.frames - xfade;
                let (corr, _, _) = stereo_correlation(
                    xfade,
                    |offset| body.at(tail_start + offset),
                    |offset| body.at(base + offset),
                );
                blend_tail_with(body, xfade, corr, |clip_body, offset| {
                    clip_body.at(base + offset)
                });
                base + xfade
            }
        }
        LoopSeam::Crossfade(requested) => {
            let xfade = requested.min(MAX_LOOP_CROSSFADE_FRAMES).min(loop_len / 4);
            if xfade == 0 || body.frames <= base.saturating_add(2 * xfade) {
                return base;
            }
            let tail_start = body.frames - xfade;
            let (corr, _, _) = stereo_correlation(
                xfade,
                |offset| body.at(tail_start + offset),
                |offset| body.at(base + offset),
            );
            blend_tail_with(body, xfade, corr, |clip_body, offset| {
                clip_body.at(base + offset)
            });
            base + xfade
        }
    }
}
