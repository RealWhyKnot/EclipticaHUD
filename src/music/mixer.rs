use super::pcm::{CHANNELS, Clip, Fill, to_sample};
use super::tracks::Track;
use std::sync::Arc;

const MAX_VOICES: usize = 3;
const GAIN_STEP: f32 = 1.0 / 2400.0;

struct Voice {
    track: Track,
    clip: Arc<Clip>,
    position: usize,
    level: f32,
    step: f32,
    is_failed: bool,
    is_finished: bool,
}

impl Voice {
    fn ramp(&mut self, is_rising: bool, fade_ms: u32) {
        let frames =
            crate::numeric::to_f32(u64::from(fade_ms) * u64::from(super::pcm::RATE_HZ) / 1000)
                .max(1.0);
        self.step = if is_rising {
            1.0 / frames
        } else {
            -1.0 / frames
        };
    }

    fn is_done(&self) -> bool {
        self.is_failed || self.is_finished || (self.step < 0.0 && self.level <= 0.0)
    }

    fn render(&mut self, mix: &mut [f32]) -> bool {
        let body = self.clip.read();
        if body.fill() == Fill::Failed {
            self.is_failed = true;
            return false;
        }
        let mut has_played = false;
        for slot in mix.as_chunks_mut::<CHANNELS>().0 {
            let Some((samples, next)) = body.frame(self.position) else {
                break;
            };
            self.level = (self.level + self.step).clamp(0.0, 1.0);
            let amplitude = (self.level * std::f32::consts::FRAC_PI_2).sin();
            for (value, sample) in slot.iter_mut().zip(samples) {
                *value += f32::from(sample) * amplitude;
            }
            self.position = next;
            has_played = true;
        }
        if !body.is_looping() && body.fill() == Fill::Done && self.position >= body.frames() {
            self.is_finished = true;
        }
        drop(body);
        has_played
    }
}

#[derive(Default)]
pub(crate) struct Mixer {
    voices: Vec<Voice>,
    gain: f32,
    gain_now: f32,
    mix: Vec<f32>,
    has_played: bool,
}

impl Mixer {
    pub(crate) fn set_gain(&mut self, gain: f32) {
        self.gain = gain.clamp(0.0, 1.0);
    }

    pub(crate) fn resume(&mut self, track: Track, fade_ms: u32) -> bool {
        if !self.has(track) {
            return false;
        }
        for voice in &mut self.voices {
            voice.ramp(voice.track == track, fade_ms);
        }
        true
    }

    fn has(&self, track: Track) -> bool {
        self.voices.iter().any(|voice| voice.track == track)
    }

    pub(crate) fn is_active(&self, track: Track) -> bool {
        self.voices.iter().any(|voice| {
            voice.track == track && voice.step > 0.0 && !voice.is_failed && !voice.is_finished
        })
    }

    pub(crate) fn play(&mut self, track: Track, clip: Arc<Clip>, fade_ms: u32) {
        if self.resume(track, fade_ms) {
            return;
        }
        self.fade_all(fade_ms);
        if self.voices.len() >= MAX_VOICES
            && let Some(quietest) = self
                .voices
                .iter()
                .enumerate()
                .min_by(|left, right| left.1.level.total_cmp(&right.1.level))
                .map(|(index, _)| index)
        {
            self.voices.swap_remove(quietest);
        }
        let mut voice = Voice {
            track,
            clip,
            position: 0,
            level: 0.0,
            step: 0.0,
            is_failed: false,
            is_finished: false,
        };
        voice.ramp(true, fade_ms);
        self.voices.push(voice);
    }

    pub(crate) fn fade_all(&mut self, fade_ms: u32) {
        for voice in &mut self.voices {
            voice.ramp(false, fade_ms);
        }
    }

    pub(crate) fn drop_fading(&mut self) {
        self.voices
            .retain(|voice| voice.step > 0.0 && !voice.is_failed && !voice.is_finished);
    }

    pub(crate) fn is_silent(&self) -> bool {
        self.voices.is_empty()
    }

    pub(crate) fn take_played(&mut self) -> bool {
        std::mem::take(&mut self.has_played)
    }

    #[cfg(test)]
    pub(crate) fn playing(&self) -> Option<Track> {
        self.voices
            .iter()
            .find(|voice| voice.step > 0.0)
            .map(|voice| voice.track)
    }

