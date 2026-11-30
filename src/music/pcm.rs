use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

pub(crate) const RATE_HZ: u32 = 48_000;
pub(crate) const CHANNELS: usize = 2;
pub(crate) const DEFAULT_VOLUME: u8 = 25;
const SILENCE: i16 = 8;
const SEAM_FRAMES: usize = 576;
const SEAM_JUMP: i32 = 600;
const MIN_FRAMES: usize = 4 * SEAM_FRAMES;
const CHUNK_FRAMES: usize = 48_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Fill {
    #[default]
    Growing,
    Done,
    Failed,
}

#[derive(Default)]
pub(crate) struct Body {
    chunks: Vec<Box<[i16]>>,
    frames: usize,
    loop_start: usize,
    fill: Fill,
}

impl Body {
    #[cfg(test)]
    pub(crate) fn frames(&self) -> usize {
        self.frames
    }

    pub(crate) fn secs(&self) -> f32 {
        crate::num::to_f32(self.frames) / crate::num::to_f32(RATE_HZ)
    }

    pub(crate) fn loop_start(&self) -> usize {
        self.loop_start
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
        } else if self.fill == Fill::Done {
            self.loop_start
        } else {
            return None;
        };
        let next = if self.fill == Fill::Done && at + 1 >= self.frames {
            self.loop_start
        } else {
            at + 1
        };
        Some((self.at(at), next))
    }

    fn at(&self, index: usize) -> [i16; CHANNELS] {
        let offset = index % CHUNK_FRAMES * CHANNELS;
        let chunk = &self.chunks[index / CHUNK_FRAMES];
        std::array::from_fn(|c| chunk[offset + c])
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

    pub(crate) fn append(&self, samples: &[i16]) {
        let frames = samples.as_chunks::<CHANNELS>().0;
        let mut body = self.write();
        if body.fill != Fill::Growing {
            return;
        }
        let start = if body.frames == 0 {
            frames.iter().position(|f| loud(f)).unwrap_or(frames.len())
        } else {
            0
        };
        for frame in &frames[start..] {
            body.push(*frame);
        }
    }

    pub(crate) fn finish(&self) -> bool {
        let mut body = self.write();
        if body.fill != Fill::Growing {
            return body.fill == Fill::Done;
        }
        let end = (0..body.frames)
            .rev()
            .find(|&i| loud(&body.at(i)))
            .map_or(0, |i| i + 1);
        if end < MIN_FRAMES {
            *body = Body {
                fill: Fill::Failed,
                ..Body::default()
            };
            return false;
        }
        body.frames = end;
        body.chunks.truncate(end.div_ceil(CHUNK_FRAMES));
        body.loop_start = seam(&mut body);
        body.fill = Fill::Done;
        true
    }

    pub(crate) fn fail(&self) {
        *self.write() = Body {
            fill: Fill::Failed,
            ..Body::default()
        };
    }
}

fn loud(frame: &[i16]) -> bool {
    frame
        .iter()
        .any(|s| s.unsigned_abs() > SILENCE.unsigned_abs())
}

fn seam(body: &mut Body) -> usize {
    let (first, last) = (body.at(0), body.at(body.frames - 1));
    let jump = first
        .iter()
        .zip(last)
        .map(|(head, tail)| (i32::from(tail) - i32::from(*head)).abs())
        .max()
        .unwrap_or(0);
    if jump <= SEAM_JUMP {
        return 0;
    }
    let tail = body.frames - SEAM_FRAMES;
    for i in 0..SEAM_FRAMES {
        let weight = crate::num::to_f32(i + 1) / crate::num::to_f32(SEAM_FRAMES);
        let (old, head) = (body.at(tail + i), body.at(i));
        let mixed = std::array::from_fn(|c| {
            let from = f32::from(old[c]);
            to_sample(from + (f32::from(head[c]) - from) * weight)
        });
        body.set(tail + i, mixed);
    }
    SEAM_FRAMES
}

pub(crate) fn to_sample(value: f32) -> i16 {
    crate::num::to_i16(value.round())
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

    fn tone(frames: usize, period: usize, amp: f32) -> Vec<i16> {
        (0..frames)
            .flat_map(|i| {
                let phase = crate::num::to_f32(i % period) / crate::num::to_f32(period);
                let value = to_sample((phase * std::f32::consts::TAU).sin() * amp);
                [value, value]
            })
            .collect()
    }

    fn quiet(frames: usize) -> Vec<i16> {
        (0..frames * CHANNELS)
            .map(|i| if i % 3 == 0 { 3 } else { 0 })
            .collect()
    }

    fn step(body: &Body, from: usize) -> (i32, usize) {
        let (a, next) = body.frame(from).expect("the frame is inside the clip");
        let (b, _) = body.frame(next).expect("the next frame is inside the clip");
        let jump = (0..CHANNELS)
            .map(|c| (i32::from(a[c]) - i32::from(b[c])).abs())
            .max()
            .unwrap_or(0);
        (jump, next)
    }

    fn worst_step(body: &Body) -> i32 {
        (0..body.frames())
            .map(|i| step(body, i).0)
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
        assert!(loud(&body.at(0)));
        assert!(loud(&body.at(body.frames() - 1)));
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
        assert!(loud(&body.frame(0).expect("audio arrived").0));
        drop(body);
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
    fn a_track_that_already_loops_cleanly_is_left_alone() {
        let clip = Clip::new(&tone(48_000, 480, 12_000.0)).expect("a clean tone makes a clip");
        let body = clip.read();
        assert_eq!(body.loop_start(), 0);
        assert_eq!(body.frame(body.frames() - 1).map(|f| f.1), Some(0));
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
        assert_eq!(body.frame(last).map(|f| f.1), Some(last + 1));
        assert_eq!(body.frame(last + 1), None);
        drop(body);
        clip.append(&tone(5, 480, 8000.0));
        assert!(clip.read().frame(last + 1).is_some());
        assert!(clip.finish());
        let body = clip.read();
        let end = body.frames() - 1;
        assert_eq!(body.frame(end).map(|f| f.1), Some(body.loop_start()));
        assert_eq!(
            body.frame(end + 50).map(|f| f.1),
            body.frame(body.loop_start()).map(|f| f.1)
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
        let (mut pos, mut heard) = (0, 0);
        while heard < total {
            assert!(Instant::now() < deadline, "reader stalled at frame {pos}");
            let body = clip.read();
            if let Some((samples, next)) = body.frame(pos) {
                assert_eq!(samples[..], source[pos * CHANNELS..(pos + 1) * CHANNELS]);
                assert!(body.fill() == Fill::Done || next == pos + 1);
                pos = next;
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
        assert_eq!(body.frame(total - 1).map(|f| f.1), Some(0));
        assert_eq!(pos % total, 0);
    }
}
