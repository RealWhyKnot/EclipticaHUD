pub(super) static BLIP: &[u8] = include_bytes!("../../../assets/target.wav");
pub(super) static TOKENS: &[u8] = include_bytes!("../../../assets/tokens.wav");
pub(super) static YOU: &[u8] = include_bytes!("../../../assets/target_you.wav");

pub(crate) const DEFAULT_SOUND_VOLUME: u8 = 100;

fn gain(volume: u8) -> f32 {
    let level = f32::from(volume.min(100)) / 100.0;
    level * level
}

pub(crate) fn scale_wav(wav: &[u8], volume: u8) -> Vec<u8> {
    if volume >= 100 || wav.len() < 12 || &wav[..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return wav.to_vec();
    }
    let factor = gain(volume);
    let mut output = wav.to_vec();
    let mut offset = 12usize;
    while offset + 8 <= output.len() {
        let chunk_size = crate::numeric::to_usize(u32::from_le_bytes([
            output[offset + 4],
            output[offset + 5],
            output[offset + 6],
            output[offset + 7],
        ]));
        let data_start = offset + 8;
        let data_end = data_start.saturating_add(chunk_size).min(output.len());
        if &output[offset..offset + 4] == b"data" {
            for sample_bytes in output[data_start..data_end].as_chunks_mut::<2>().0 {
                let sample = i16::from_le_bytes(*sample_bytes);
                let scaled = crate::numeric::to_i16(
                    (f32::from(sample) * factor)
                        .round()
                        .clamp(f32::from(i16::MIN), f32::from(i16::MAX)),
                );
                *sample_bytes = scaled.to_le_bytes();
            }
            break;
        }
        let padded_size = chunk_size.saturating_add(chunk_size & 1);
        offset = match data_start.checked_add(padded_size) {
            Some(next) if next > offset => next,
            _ => break,
        };
    }
    output
}

#[cfg(test)]
pub(crate) fn play(wav: &'static [u8], volume: u8) {
    let _ = (wav, volume);
}

#[cfg(not(test))]
pub(crate) fn play(wav: &'static [u8], volume: u8) {
    use std::sync::{Mutex, PoisonError};
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

    static ACTIVE_SOUND: Mutex<Vec<u8>> = Mutex::new(Vec::new());

    if volume == 0 {
        return;
    }
    let mut buffer = ACTIVE_SOUND.lock().unwrap_or_else(PoisonError::into_inner);
    // SAFETY: passing null pointers with flags 0 stops any playing async sound before `buffer` is touched.
    unsafe {
        PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
    }
    if volume >= 100 {
        buffer.clear();
        // SAFETY: `wav` is `'static`, and any prior async playback using `buffer` was stopped above while holding `ACTIVE_SOUND`.
        unsafe {
            PlaySoundW(
                wav.as_ptr().cast(),
                std::ptr::null_mut(),
                SND_ASYNC | SND_MEMORY | SND_NODEFAULT,
            );
        }
    } else {
        *buffer = scale_wav(wav, volume);
        // SAFETY: `buffer` lives in `ACTIVE_SOUND` and is never mutated or freed until the next call stops playback first.
        unsafe {
            PlaySoundW(
                buffer.as_ptr().cast(),
                std::ptr::null_mut(),
                SND_ASYNC | SND_MEMORY | SND_NODEFAULT,
            );
        }
    }
    drop(buffer);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data_offset(wav: &[u8]) -> usize {
        let mut offset = 12usize;
        while offset + 8 <= wav.len() {
            let chunk_size = crate::numeric::to_usize(u32::from_le_bytes([
                wav[offset + 4],
                wav[offset + 5],
                wav[offset + 6],
                wav[offset + 7],
            ]));
            if &wav[offset..offset + 4] == b"data" {
                return offset + 8;
            }
            offset += 8 + chunk_size + (chunk_size & 1);
        }
        panic!("missing data chunk");
    }

    #[test]
    fn volume_100_reproduces_all_assets_exactly() {
        for asset in [BLIP, TOKENS, YOU] {
            assert_eq!(scale_wav(asset, 100), asset);
            assert_eq!(scale_wav(asset, 200), asset);
        }
    }

    #[test]
    fn volume_50_scales_pcm_by_quarter_gain_and_preserves_header() {
        for asset in [BLIP, TOKENS, YOU] {
            let scaled = scale_wav(asset, 50);
            assert_eq!(scaled.len(), asset.len());
            let start = data_offset(asset);
            assert_eq!(&scaled[..start], &asset[..start]);
            for (original_bytes, scaled_bytes) in asset[start..]
                .as_chunks::<2>()
                .0
                .iter()
                .zip(scaled[start..].as_chunks::<2>().0)
            {
                let original = i16::from_le_bytes(*original_bytes);
                let got = i16::from_le_bytes(*scaled_bytes);
                let expected = crate::numeric::to_i16((f32::from(original) * 0.25).round());
                assert_eq!(got, expected);
            }
        }
    }

    #[test]
    fn volume_0_zeroes_pcm_payload_and_preserves_non_data_chunks() {
        let scaled = scale_wav(BLIP, 0);
        let start = data_offset(BLIP);
        assert_eq!(&scaled[..start], &BLIP[..start]);
        assert!(scaled[start..].iter().all(|byte| *byte == 0));

        let mut synthetic = Vec::new();
        synthetic.extend_from_slice(b"RIFF");
        synthetic.extend_from_slice(&44u32.to_le_bytes());
        synthetic.extend_from_slice(b"WAVE");
        synthetic.extend_from_slice(b"fmt ");
        synthetic.extend_from_slice(&16u32.to_le_bytes());
        synthetic.extend_from_slice(&[1, 0, 1, 0, 0x22, 0x56, 0, 0, 0x44, 0xac, 0, 0, 2, 0, 16, 0]);
        synthetic.extend_from_slice(b"JUNK");
        synthetic.extend_from_slice(&4u32.to_le_bytes());
        synthetic.extend_from_slice(&[0xaa, 0xbb, 0xcc, 0xdd]);
        synthetic.extend_from_slice(b"data");
        synthetic.extend_from_slice(&4u32.to_le_bytes());
        synthetic.extend_from_slice(&1000i16.to_le_bytes());
        synthetic.extend_from_slice(&(-2000i16).to_le_bytes());

        let scaled_synthetic = scale_wav(&synthetic, 50);
        assert_eq!(
            &scaled_synthetic[..synthetic.len() - 4],
            &synthetic[..synthetic.len() - 4]
        );
        let tail = &scaled_synthetic[synthetic.len() - 4..];
        assert_eq!(i16::from_le_bytes([tail[0], tail[1]]), 250);
        assert_eq!(i16::from_le_bytes([tail[2], tail[3]]), -500);
    }
}