    pub(crate) fn render(&mut self, out: &mut [i16]) -> Option<Track> {
        self.mix.clear();
        self.mix.resize(out.len(), 0.0);
        let mut finished = None;
        for voice in &mut self.voices {
            self.has_played |= voice.render(&mut self.mix);
            if (voice.is_finished || voice.is_failed) && voice.step >= 0.0 {
                finished = Some(voice.track);
            }
        }
        let mixed = self.mix.as_chunks::<CHANNELS>().0;
        for (frame, values) in out.as_chunks_mut::<CHANNELS>().0.iter_mut().zip(mixed) {
            self.gain_now += (self.gain - self.gain_now).clamp(-GAIN_STEP, GAIN_STEP);
            for (slot, value) in frame.iter_mut().zip(values) {
                *slot = to_sample(value * self.gain_now);
            }
        }
        self.voices.retain(|voice| !voice.is_done());
        finished
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_track(id: &'static str) -> Track {
        Track::from(id)
    }

    fn ramp(frames: usize) -> Vec<i16> {
        (0..frames)
            .flat_map(|frame_index| {
                let value = crate::numeric::to_i16(1000 + (frame_index % 7000));
                [value, value]
            })
            .collect()
    }

    fn ramp_clip(frames: usize) -> Arc<Clip> {
        Arc::new(Clip::new(&ramp(frames)).expect("a loud ramp should make a clip"))
    }

    fn rendered(mixer: &mut Mixer, frames: usize) -> Vec<i16> {
        let mut out = vec![0i16; frames * CHANNELS];
        mixer.render(&mut out);
        out
    }

    fn full_volume() -> Mixer {
        let mut mixer = Mixer::default();
        mixer.set_gain(1.0);
        mixer.gain_now = 1.0;
        mixer
    }

    #[test]
    fn full_volume_plays_the_clip_and_loops_sample_accurate() {
        let clip = ramp_clip(5000);
        let mut mixer = full_volume();
        mixer.play(test_track("a"), Arc::clone(&clip), 0);
        let body = clip.read();
        let out = rendered(&mut mixer, body.frames() * 2 + 10);
        let mut position = 0;
        for frame in out.as_chunks::<CHANNELS>().0 {
            let (samples, next) = body
                .frame(position)
                .expect("a finished clip always has a frame");
            assert_eq!(*frame, samples);
            position = next;
        }
        drop(body);
        assert!(mixer.take_played());
        assert!(!mixer.take_played());
    }

    #[test]
    fn a_voice_waits_for_a_growing_clip_and_loops_only_after_it_finishes() {
        let source = ramp(6000);
        let clip = Arc::new(Clip::default());
        clip.append(&source[..2000 * CHANNELS]);
        let mut mixer = full_volume();
        mixer.play(test_track("a"), Arc::clone(&clip), 0);
        let first = rendered(&mut mixer, 3000);
        assert_eq!(first[..2000 * CHANNELS], source[..2000 * CHANNELS]);
        assert!(first[2000 * CHANNELS..].iter().all(|sample| *sample == 0));
        assert!(mixer.take_played());
        assert!(rendered(&mut mixer, 100).iter().all(|sample| *sample == 0));
        assert!(!mixer.take_played());
        clip.append(&source[2000 * CHANNELS..]);
        let rest = rendered(&mut mixer, 4000);
        assert_eq!(rest[..], source[2000 * CHANNELS..]);
        assert!(rendered(&mut mixer, 10).iter().all(|sample| *sample == 0));
        assert!(clip.finish());
        let start = clip.read().loop_start() * CHANNELS;
        let wrapped = rendered(&mut mixer, 10);
        assert_eq!(wrapped[..], source[start..start + 10 * CHANNELS]);
    }

    #[test]
    fn a_clip_that_fails_while_playing_drops_its_voice() {
        let clip = Arc::new(Clip::default());
        clip.append(&ramp(3000));
        let mut mixer = full_volume();
        mixer.play(test_track("a"), Arc::clone(&clip), 0);
        rendered(&mut mixer, 100);
        clip.fail();
        rendered(&mut mixer, 100);
        assert!(mixer.is_silent());
    }

    #[test]
    fn without_a_device_fading_voices_are_dropped_and_rising_ones_kept() {
        let mut mixer = Mixer::default();
        mixer.play(test_track("a"), ramp_clip(48_000), 1000);
        mixer.play(test_track("b"), ramp_clip(48_000), 1000);
        mixer.drop_fading();
        assert_eq!(mixer.playing(), Some(test_track("b")));
        assert_eq!(mixer.voices.len(), 1);
        mixer.fade_all(1000);
        mixer.drop_fading();
        assert!(mixer.is_silent());
    }

    #[test]
    fn fade_in_rises_to_full_level_and_fade_out_removes_the_voice() {
        let clip = ramp_clip(48_000);
        let mut mixer = full_volume();
        mixer.play(test_track("a"), clip, 10);
        let out = rendered(&mut mixer, 480);
        assert!(out[0].unsigned_abs() < out[out.len() - 1].unsigned_abs());
        assert!((mixer.voices[0].level - 1.0).abs() < f32::EPSILON);
        mixer.fade_all(10);
        rendered(&mut mixer, 481);
        assert!(mixer.is_silent());
    }

    #[test]
    fn a_new_track_while_fading_crossfades_and_coming_back_resumes() {
        let mut mixer = Mixer::default();
        mixer.set_gain(1.0);
        mixer.play(test_track("a"), ramp_clip(48_000), 0);
        rendered(&mut mixer, 10);
        mixer.fade_all(1000);
        rendered(&mut mixer, 4800);
        mixer.play(test_track("b"), ramp_clip(48_000), 1000);
        assert_eq!(mixer.voices.len(), 2);
        assert_eq!(mixer.playing(), Some(test_track("b")));
        assert!(mixer.resume(test_track("a"), 1000));
        assert_eq!(mixer.playing(), Some(test_track("a")));
        let before = mixer.voices[0].level;
        rendered(&mut mixer, 480);
        assert!(mixer.voices[0].level > before);
        assert!(!mixer.resume(test_track("c"), 1000));
    }

    #[test]
    fn same_id_with_different_timestamps_crossfades_instead_of_resuming() {
        let phase_one = Track::looped("_ysPpT7-f4o", 6_920, 6_920, 234_590);
        let phase_two = Track::looped("_ysPpT7-f4o", 254_500, 234_590, 411_530);
        let mut mixer = Mixer::default();
        mixer.set_gain(1.0);
        mixer.play(phase_one, ramp_clip(48_000), 1000);
        rendered(&mut mixer, 24_000);
        assert!(!mixer.resume(phase_two, 1000));
        mixer.play(phase_two, ramp_clip(48_000), 1000);
        assert_eq!(mixer.voices.len(), 2);
        assert_eq!(mixer.playing(), Some(phase_two));
    }

    #[test]
    fn voices_are_capped_and_the_quietest_is_dropped() {
        let mut mixer = Mixer::default();
        for (id, frames) in [("a", 48_000), ("b", 24_000), ("c", 100), ("d", 10)] {
            mixer.play(test_track(id), ramp_clip(48_000), 1000);
            rendered(&mut mixer, frames);
        }
        let playing: Vec<Track> = mixer.voices.iter().map(|voice| voice.track).collect();
        assert_eq!(mixer.voices.len(), MAX_VOICES);
        assert!(!playing.contains(&test_track("c")), "{playing:?}");
        assert_eq!(mixer.playing(), Some(test_track("d")));
    }

    #[test]
    fn volume_changes_glide_instead_of_jumping() {
        let mut mixer = Mixer::default();
        mixer.set_gain(1.0);
        mixer.gain_now = 0.0;
        mixer.play(test_track("a"), ramp_clip(48_000), 0);
        rendered(&mut mixer, 100);
        assert!(mixer.gain_now < 0.05);
        rendered(&mut mixer, 2400);
        assert!((mixer.gain_now - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn one_shot_voice_completes_once_and_does_not_report_when_fading_out() {
        let one_shot = Track::one_shot("6lCwwTUl2d0", 0, 1_000);
        let clip = Arc::new(Clip::default());
        clip.set_trim_start(false);
        clip.append(&ramp(5_000));
        assert!(clip.finish_at(0, false, super::super::pcm::Playback::OneShot));

        let mut mixer = full_volume();
        mixer.play(one_shot, Arc::clone(&clip), 0);
        let mut first = vec![0i16; 3_000 * CHANNELS];
        assert_eq!(mixer.render(&mut first), None);
        assert!(!mixer.is_silent());

        let mut rest = vec![0i16; 3_000 * CHANNELS];
        assert_eq!(mixer.render(&mut rest), Some(one_shot));
        assert!(mixer.is_silent());

        mixer.play(one_shot, clip, 0);
        mixer.fade_all(1000);
        let mut faded = vec![0i16; 6_000 * CHANNELS];
        assert_eq!(mixer.render(&mut faded), None);
        assert!(mixer.is_silent());
    }

    #[test]
    fn active_voice_failing_during_play_reports_track_and_fading_voice_does_not() {
        let active_track = Track::one_shot("6lCwwTUl2d0", 0, 1_000);
        let active_clip = Arc::new(Clip::default());
        active_clip.append(&ramp(3_000));
        let mut mixer = full_volume();
        mixer.play(active_track, Arc::clone(&active_clip), 0);
        let mut out = vec![0i16; 100 * CHANNELS];
        assert_eq!(mixer.render(&mut out), None);
        active_clip.fail();
        assert_eq!(mixer.render(&mut out), Some(active_track));
        assert!(mixer.is_silent());

        let fading_clip = Arc::new(Clip::default());
        fading_clip.append(&ramp(3_000));
        mixer.play(active_track, Arc::clone(&fading_clip), 0);
        assert!(mixer.is_active(active_track));
        assert_eq!(mixer.render(&mut out), None);
        mixer.fade_all(1000);
        assert!(!mixer.is_active(active_track));
        fading_clip.fail();
        assert_eq!(mixer.render(&mut out), None);
        assert!(mixer.is_silent());
    }
}
