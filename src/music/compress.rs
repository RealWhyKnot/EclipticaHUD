use super::decode::{DecodeError, TAG_END_MS, TAG_ORIGIN_MS, decode_m4a_window, opus_cache_window};
use super::fetch::{Cancel, cached_opus, with_cache_lock};
use super::pcm::{CHANNELS, MIN_FRAMES, RATE_HZ};
use super::tracks::{CacheWindow, VideoId, cache_window};
use opus_pure::{
    Application, MAX_PACKET_BYTES, OggOpusWriter, OpusEncoder, OpusHead, OpusTags, RateControl,
    Signal,
};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const OPUS_RATE_I32: i32 = 48_000;
const FRAME_SIZE: usize = 2_880;
const BITRATE_BPS: i32 = 56_000;
const COMPLEXITY: i32 = 6;
const PAGE_TARGET_BYTES: usize = 16_384;
const YIELD_EVERY_PACKETS: u64 = 16;

static NEXT_ZIP: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub(crate) enum CompressError {
    Decode(DecodeError),
    Encode(String),
    Disk(std::io::Error),
    Silent,
    Cancelled,
}

impl std::fmt::Display for CompressError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CompressError::Decode(error) => write!(formatter, "decode failed ({error})"),
            CompressError::Encode(error) => write!(formatter, "opus encode failed ({error})"),
            CompressError::Disk(error) => write!(formatter, "disk write failed ({error})"),
            CompressError::Silent => write!(formatter, "audio window was too short or silent"),
            CompressError::Cancelled => write!(formatter, "compression was cancelled"),
        }
    }
}

pub(crate) fn lower_thread_priority() {
    #[cfg(not(test))]
    {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
        };
        // SAFETY: GetCurrentThread returns the valid pseudo-handle for the calling thread.
        unsafe {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
    }
}

struct OpusStreamWriter<Sink: Write> {
    encoder: OpusEncoder,
    writer: OggOpusWriter<Sink>,
    pre_skip: u64,
    pending: Vec<i16>,
    packet: Vec<u8>,
    total_frames: u64,
    packets_written: u64,
}

impl<Sink: Write> OpusStreamWriter<Sink> {
    fn new(sink: Sink, window: CacheWindow) -> Result<OpusStreamWriter<Sink>, CompressError> {
        let mut encoder = OpusEncoder::new(OPUS_RATE_I32, CHANNELS, Application::Audio)
            .map_err(|error| CompressError::Encode(error.to_string()))?;
        encoder.bitrate_bps = BITRATE_BPS;
        encoder.complexity = COMPLEXITY;
        encoder.rate_control = RateControl::Vbr;
        encoder.signal_type = Some(Signal::Music);
        let head = OpusHead::for_encoder(&encoder, RATE_HZ);
        let pre_skip = u64::from(head.pre_skip);
        let mut tags = OpusTags::new();
        tags.push(TAG_ORIGIN_MS, &window.start_ms.to_string())
            .map_err(|error| CompressError::Encode(error.to_string()))?;
        tags.push(TAG_END_MS, &window.end_ms.to_string())
            .map_err(|error| CompressError::Encode(error.to_string()))?;
        let mut writer = OggOpusWriter::with_tags(sink, head, tags)
            .map_err(|error| CompressError::Encode(error.to_string()))?;
        writer.set_page_target(PAGE_TARGET_BYTES);
        Ok(OpusStreamWriter {
            encoder,
            writer,
            pre_skip,
            pending: Vec::with_capacity(FRAME_SIZE * CHANNELS * 2),
            packet: vec![0u8; MAX_PACKET_BYTES],
            total_frames: 0,
            packets_written: 0,
        })
    }

    fn push(&mut self, samples: &[i16]) -> Result<(), CompressError> {
        let aligned = samples.len() - samples.len() % CHANNELS;
        if aligned == 0 {
            return Ok(());
        }
        self.pending.extend_from_slice(&samples[..aligned]);
        self.total_frames = self
            .total_frames
            .saturating_add(crate::numeric::to_u64(aligned / CHANNELS));
        let frame_samples = FRAME_SIZE * CHANNELS;
        let mut consumed = 0usize;
        while self.pending.len() - consumed >= frame_samples {
            let block = &self.pending[consumed..consumed + frame_samples];
            let bytes = self
                .encoder
                .encode_s16(block, FRAME_SIZE, &mut self.packet)
                .map_err(|error| CompressError::Encode(error.to_string()))?;
            self.writer
                .write_packet(&self.packet[..bytes])
                .map_err(|error| CompressError::Encode(error.to_string()))?;
            consumed += frame_samples;
            self.packets_written += 1;
            if self.packets_written.is_multiple_of(YIELD_EVERY_PACKETS) {
                std::thread::yield_now();
            }
        }
        if consumed > 0 {
            self.pending.drain(..consumed);
        }
        Ok(())
    }

