use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

pub(crate) const RATE_HZ: u32 = 48_000;
pub(crate) const CHANNELS: usize = 2;
pub(crate) const DEFAULT_VOLUME: u8 = 25;
const SILENCE: i16 = 8;
pub(crate) const SEAM_FRAMES: usize = 576;
const SEAM_JUMP: i32 = 600;
pub(crate) const MIN_FRAMES: usize = 4 * SEAM_FRAMES;
const CHUNK_FRAMES: usize = 48_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Playback {
    Loop,
    OneShot,
}

impl Playback {
    pub(crate) const fn from_looping(is_looping: bool) -> Playback {
        if is_looping {
            Playback::Loop
        } else {
            Playback::OneShot
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Fill {
    #[default]
    Growing,
    Done,
    Failed,
}

pub(crate) struct Body {
    chunks: Vec<Box<[i16]>>,
    frames: usize,
    loop_start: usize,
    fill: Fill,
    should_trim_start: bool,
    is_looping: bool,
}

impl Default for Body {
    fn default() -> Body {
        Body {
            chunks: Vec::new(),
            frames: 0,
            loop_start: 0,
            fill: Fill::Growing,
            should_trim_start: true,
            is_looping: true,
        }
    }
}

impl Body {
    fn failed() -> Body {
        Body {
            fill: Fill::Failed,
            ..Body::default()
        }
    }

    pub(crate) fn frames(&self) -> usize {
        self.frames
    }

    pub(crate) fn is_looping(&self) -> bool {
        self.is_looping
    }

    pub(crate) fn secs(&self) -> f32 {
        crate::numeric::to_f32(self.frames) / crate::numeric::to_f32(RATE_HZ)
    }

    pub(crate) fn loop_start(&self) -> usize {
        self.loop_start
    }

    pub(crate) fn loop_start_secs(&self) -> f32 {
        crate::numeric::to_f32(self.loop_start) / crate::numeric::to_f32(RATE_HZ)
    }

    pub(crate) fn fill(&self) -> Fill {
        self.fill
    }

    pub(crate) fn has_audio(&self) -> bool {
        self.frames > 0 && self.fill != Fill::Failed
    }

    pub(crate) fn frame(&self, index: usize) -> Option<([i16; CHANNELS], usize)> {
        let at = if index < self.frames {
            index
        } else if self.fill == Fill::Done && self.is_looping {
            self.loop_start
        } else {
            return None;
        };
        let next = if self.fill == Fill::Done && self.is_looping && at + 1 >= self.frames {
            self.loop_start
        } else {
            at + 1
        };
        Some((self.at(at), next))
    }

    fn at(&self, index: usize) -> [i16; CHANNELS] {
        let offset = index % CHUNK_FRAMES * CHANNELS;
        let chunk = &self.chunks[index / CHUNK_FRAMES];
        std::array::from_fn(|channel| chunk[offset + channel])
    }

    fn set(&mut self, index: usize, frame: [i16; CHANNELS]) {
        let offset = index % CHUNK_FRAMES * CHANNELS;
        self.chunks[index / CHUNK_FRAMES][offset..offset + CHANNELS].copy_from_slice(&frame);
    }

    fn push(&mut self, frame: [i16; CHANNELS]) {
        if self.frames / CHUNK_FRAMES == self.chunks.len() {
            self.chunks
                .push(vec![0; CHUNK_FRAMES * CHANNELS].into_boxed_slice());
        }
        self.frames += 1;
        self.set(self.frames - 1, frame);
    }
}

#[derive(Default)]
pub(crate) struct Clip {
    body: RwLock<Body>,
}

impl Clip {
    #[cfg(test)]
    pub(crate) fn new(samples: &[i16]) -> Option<Clip> {
        let clip = Clip::default();
        clip.append(samples);
        clip.finish().then_some(clip)
    }

    pub(crate) fn read(&self) -> RwLockReadGuard<'_, Body> {
        self.body.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, Body> {
        self.body.write().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn set_trim_start(&self, should_trim_start: bool) {
        let mut body = self.write();
        if body.frames == 0 && body.fill == Fill::Growing {
            body.should_trim_start = should_trim_start;
        }
    }

    pub(crate) fn append(&self, samples: &[i16]) {
        let frames = samples.as_chunks::<CHANNELS>().0;
        let mut body = self.write();
        if body.fill != Fill::Growing {
            return;
        }
        let start = if body.frames == 0 && body.should_trim_start {
            frames
                .iter()
                .position(|frame| is_loud(frame))
                .unwrap_or(frames.len())
        } else {
            0
        };
        for frame in &frames[start..] {
            body.push(*frame);
        }
    }

    #[cfg(test)]
    pub(crate) fn finish(&self) -> bool {
        self.finish_at(0, true, Playback::Loop)
    }

    pub(crate) fn finish_at(
        &self,
        base_loop_start: usize,
        should_trim_end: bool,
        playback: Playback,
    ) -> bool {
        let mut body = self.write();
        if body.fill != Fill::Growing {
            return body.fill == Fill::Done;
        }
        let end = if should_trim_end {
            (0..body.frames)
                .rev()
                .find(|&index| is_loud(&body.at(index)))
                .map_or(0, |index| index + 1)
        } else {
            body.frames
        };
        if end < MIN_FRAMES {
            *body = Body::failed();
            return false;
        }
        body.frames = end;
        body.chunks.truncate(end.div_ceil(CHUNK_FRAMES));
        let base = if base_loop_start + MIN_FRAMES <= end {
            base_loop_start
        } else {
            0
        };
        let is_looping = playback == Playback::Loop;
        body.is_looping = is_looping;
        body.loop_start = if is_looping {
            seam(&mut body, base)
        } else {
            base
        };
        body.fill = Fill::Done;
        true
    }

    pub(crate) fn fail(&self) {
        *self.write() = Body::failed();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpliceOutcome {
    Done,
    TooShort,
    Silent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Buffering,
    Committed,
    Notified,
}

pub(crate) struct ClipSplicer<'clip, OnAudio> {
    clip: &'clip Clip,
    should_trim_start: bool,
    min_commit_frames: usize,
    stage: Stage,
    pending: Vec<i16>,
    tail: Vec<i16>,
    is_splicing: bool,
    head: Vec<i16>,
    on_audio: OnAudio,
}

impl<'clip, OnAudio: FnMut()> ClipSplicer<'clip, OnAudio> {
    pub(crate) fn new(
        clip: &'clip Clip,
        should_trim_start: bool,
        min_commit_frames: usize,
        on_audio: OnAudio,
    ) -> ClipSplicer<'clip, OnAudio> {
        ClipSplicer {
            clip,
            should_trim_start,
            min_commit_frames,
            stage: Stage::Buffering,
            pending: Vec::new(),
            tail: Vec::new(),
            is_splicing: false,
            head: Vec::new(),
            on_audio,
        }
    }

    pub(crate) fn push(&mut self, samples: &[i16]) {
        let aligned = samples.len() - samples.len() % CHANNELS;
        let samples = &samples[..aligned];
        if samples.is_empty() {
            return;
        }
        if self.is_splicing {
            self.head.extend_from_slice(samples);
            if self.head.len() < self.tail.len() {
                return;
            }
            let overlap_frames = self.tail.len() / CHANNELS;
            let mut blended = std::mem::take(&mut self.tail);
            crossfade_slices(&mut blended, &self.head[..overlap_frames * CHANNELS]);
            self.emit(&blended);
            self.is_splicing = false;
            let mut rest = std::mem::take(&mut self.head);
            rest.drain(..overlap_frames * CHANNELS);
            self.push_plain(&rest);
        } else {
            self.push_plain(samples);
        }
    }

    pub(crate) fn begin_splice(&mut self) {
        if self.is_splicing {
            self.flush_pending_splice();
        }
        if !self.tail.is_empty() {
            self.is_splicing = true;
            self.head.clear();
        }
    }

    pub(crate) fn finish(
        mut self,
        base_loop_start: usize,
        should_trim_end: bool,
        playback: Playback,
    ) -> SpliceOutcome {
        if self.is_splicing {
            self.flush_pending_splice();
        }
        let tail = std::mem::take(&mut self.tail);
        if !tail.is_empty() {
            self.emit(&tail);
        }
        if self.stage == Stage::Buffering {
            let buffered = self.pending.len() / CHANNELS;
            if buffered < self.min_commit_frames {
                return SpliceOutcome::TooShort;
            }
            let pending = std::mem::take(&mut self.pending);
            self.commit(&pending);
        }
        if self
            .clip
            .finish_at(base_loop_start, should_trim_end, playback)
        {
            SpliceOutcome::Done
        } else {
            SpliceOutcome::Silent
        }
    }

    fn push_plain(&mut self, samples: &[i16]) {
        if samples.is_empty() {
            return;
        }
        self.tail.extend_from_slice(samples);
        let max_tail = SEAM_FRAMES * CHANNELS;
        if self.tail.len() > max_tail {
            let emit_len = self.tail.len() - max_tail;
            let mut ready = self.tail.drain(..emit_len).collect::<Vec<i16>>();
            self.emit(&ready);
            ready.clear();
        }
    }

    fn flush_pending_splice(&mut self) {
        let tail_frames = self.tail.len() / CHANNELS;
        let head_frames = self.head.len() / CHANNELS;
        let overlap_frames = tail_frames.min(head_frames);
        if overlap_frames > 0 {
            let keep = (tail_frames - overlap_frames) * CHANNELS;
            let mut tail = std::mem::take(&mut self.tail);
            if keep > 0 {
                self.emit(&tail[..keep]);
            }
            crossfade_slices(&mut tail[keep..], &self.head[..overlap_frames * CHANNELS]);
            self.emit(&tail[keep..]);
            let rest = std::mem::take(&mut self.head);
            self.tail
                .extend_from_slice(&rest[overlap_frames * CHANNELS..]);
        } else {
            let tail = std::mem::take(&mut self.tail);
            self.emit(&tail);
        }
        self.head.clear();
        self.is_splicing = false;
    }

    fn emit(&mut self, samples: &[i16]) {
        if samples.is_empty() {
            return;
        }
        if self.stage != Stage::Buffering {
            self.append_and_notify(samples);
            return;
        }
        self.pending.extend_from_slice(samples);
        if self.pending.len() / CHANNELS >= self.min_commit_frames {
            let pending = std::mem::take(&mut self.pending);
            self.commit(&pending);
        }
    }

    fn commit(&mut self, samples: &[i16]) {
        self.clip.set_trim_start(self.should_trim_start);
        self.stage = Stage::Committed;
        self.append_and_notify(samples);
    }

    fn append_and_notify(&mut self, samples: &[i16]) {
        self.clip.append(samples);
        if self.stage == Stage::Committed && self.clip.read().has_audio() {
            self.stage = Stage::Notified;
            (self.on_audio)();
        }
    }
}

fn crossfade_slices(tail: &mut [i16], head: &[i16]) {
    let frame_count = (tail.len() / CHANNELS).min(head.len() / CHANNELS);
    if frame_count == 0 {
        return;
    }
    for frame_index in 0..frame_count {
        let weight = crate::numeric::to_f32(frame_index + 1) / crate::numeric::to_f32(frame_count);
        for channel in 0..CHANNELS {
            let sample_index = frame_index * CHANNELS + channel;
            let from = f32::from(tail[sample_index]);
            tail[sample_index] = to_sample(from + (f32::from(head[sample_index]) - from) * weight);
        }
    }
}

fn is_loud(frame: &[i16]) -> bool {
    frame
        .iter()
        .any(|sample| sample.unsigned_abs() > SILENCE.unsigned_abs())
}

fn seam(body: &mut Body, base: usize) -> usize {
    let (first, last) = (body.at(base), body.at(body.frames - 1));
    let jump = first
        .iter()
        .zip(last)
        .map(|(head, tail)| (i32::from(tail) - i32::from(*head)).abs())
        .max()
        .unwrap_or(0);
    if jump <= SEAM_JUMP {
        return base;
    }
    let tail = body.frames - SEAM_FRAMES;
    for frame_index in 0..SEAM_FRAMES {
        let weight = crate::numeric::to_f32(frame_index + 1) / crate::numeric::to_f32(SEAM_FRAMES);
        let (old, head) = (body.at(tail + frame_index), body.at(base + frame_index));
        let mixed = std::array::from_fn(|channel| {
            let from = f32::from(old[channel]);
            to_sample(from + (f32::from(head[channel]) - from) * weight)
        });
        body.set(tail + frame_index, mixed);
    }
    base + SEAM_FRAMES
}

pub(crate) fn to_sample(value: f32) -> i16 {
    crate::numeric::to_i16(value.round())
}

pub(crate) fn gain(volume: u8) -> f32 {
    let level = f32::from(volume.min(100)) / 100.0;
    level * level
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    fn tone(frames: usize, period: usize, amplitude: f32) -> Vec<i16> {
        (0..frames)
            .flat_map(|frame_index| {
                let phase =
                    crate::numeric::to_f32(frame_index % period) / crate::numeric::to_f32(period);
                let value = to_sample((phase * std::f32::consts::TAU).sin() * amplitude);
                [value, value]
            })
            .collect()
    }

    fn ramp(start: i16, frames: usize) -> Vec<i16> {
        (0..frames)
            .flat_map(|frame_index| {
                let value = start.saturating_add(crate::numeric::to_i16(frame_index));
                [value, value]
            })
            .collect()
    }

    fn quiet(frames: usize) -> Vec<i16> {
        (0..frames * CHANNELS)
            .map(|sample_index| if sample_index % 3 == 0 { 3 } else { 0 })
            .collect()
    }

    fn step(body: &Body, from: usize) -> (i32, usize) {
        let (first, next) = body.frame(from).expect("the frame is inside the clip");
        let (second, _) = body.frame(next).expect("the next frame is inside the clip");
        let jump = (0..CHANNELS)
            .map(|channel| (i32::from(first[channel]) - i32::from(second[channel])).abs())
            .max()
            .unwrap_or(0);
        (jump, next)
    }

    fn worst_step(body: &Body) -> i32 {
        (0..body.frames())
            .map(|frame_index| step(body, frame_index).0)
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn volume_curve_is_square_law_and_clamped() {
        assert!(gain(0).abs() < f32::EPSILON);
        assert!((gain(25) - 0.0625).abs() < 1e-6);
        assert!((gain(50) - 0.25).abs() < 1e-6);
        assert!((gain(100) - 1.0).abs() < f32::EPSILON);
        assert!((gain(250) - 1.0).abs() < f32::EPSILON);
        assert!(gain(24) < gain(25));
    }

    #[test]
    fn leading_and_trailing_digital_silence_is_trimmed() {
        let body = tone(48_000, 480, 8000.0);
        let mut raw = quiet(2_000);
        raw.extend_from_slice(&body);
        raw.extend(quiet(3_000));
        let clip = Clip::new(&raw).expect("a one second tone should make a clip");
        let body = clip.read();
        assert!(is_loud(&body.at(0)));
        assert!(is_loud(&body.at(body.frames() - 1)));
        assert!(body.frames() <= 48_000);
        assert!(body.frames() >= 48_000 - 2 * 480);
        assert!((body.secs() - 1.0).abs() < 0.03);
        drop(body);
    }

    #[test]
    fn leading_silence_is_trimmed_from_the_first_chunk_before_it_plays() {
        let clip = Clip::default();
        clip.append(&quiet(1_000));
        assert!(!clip.read().has_audio());
        let mut first = quiet(500);
        first.extend(tone(100, 50, 8000.0));
        clip.append(&first);
        let body = clip.read();
        assert_eq!(body.frames(), 99);
        assert!(is_loud(&body.frame(0).expect("audio arrived").0));
        drop(body);
    }

    #[test]
    fn explicit_timestamps_preserve_leading_and_trailing_silence() {
        let mut raw = quiet(1_000);
        raw.extend(tone(4_800, 480, 8000.0));
        raw.extend(quiet(1_000));
        let clip = Clip::default();
        clip.set_trim_start(false);
        clip.append(&raw);
        assert!(clip.finish_at(1_000, false, Playback::Loop));
        let body = clip.read();
        assert_eq!(body.frames(), 6_800);
        assert_eq!(body.loop_start(), 1_000);
    }

    #[test]
    fn an_abrupt_end_gets_a_short_crossfade_into_the_loop() {
        let natural = {
            let clean = Clip::new(&tone(48_000, 480, 12_000.0)).expect("a clean tone makes a clip");
            worst_step(&clean.read())
        };
        let clip = Clip::new(&tone(48_000 + 137, 480, 12_000.0)).expect("a cut tone makes a clip");
        let body = clip.read();
        assert_eq!(body.loop_start(), SEAM_FRAMES);
        let last = body.frames() - 1;
        let (jump, next) = step(&body, last);
        assert_eq!(next, SEAM_FRAMES);
        assert!(jump <= natural + 2);
        let worst = worst_step(&body);
        drop(body);
        assert!(
            worst <= natural * 2,
            "worst step {worst} vs natural {natural}"
        );
    }

    #[test]
    fn loop_start_greater_than_start_crossfades_at_loop_base() {
        let natural = {
            let clean = Clip::new(&tone(48_000, 480, 12_000.0)).expect("a clean tone makes a clip");
            worst_step(&clean.read())
        };
        let clip = Clip::default();
        clip.set_trim_start(false);
        clip.append(&tone(48_000 + 137, 480, 12_000.0));
        let base = 12_000;
        assert!(clip.finish_at(base, false, Playback::Loop));
        let body = clip.read();
        assert_eq!(body.loop_start(), base + SEAM_FRAMES);
        let last = body.frames() - 1;
        let (jump, next) = step(&body, last);
        drop(body);
        assert_eq!(next, base + SEAM_FRAMES);
        assert!(jump <= natural + 2);
    }

    #[test]
    fn splicer_linearizes_b_then_a_and_crossfades_seam() {
        let full = tone(48_000, 480, 12_000.0);
        let split = 18_000;
        let head_part = &full[..split * CHANNELS];
        let tail_part = &full[split * CHANNELS..];
        let clip = Clip::default();
        let mut notified = 0usize;
        let mut splicer = ClipSplicer::new(&clip, false, MIN_FRAMES, || notified += 1);
        splicer.push(tail_part);
        splicer.begin_splice();
        splicer.push(head_part);
        assert_eq!(
            splicer.finish(0, false, Playback::Loop),
            SpliceOutcome::Done
        );
        assert_eq!(notified, 1);
        let body = clip.read();
        assert_eq!(body.frames(), 48_000 - SEAM_FRAMES);
        assert_eq!(body.loop_start(), 0);
        assert_eq!(body.at(0), [tail_part[0], tail_part[1]]);
        assert_eq!(body.frame(body.frames() - 1).map(|frame| frame.1), Some(0));
    }

    #[test]
    fn splicer_removes_skip_segment_and_preserves_continuity() {
        let ramp_samples = ramp(100, 4_000);
        let post = ramp(5_000, 4_000);
        let clip = Clip::default();
        let mut splicer = ClipSplicer::new(&clip, false, 0, || {});
        for chunk in ramp_samples.chunks(512 * CHANNELS) {
            splicer.push(chunk);
        }
        splicer.begin_splice();
        for chunk in post.chunks(512 * CHANNELS) {
            splicer.push(chunk);
        }
        assert_eq!(
            splicer.finish(4_000, false, Playback::Loop),
            SpliceOutcome::Done
        );
        let body = clip.read();
        assert_eq!(body.frames(), 8_000 - SEAM_FRAMES);
        assert_eq!(body.at(0), [100, 100]);
        assert_eq!(
            body.at(4_000 - SEAM_FRAMES - 1),
            [crate::numeric::to_i16(4_000 - SEAM_FRAMES) + 99; 2]
        );
        let post_start = 4_000;
        let seam_i16 = crate::numeric::to_i16(SEAM_FRAMES);
        assert_eq!(body.at(post_start), [5_000 + seam_i16, 5_000 + seam_i16]);
        let splice_end = body.at(4_000 - 1);
        drop(body);
        assert!((splice_end[0] - (5_000 + seam_i16 - 1)).abs() <= 1);
    }

    #[test]
    fn splicer_reports_too_short_without_touching_clip() {
        let clip = Clip::default();
        let mut notified = 0usize;
        let mut splicer = ClipSplicer::new(&clip, false, MIN_FRAMES, || notified += 1);
        splicer.push(&tone(100, 50, 8000.0));
        assert_eq!(
            splicer.finish(0, false, Playback::Loop),
            SpliceOutcome::TooShort
        );
        assert_eq!(notified, 0);
        assert_eq!(clip.read().frames(), 0);
        assert_eq!(clip.read().fill(), Fill::Growing);
    }

    #[test]
    fn a_track_that_already_loops_cleanly_is_left_alone() {
        let clip = Clip::new(&tone(48_000, 480, 12_000.0)).expect("a clean tone makes a clip");
        let body = clip.read();
        assert_eq!(body.loop_start(), 0);
        assert_eq!(body.frame(body.frames() - 1).map(|frame| frame.1), Some(0));
    }

    #[test]
    fn silence_or_a_blip_is_not_a_clip() {
        assert!(Clip::new(&quiet(48_000)).is_none());
        assert!(Clip::new(&tone(100, 50, 8000.0)).is_none());
        assert!(Clip::new(&[]).is_none());
        let failed = Clip::default();
        failed.append(&tone(100, 50, 8000.0));
        assert!(!failed.finish());
        assert_eq!(failed.read().fill(), Fill::Failed);
        assert!(!failed.read().has_audio());
        assert_eq!(failed.read().frame(0), None);
    }

    #[test]
    fn a_growing_clip_stalls_at_its_end_and_loops_only_once_finished() {
        let clip = Clip::default();
        clip.append(&tone(CHUNK_FRAMES + 10, 480, 8000.0));
        let body = clip.read();
        let last = body.frames() - 1;
        assert_eq!(body.frame(last).map(|frame| frame.1), Some(last + 1));
        assert_eq!(body.frame(last + 1), None);
        drop(body);
        clip.append(&tone(5, 480, 8000.0));
        assert!(clip.read().frame(last + 1).is_some());
        assert!(clip.finish());
        let body = clip.read();
        let end = body.frames() - 1;
        assert_eq!(
            body.frame(end).map(|frame| frame.1),
            Some(body.loop_start())
        );
        assert_eq!(
            body.frame(end + 50).map(|frame| frame.1),
            body.frame(body.loop_start()).map(|frame| frame.1)
        );
    }

    #[test]
    fn a_reader_plays_the_buffer_while_the_decoder_appends() {
        let clip = Arc::new(Clip::default());
        let source = tone(5 * CHUNK_FRAMES, 480, 8000.0)[CHANNELS..].to_vec();
        let total = source.len() / CHANNELS;
        let writer = {
            let clip = Arc::clone(&clip);
            let source = source.clone();
            std::thread::spawn(move || {
                for block in source.chunks(1024 * CHANNELS) {
                    clip.append(block);
                }
                clip.finish()
            })
        };
        let deadline = Instant::now() + Duration::from_mins(1);
        let (mut position, mut heard) = (0, 0);
        while heard < total {
            assert!(
                Instant::now() < deadline,
                "reader stalled at frame {position}"
            );
            let body = clip.read();
            if let Some((samples, next)) = body.frame(position) {
                assert_eq!(
                    samples[..],
                    source[position * CHANNELS..(position + 1) * CHANNELS]
                );
                assert!(body.fill() == Fill::Done || next == position + 1);
                position = next;
                heard += 1;
            } else {
                assert_eq!(body.fill(), Fill::Growing);
                drop(body);
                std::thread::yield_now();
            }
        }
        assert!(writer.join().expect("the writer thread doesn't panic"));
        let body = clip.read();
        assert_eq!(body.frames(), total);
        assert_eq!(body.frame(total - 1).map(|frame| frame.1), Some(0));
        assert_eq!(position % total, 0);
    }

    #[test]
    fn one_shot_clip_skips_seam_and_stops_at_end_without_wrapping() {
        let source = tone(48_000 + 137, 480, 12_000.0);
        let total = source.len() / CHANNELS;
        let clip = Clip::default();
        clip.set_trim_start(false);
        clip.append(&source);
        assert!(clip.finish_at(0, false, Playback::OneShot));
        let body = clip.read();
        assert!(!body.is_looping());
        assert_eq!(body.frames(), total);
        assert_eq!(body.loop_start(), 0);
        assert_eq!(
            body.at(total - 1),
            [
                source[(total - 1) * CHANNELS],
                source[(total - 1) * CHANNELS + 1]
            ]
        );
        assert_eq!(body.frame(total - 1).map(|frame| frame.1), Some(total));
        assert_eq!(body.frame(total), None);
        assert_eq!(body.frame(total + 100), None);
    }
}
