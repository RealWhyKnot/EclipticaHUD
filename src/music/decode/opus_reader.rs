use super::super::pcm::{CHANNELS, RATE_HZ};
use super::super::tracks::CacheWindow;
use super::plan::ms_to_frames;
use super::{DecodeError, RangeStatus};
use opus_pure::{MAX_PACKET_SAMPLES, OggOpusReader, OggPacket, OpusDecoder, Trim};
use std::fs::File;
use std::io::{BufReader, Read};
use std::ops::ControlFlow;
use std::path::Path;

pub(crate) const TAG_ORIGIN_MS: &str = "EHUD_ORIGIN_MS";
pub(crate) const TAG_END_MS: &str = "EHUD_END_MS";
const MAX_FRAMES: usize = 15 * 60 * 48_000;
const OPUS_RATE_I32: i32 = 48_000;

pub(crate) fn is_opus_file(path: &Path) -> bool {
    let mut head = [0u8; 64];
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let Ok(read) = file.read(&mut head) else {
        return false;
    };
    read >= 36
        && &head[..4] == b"OggS"
        && head[..read].windows(8).any(|window| window == b"OpusHead")
}

pub(crate) fn opus_cache_window(path: &Path) -> Option<CacheWindow> {
    if !is_opus_file(path) {
        return None;
    }
    let file = File::open(path).ok()?;
    let reader = OggOpusReader::new(BufReader::new(file)).ok()?;
    Some(window_from_reader(&reader))
}

fn window_from_reader<Reader: Read>(reader: &OggOpusReader<Reader>) -> CacheWindow {
    let tags = reader.tags();
    let start_ms = tags
        .get(TAG_ORIGIN_MS)
        .and_then(|text| text.parse::<u32>().ok())
        .unwrap_or(0);
    let end_ms = tags
        .get(TAG_END_MS)
        .and_then(|text| text.parse::<u32>().ok())
        .unwrap_or(0);
    CacheWindow { start_ms, end_ms }
}

pub(super) struct OpusSource {
    reader: OggOpusReader<BufReader<File>>,
    decoder: OpusDecoder,
    trim: Trim,
    channels: usize,
    origin_frames: usize,
    current_frame: usize,
    is_exhausted: bool,
}

impl OpusSource {
    pub(super) fn open(path: &Path, needed: CacheWindow) -> Result<OpusSource, DecodeError> {
        let file = File::open(path).map_err(|error| DecodeError::Opus(error.to_string()))?;
        let reader = OggOpusReader::new(BufReader::new(file))
            .map_err(|error| DecodeError::Opus(error.to_string()))?;
        let channels = usize::from(reader.head().channel_count);
        if !(1..=2).contains(&channels) {
            return Err(DecodeError::Unsupported {
                rate_hz: RATE_HZ,
                channels: u32::from(reader.head().channel_count),
            });
        }
        let window = window_from_reader(&reader);
        if !window.covers(needed) {
            return Err(DecodeError::StaleTrim);
        }
        let decoder = reader
            .head()
            .decoder(OPUS_RATE_I32)
            .map_err(|error| DecodeError::Opus(error.to_string()))?;
        let trim = Trim::new(reader.head(), OPUS_RATE_I32, channels)
            .map_err(|error| DecodeError::Opus(error.to_string()))?;
        let origin_frames = ms_to_frames(window.start_ms);
        Ok(OpusSource {
            reader,
            decoder,
            trim,
            channels,
            origin_frames,
            current_frame: origin_frames,
            is_exhausted: false,
        })
    }

    pub(super) fn origin_ms(&self) -> u32 {
        super::plan::frames_to_ms(self.origin_frames)
    }

    fn rewind(&mut self) -> Result<(), DecodeError> {
        self.reader
            .rewind()
            .map_err(|error| DecodeError::Opus(error.to_string()))?;
        self.decoder = self
            .reader
            .head()
            .decoder(OPUS_RATE_I32)
            .map_err(|error| DecodeError::Opus(error.to_string()))?;
        self.trim = Trim::new(self.reader.head(), OPUS_RATE_I32, self.channels)
            .map_err(|error| DecodeError::Opus(error.to_string()))?;
        self.current_frame = self.origin_frames;
        self.is_exhausted = false;
        Ok(())
    }

    pub(super) fn read_range(
        &mut self,
        start_frame: usize,
        end_frame: Option<usize>,
        mut sink: impl FnMut(&[i16]) -> ControlFlow<()>,
    ) -> Result<(RangeStatus, usize), DecodeError> {
        if start_frame < self.current_frame || self.is_exhausted {
            self.rewind()?;
        }
        let mut packet = OggPacket::default();
        let mut decoded = vec![0i16; MAX_PACKET_SAMPLES * self.channels];
        let mut stereo = Vec::new();
        let mut emitted = 0usize;
        loop {
            let has_packet = self
                .reader
                .read_packet_into(&mut packet)
                .map_err(|error| DecodeError::Opus(error.to_string()))?;
            if !has_packet {
                self.is_exhausted = true;
                return Ok((RangeStatus::Done, emitted));
            }
            let sample_frames = self
                .decoder
                .decode_s16(&packet.data, MAX_PACKET_SAMPLES, &mut decoded)
                .map_err(|error| DecodeError::Opus(error.to_string()))?;
            let range = self.trim.keep_range(&packet, sample_frames * self.channels);
            let kept_frames = range.len() / self.channels;
            if kept_frames == 0 {
                continue;
            }
            let frame_start = self.current_frame;
            let frame_end = frame_start.saturating_add(kept_frames);
            self.current_frame = frame_end;

            let slice_start = start_frame.saturating_sub(frame_start).min(kept_frames);
            let slice_end = end_frame.map_or(kept_frames, |limit| {
                limit.saturating_sub(frame_start).min(kept_frames)
            });
            if slice_end > slice_start {
                let raw = &decoded[range.start + slice_start * self.channels
                    ..range.start + slice_end * self.channels];
                let out_slice = if self.channels == 1 {
                    stereo.clear();
                    stereo.reserve(raw.len() * CHANNELS);
                    for &sample in raw {
                        stereo.push(sample);
                        stereo.push(sample);
                    }
                    stereo.as_slice()
                } else {
                    raw
                };
                emitted += slice_end - slice_start;
                if sink(out_slice).is_break() {
                    return Ok((RangeStatus::Cancelled, emitted));
                }
            }
            if end_frame.is_some_and(|limit| frame_end >= limit) {
                return Ok((RangeStatus::Done, emitted));
            }
            if emitted > MAX_FRAMES {
                return Err(DecodeError::TooLong);
            }
        }
    }
}