    fn finish(mut self) -> Result<Sink, CompressError> {
        if self.total_frames < crate::numeric::to_u64(MIN_FRAMES) {
            return Err(CompressError::Silent);
        }
        let final_granule = self.pre_skip.saturating_add(self.total_frames);
        let frame_samples = FRAME_SIZE * CHANNELS;
        let frame_u64 = crate::numeric::to_u64(FRAME_SIZE);
        let total_packets = final_granule.div_ceil(frame_u64);
        let mut block = vec![0i16; frame_samples];
        while self.packets_written < total_packets {
            block.fill(0);
            let take = self.pending.len().min(frame_samples);
            if take > 0 {
                block[..take].copy_from_slice(&self.pending[..take]);
                self.pending.drain(..take);
            }
            let bytes = self
                .encoder
                .encode_s16(&block, FRAME_SIZE, &mut self.packet)
                .map_err(|error| CompressError::Encode(error.to_string()))?;
            self.packets_written += 1;
            if self.packets_written == total_packets {
                let current_granule = u64::try_from(self.writer.granule()).unwrap_or(0);
                let remaining = final_granule.saturating_sub(current_granule).max(1);
                let duration = u32::try_from(remaining).unwrap_or(u32::MAX);
                self.writer
                    .write_packet_with_duration(&self.packet[..bytes], duration)
                    .map_err(|error| CompressError::Encode(error.to_string()))?;
            } else {
                self.writer
                    .write_packet(&self.packet[..bytes])
                    .map_err(|error| CompressError::Encode(error.to_string()))?;
            }
        }
        self.writer
            .finish()
            .map_err(|error| CompressError::Encode(error.to_string()))
    }
}

#[cfg(test)]
pub(crate) fn encode_pcm_to_opus(
    samples: &[i16],
    window: CacheWindow,
    destination: &Path,
) -> Result<(), CompressError> {
    let file = File::create(destination).map_err(CompressError::Disk)?;
    let mut stream = OpusStreamWriter::new(BufWriter::new(file), window)?;
    stream.push(samples)?;
    let mut writer = stream.finish()?;
    writer.flush().map_err(CompressError::Disk)
}

fn replace_file(part: &Path, destination: &Path) -> Result<(), CompressError> {
    let serial = NEXT_ZIP.fetch_add(1, Ordering::Relaxed);
    let backup = destination.with_extension(format!("opus.{}.{serial}.part", std::process::id()));
    let has_backup = destination.exists() && std::fs::rename(destination, &backup).is_ok();
    match std::fs::rename(part, destination) {
        Ok(()) => {
            if has_backup {
                let _ = std::fs::remove_file(&backup);
            }
            Ok(())
        }
        Err(error) => {
            if has_backup {
                let _ = std::fs::rename(&backup, destination);
            }
            Err(CompressError::Disk(error))
        }
    }
}

#[cfg(test)]
pub(crate) fn compress_m4a_to_opus(
    directory: &Path,
    id: VideoId,
    source_m4a: &Path,
    cancel: &Cancel,
) -> Result<PathBuf, CompressError> {
    compress_m4a_to_opus_commit(directory, id, source_m4a, false, cancel)
}

pub(super) fn compress_m4a_to_opus_commit(
    directory: &Path,
    id: VideoId,
    source_m4a: &Path,
    remove_source: bool,
    cancel: &Cancel,
) -> Result<PathBuf, CompressError> {
    if cancel.is_cancelled() {
        return Err(CompressError::Cancelled);
    }
    let window = cache_window(id.as_str());
    let destination = cached_opus(directory, id.as_str());
    let already_ready = with_cache_lock(|| {
        if cancel.is_cancelled() {
            return Err(CompressError::Cancelled);
        }
        if opus_cache_window(&destination).is_some_and(|existing| existing.covers(window)) {
            if remove_source {
                let _ = std::fs::remove_file(source_m4a);
            }
            return Ok(true);
        }
        Ok(false)
    })?;
    if already_ready {
        return Ok(destination);
    }
    let serial = NEXT_ZIP.fetch_add(1, Ordering::Relaxed);
    let part = directory.join(format!("{id}.zip.{}.{serial}.part", std::process::id()));
    let result = compress_into_part(source_m4a, window, &part, cancel).and_then(|()| {
        if !opus_cache_window(&part).is_some_and(|written| written.covers(window)) {
            return Err(CompressError::Encode(
                "written opus header failed verification".into(),
            ));
        }
        with_cache_lock(|| {
            if cancel.is_cancelled() {
                return Err(CompressError::Cancelled);
            }
            replace_file(&part, &destination)?;
            if remove_source {
                let _ = std::fs::remove_file(source_m4a);
            }
            Ok(())
        })
    });
    if part.exists() {
        let _ = std::fs::remove_file(&part);
    }
    result.map(|()| destination)
}

fn compress_into_part(
    source_m4a: &Path,
    window: CacheWindow,
    part: &Path,
    cancel: &Cancel,
) -> Result<(), CompressError> {
    let file = File::create(part).map_err(CompressError::Disk)?;
    let mut stream = OpusStreamWriter::new(BufWriter::new(file), window)?;
    let mut encode_error: Option<CompressError> = None;
    let outcome = decode_m4a_window(source_m4a, window, |samples| {
        if cancel.is_cancelled() {
            return ControlFlow::Break(());
        }
        if let Err(error) = stream.push(samples) {
            encode_error = Some(error);
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    })
    .map_err(CompressError::Decode)?;
    if let Some(error) = encode_error {
        return Err(error);
    }
    if cancel.is_cancelled() || outcome == super::decode::DecodeOutcome::Cancelled {
        return Err(CompressError::Cancelled);
    }
    let mut writer = stream.finish()?;
    writer.flush().map_err(CompressError::Disk)
}

#[cfg(test)]
mod tests {
    use super::super::decode::decode_track;
    use super::super::pcm::Clip;
    use super::super::tracks::Track;
    use super::*;

    fn sine_pcm(frames: usize, period: usize) -> Vec<i16> {
        (0..frames)
            .flat_map(|index| {
                let phase = crate::numeric::to_f32(index % period) / crate::numeric::to_f32(period);
                let sample =
                    crate::numeric::to_i16((phase * std::f32::consts::TAU).sin() * 14_000.0);
                [sample, sample]
            })
            .collect()
    }

    #[test]
    fn opus_round_trip_preserves_sample_count_tags_and_decodes_trimmed_tracks() {
        let dir = std::env::temp_dir().join(format!("ehud-opus-rt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");

        for frame_count in [MIN_FRAMES, FRAME_SIZE, FRAME_SIZE + 1, 50_000] {
            let path = dir.join(format!("exact-{frame_count}.opus"));
            let pcm = sine_pcm(frame_count, 240);
            let window = CacheWindow {
                start_ms: 0,
                end_ms: 0,
            };
            encode_pcm_to_opus(&pcm, window, &path).expect("opus encode");
            assert_eq!(opus_cache_window(&path), Some(window));

            let mut reader =
                opus_pure::OggOpusReader::new(std::io::BufReader::new(File::open(&path).unwrap()))
                    .unwrap();
            let mut decoder = reader.head().decoder(OPUS_RATE_I32).unwrap();
            let mut trim = opus_pure::Trim::new(reader.head(), OPUS_RATE_I32, CHANNELS).unwrap();
            let mut block = vec![0i16; opus_pure::MAX_PACKET_SAMPLES * CHANNELS];
            let mut decoded_frames = 0usize;
            for packet in reader.packets() {
                let packet = packet.unwrap();
                let count = decoder
                    .decode_s16(&packet.data, opus_pure::MAX_PACKET_SAMPLES, &mut block)
                    .unwrap();
                let kept = trim.keep(&packet, &block[..count * CHANNELS]);
                decoded_frames += kept.len() / CHANNELS;
            }
            assert_eq!(decoded_frames, frame_count, "frame_count={frame_count}");
        }

        let trimmed_path = dir.join("trimmed.opus");
        let pcm = sine_pcm(6 * 48_000, 160);
        let window = CacheWindow {
            start_ms: 10_000,
            end_ms: 16_000,
        };
        encode_pcm_to_opus(&pcm, window, &trimmed_path).expect("trimmed opus encode");

        let track = Track::looped("test_opus_0", 11_000, 12_000, 15_000);
        let clip = Clip::default();
        let mut notified = 0usize;
        let outcome = decode_track(&trimmed_path, track, &clip, || true, || notified += 1)
            .expect("opus track decodes");
        assert_eq!(outcome, super::super::decode::DecodeOutcome::Done);
        assert_eq!(notified, 1);
        assert_eq!(clip.read().frames(), 4 * 48_000);
        assert_eq!(clip.read().loop_start(), 48_000);
        assert_eq!(
            clip.read().loop_crossfade_frames(),
            super::super::pcm::SEAMLESS_LOOP_FRAMES
        );

        let zero_base_track = Track::looped("test_opus_same", 11_000, 11_000, 15_000);
        let zero_base_clip = Clip::default();
        let outcome = decode_track(
            &trimmed_path,
            zero_base_track,
            &zero_base_clip,
            || true,
            || {},
        )
        .expect("same start/loop_start opus track decodes in one pass");
        assert_eq!(outcome, super::super::decode::DecodeOutcome::Done);
        assert_eq!(zero_base_clip.read().frames(), 4 * 48_000);
        assert_eq!(zero_base_clip.read().loop_start(), 0);
        assert_eq!(
            zero_base_clip.read().loop_crossfade_frames(),
            super::super::pcm::SEAMLESS_LOOP_FRAMES
        );

        let wrapped_track = Track::looped("test_opus_1", 13_000, 11_000, 15_000);
        let wrapped_clip = Clip::default();
        let outcome = decode_track(&trimmed_path, wrapped_track, &wrapped_clip, || true, || {})
            .expect("b-then-a opus decode");
        assert_eq!(outcome, super::super::decode::DecodeOutcome::Done);
        assert_eq!(wrapped_clip.read().frames(), 4 * 48_000);
        assert_eq!(wrapped_clip.read().loop_start(), 0);
        assert_eq!(wrapped_clip.read().loop_crossfade_frames(), 0);

        let stale_track = Track::looped("test_opus_2", 5_000, 5_000, 15_000);
        let stale_clip = Clip::default();
        let stale_error = decode_track(&trimmed_path, stale_track, &stale_clip, || true, || {})
            .expect_err("window starting after track start must fail as stale");
        assert_eq!(stale_error, DecodeError::StaleTrim);

        let _ = std::fs::remove_dir_all(&dir);
    }

    fn write_wav(path: &Path, pcm: &[i16]) {
        let data_bytes = u32::try_from(pcm.len() * 2).expect("test wav fits u32");
        let riff_size = 36u32.saturating_add(data_bytes);
        let channels = u16::try_from(CHANNELS).expect("channels fit u16");
        let block_align = channels * 2;
        let byte_rate = RATE_HZ * u32::from(block_align);
        let mut bytes = Vec::with_capacity(44 + pcm.len() * 2);
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&riff_size.to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&RATE_HZ.to_le_bytes());
        bytes.extend_from_slice(&byte_rate.to_le_bytes());
        bytes.extend_from_slice(&block_align.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_bytes.to_le_bytes());
        for &sample in pcm {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        std::fs::write(path, bytes).expect("test wav writes");
    }

    #[test]
    fn compress_m4a_to_opus_streams_via_media_foundation_and_honors_cancel() {
        let _apartment = super::super::com::Apartment::enter();
        let _media = super::super::decode::MediaFoundation::start().expect("MF starts");
        let dir = std::env::temp_dir().join(format!("ehud-opus-mf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");

        let wav_path = dir.join("source.wav");
        let pcm = sine_pcm(3 * 48_000, 200);
        write_wav(&wav_path, &pcm);

        let cancelled = Cancel::default();
        cancelled.cancel();
        let cancel_err =
            compress_m4a_to_opus(&dir, VideoId::new("unknown0000"), &wav_path, &cancelled)
                .expect_err("cancelled compression should abort");
        assert!(matches!(cancel_err, CompressError::Cancelled));
        assert!(!cached_opus(&dir, "unknown0000").exists());

        let opus_path = compress_m4a_to_opus(
            &dir,
            VideoId::new("unknown0000"),
            &wav_path,
            &Cancel::default(),
        )
        .expect("MF stream compresses to opus");
        let wav_bytes = std::fs::metadata(&wav_path).expect("wav size").len();
        let opus_bytes = std::fs::metadata(&opus_path).expect("opus size").len();
        assert!(opus_bytes > 1_000 && opus_bytes * 10 < wav_bytes);
        assert_eq!(opus_cache_window(&opus_path), Some(CacheWindow::FULL));

        let clip = Clip::default();
        let outcome = decode_track(
            &opus_path,
            Track::looped("unknown0000", 0, 0, 0),
            &clip,
            || true,
            || {},
        )
        .expect("compressed opus plays back");
        assert_eq!(outcome, super::super::decode::DecodeOutcome::Done);
        assert!(clip.read().frames() >= 2 * 48_000);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
