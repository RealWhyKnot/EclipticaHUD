use super::super::com::{Hresult, Ptr, UnknownVt, check, out, wide};
use super::super::pcm::{CHANNELS, RATE_HZ};
use super::plan::{frames_to_ms, trim_sample_window};
use super::{DecodeError, RangeStatus};
use std::ffi::c_void;
use std::ops::ControlFlow;
use std::path::Path;
use windows_sys::core::{GUID, HRESULT};

const MF_VERSION: u32 = 0x0002_0070;
const MFSTARTUP_LITE: u32 = 1;
const FIRST_AUDIO: u32 = 0xffff_fffd;
const ALL_STREAMS: u32 = 0xffff_fffe;
const READ_ERROR: u32 = 0x1;
const END_OF_STREAM: u32 = 0x2;
const MAX_FRAMES: usize = 15 * 60 * 48_000;
const BITS: u32 = 16;
const VT_I8: u16 = 20;
const PREROLL_MS: u32 = 500;

static GUID_NULL: GUID = GUID::from_u128(0);
static MT_MAJOR_TYPE: GUID = GUID::from_u128(0x48eb_a18e_f8c9_4687_bf11_0a74_c9f9_6a8f);
static MT_SUBTYPE: GUID = GUID::from_u128(0xf7e3_4c9a_42e8_4714_b74b_cb29_d72c_35e5);
static MEDIA_AUDIO: GUID = GUID::from_u128(0x7364_7561_0000_0010_8000_00aa_0038_9b71);
static FORMAT_PCM: GUID = GUID::from_u128(0x0000_0001_0000_0010_8000_00aa_0038_9b71);
static AUDIO_CHANNELS: GUID = GUID::from_u128(0x37e4_8bf5_645e_4c5b_89de_ada9_e29b_696a);
static AUDIO_RATE: GUID = GUID::from_u128(0x5fae_eae7_0290_4c31_9e8a_c534_f68d_9dba);
static AUDIO_BITS: GUID = GUID::from_u128(0xf2de_b57f_40fa_4764_aa33_ed4f_2d1f_f669);
static AUDIO_ALIGN: GUID = GUID::from_u128(0x322d_e230_9eeb_43bd_ab7a_ff41_2251_541d);
static AUDIO_BYTES: GUID = GUID::from_u128(0x1aab_75c8_cfef_451c_ab95_ac03_4b8e_1731);

#[link(name = "mfplat", kind = "raw-dylib")]
unsafe extern "system" {
    fn MFStartup(version: u32, flags: u32) -> HRESULT;
    fn MFShutdown() -> HRESULT;
    fn MFCreateMediaType(media_type: *mut *mut c_void) -> HRESULT;
}

#[link(name = "mfreadwrite", kind = "raw-dylib")]
unsafe extern "system" {
    fn MFCreateSourceReaderFromURL(
        url: *const u16,
        attributes: *mut c_void,
        reader: *mut *mut c_void,
    ) -> HRESULT;
}

#[repr(C)]
struct PropVariant {
    variant_type: u16,
    reserved1: u16,
    reserved2: u16,
    reserved3: u16,
    value: i64,
    padding: u64,
}

impl PropVariant {
    fn from_i64(value: i64) -> PropVariant {
        PropVariant {
            variant_type: VT_I8,
            reserved1: 0,
            reserved2: 0,
            reserved3: 0,
            value,
            padding: 0,
        }
    }
}

#[repr(C)]
struct MediaTypeVt {
    base: UnknownVt,
    skip_get: [usize; 4],
    get_u32: unsafe extern "system" fn(*mut c_void, *const GUID, *mut u32) -> HRESULT,
    skip_middle: [usize; 13],
    set_u32: unsafe extern "system" fn(*mut c_void, *const GUID, u32) -> HRESULT,
    skip_set: [usize; 2],
    set_guid: unsafe extern "system" fn(*mut c_void, *const GUID, *const GUID) -> HRESULT,
}

#[repr(C)]
pub(super) struct ReaderVt {
    base: UnknownVt,
    get_selection: usize,
    set_selection: unsafe extern "system" fn(*mut c_void, u32, i32) -> HRESULT,
    native_type: usize,
    current_type: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> HRESULT,
    set_type: unsafe extern "system" fn(*mut c_void, u32, *mut u32, *mut c_void) -> HRESULT,
    set_position:
        unsafe extern "system" fn(*mut c_void, *const GUID, *const PropVariant) -> HRESULT,
    read_sample: unsafe extern "system" fn(
        *mut c_void,
        u32,
        u32,
        *mut u32,
        *mut u32,
        *mut i64,
        *mut *mut c_void,
    ) -> HRESULT,
}

#[repr(C)]
struct SampleVt {
    base: UnknownVt,
    skip: [usize; 38],
    contiguous: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct BufferVt {
    base: UnknownVt,
    lock: unsafe extern "system" fn(*mut c_void, *mut *mut u8, *mut u32, *mut u32) -> HRESULT,
    unlock: unsafe extern "system" fn(*mut c_void) -> HRESULT,
}

pub(crate) struct MediaFoundation(());

impl MediaFoundation {
    pub(crate) fn start() -> Result<MediaFoundation, DecodeError> {
        // SAFETY: MFStartup takes plain integers and is balanced by MFShutdown in Drop on success.
        check(unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) }).map_err(DecodeError::Startup)?;
        Ok(MediaFoundation(()))
    }
}

impl Drop for MediaFoundation {
    fn drop(&mut self) {
        // SAFETY: this value exists only after a successful MFStartup on this thread.
        unsafe { MFShutdown() };
    }
}

fn pcm_type() -> Result<Ptr<MediaTypeVt>, Hresult> {
    let mut raw = std::ptr::null_mut();
    // SAFETY: the out pointer is a valid local.
    let media: Ptr<MediaTypeVt> = out(unsafe { MFCreateMediaType(&raw mut raw) }, raw)?;
    let vtable = media.vtable();
    let block = crate::numeric::to_u32(CHANNELS) * BITS / 8;
    // SAFETY: `media` is a live IMFMediaType, and every GUID pointer refers to a constant.
    unsafe {
        check((vtable.set_guid)(
            media.raw(),
            &raw const MT_MAJOR_TYPE,
            &raw const MEDIA_AUDIO,
        ))?;
        check((vtable.set_guid)(
            media.raw(),
            &raw const MT_SUBTYPE,
            &raw const FORMAT_PCM,
        ))?;
        check((vtable.set_u32)(
            media.raw(),
            &raw const AUDIO_CHANNELS,
            crate::numeric::to_u32(CHANNELS),
        ))?;
        check((vtable.set_u32)(
            media.raw(),
            &raw const AUDIO_RATE,
            RATE_HZ,
        ))?;
        check((vtable.set_u32)(media.raw(), &raw const AUDIO_BITS, BITS))?;
        check((vtable.set_u32)(media.raw(), &raw const AUDIO_ALIGN, block))?;
        check((vtable.set_u32)(
            media.raw(),
            &raw const AUDIO_BYTES,
            block * RATE_HZ,
        ))?;
    }
    Ok(media)
}

fn current(reader: &Ptr<ReaderVt>) -> Result<(u32, u32), Hresult> {
    let mut raw = std::ptr::null_mut();
    // SAFETY: `reader` is a live IMFSourceReader and the out pointer is a valid local.
    let media: Ptr<MediaTypeVt> = out(
        unsafe { (reader.vtable().current_type)(reader.raw(), FIRST_AUDIO, &raw mut raw) },
        raw,
    )?;
    let (mut rate_hz, mut channels) = (0u32, 0u32);
    // SAFETY: `media` is a live IMFMediaType and both out pointers are valid locals.
    unsafe {
        check((media.vtable().get_u32)(
            media.raw(),
            &raw const AUDIO_RATE,
            &raw mut rate_hz,
        ))?;
        check((media.vtable().get_u32)(
            media.raw(),
            &raw const AUDIO_CHANNELS,
            &raw mut channels,
        ))?;
    }
    Ok((rate_hz, channels))
}

fn append(sample: &Ptr<SampleVt>, channels: u32, pcm: &mut Vec<i16>) -> Result<(), Hresult> {
    let mut raw = std::ptr::null_mut();
    // SAFETY: `sample` is a live IMFSample and the out pointer is a valid local.
    let buffer: Ptr<BufferVt> = out(
        unsafe { (sample.vtable().contiguous)(sample.raw(), &raw mut raw) },
        raw,
    )?;
    let mut data = std::ptr::null_mut();
    let mut len = 0u32;
    // SAFETY: `buffer` is a live IMFMediaBuffer, and Lock is paired with Unlock before the buffer drops.
    unsafe {
        check((buffer.vtable().lock)(
            buffer.raw(),
            &raw mut data,
            std::ptr::null_mut(),
            &raw mut len,
        ))?;
    }
    pcm.clear();
    let byte_len = crate::numeric::to_usize(len);
    if byte_len > 0 && !data.is_null() {
        // SAFETY: Lock returned non-null `data` valid for `byte_len` bytes until Unlock below.
        let bytes = unsafe { std::slice::from_raw_parts(data.cast_const(), byte_len) };
        let samples = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| i16::from_le_bytes(*pair));
        if channels == 1 {
            pcm.extend(samples.flat_map(|sample| [sample, sample]));
        } else {
            pcm.extend(samples);
        }
    }
    // SAFETY: the buffer was locked above and `bytes` is not used after this.
    unsafe { (buffer.vtable().unlock)(buffer.raw()) };
    Ok(())
}

pub(super) struct Source {
    reader: Ptr<ReaderVt>,
    channels: u32,
}

pub(super) fn open_reader(path: &Path) -> Result<Source, DecodeError> {
    let url = wide(&path.to_string_lossy());
    let mut raw = std::ptr::null_mut();
    // SAFETY: `url` is a NUL-terminated UTF-16 path that outlives the call, and the out pointer is a valid local.
    let reader: Ptr<ReaderVt> = out(
        unsafe { MFCreateSourceReaderFromURL(url.as_ptr(), std::ptr::null_mut(), &raw mut raw) },
        raw,
    )
    .map_err(DecodeError::Open)?;
    let pcm_type = pcm_type().map_err(DecodeError::Format)?;
    // SAFETY: `reader` and `pcm_type` are live, and a null reserved pointer is allowed.
    unsafe {
        check((reader.vtable().set_selection)(
            reader.raw(),
            ALL_STREAMS,
            0,
        ))
        .map_err(DecodeError::Open)?;
        check((reader.vtable().set_selection)(
            reader.raw(),
            FIRST_AUDIO,
            1,
        ))
        .map_err(DecodeError::Open)?;
        check((reader.vtable().set_type)(
            reader.raw(),
            FIRST_AUDIO,
            std::ptr::null_mut(),
            pcm_type.raw(),
        ))
        .map_err(DecodeError::Format)?;
    }
    let (rate_hz, channels) = current(&reader).map_err(DecodeError::Format)?;
    if rate_hz != RATE_HZ || !(1..=2).contains(&channels) {
        return Err(DecodeError::Unsupported { rate_hz, channels });
    }
    Ok(Source { reader, channels })
}

fn seek(reader: &Ptr<ReaderVt>, target_ms: u32) -> Result<(), Hresult> {
    let position_100ns = i64::from(target_ms) * 10_000;
    let variant = PropVariant::from_i64(position_100ns);
    // SAFETY: `reader` is a live IMFSourceReader and both pointers point to valid static/stack structs.
    check(unsafe {
        (reader.vtable().set_position)(reader.raw(), &raw const GUID_NULL, &raw const variant)
    })
}

fn check_read_flags(flags: u32) -> Result<(), DecodeError> {
    if flags & READ_ERROR != 0 {
        return Err(DecodeError::StreamError);
    }
    Ok(())
}

pub(super) fn read_range(
    source: &Source,
    should_seek: bool,
    start_frame: usize,
    end_frame: Option<usize>,
    mut sink: impl FnMut(&[i16]) -> ControlFlow<()>,
) -> Result<(RangeStatus, usize), DecodeError> {
    if should_seek
        && seek(
            &source.reader,
            frames_to_ms(start_frame).saturating_sub(PREROLL_MS),
        )
        .is_err()
    {
        return Ok((RangeStatus::SeekFailed, 0));
    }
    let start_i64 = crate::numeric::to_i64(start_frame);
    let end_i64 = end_frame.map(crate::numeric::to_i64);
    let mut current_frame: Option<i64> = None;
    let (mut pcm, mut frames) = (Vec::new(), 0usize);
    loop {
        let (mut flags, mut stamp) = (0u32, 0i64);
        let mut raw = std::ptr::null_mut();
        // SAFETY: `source.reader` is live and every out pointer is a valid local.
        let hresult = unsafe {
            (source.reader.vtable().read_sample)(
                source.reader.raw(),
                FIRST_AUDIO,
                0,
                std::ptr::null_mut(),
                &raw mut flags,
                &raw mut stamp,
                &raw mut raw,
            )
        };
        check(hresult).map_err(DecodeError::Read)?;
        // SAFETY: a successful ReadSample leaves `raw` null or holding one owned IMFSample reference.
        if let Some(sample) = unsafe { Ptr::<SampleVt>::from_raw(raw) } {
            append(&sample, source.channels, &mut pcm).map_err(DecodeError::Read)?;
            let frame_count = pcm.len() / CHANNELS;
            if frame_count > 0 {
                let window =
                    trim_sample_window(current_frame, stamp, frame_count, start_i64, end_i64);
                current_frame = Some(window.next_frame);
                if window.end_offset > window.start_offset {
                    frames += window.end_offset - window.start_offset;
                    if sink(&pcm[window.start_offset * CHANNELS..window.end_offset * CHANNELS])
                        .is_break()
                    {
                        return Ok((RangeStatus::Cancelled, frames));
                    }
                }
                if window.has_reached_end {
                    return Ok((RangeStatus::Done, frames));
                }
            }
        }
        check_read_flags(flags)?;
        if flags & END_OF_STREAM != 0 {
            return Ok((RangeStatus::Done, frames));
        }
        if frames > MAX_FRAMES {
            return Err(DecodeError::TooLong);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_error_flag_returns_stream_error_instead_of_zero_hresult() {
        assert_eq!(check_read_flags(0), Ok(()));
        assert_eq!(check_read_flags(END_OF_STREAM), Ok(()));
        let error = check_read_flags(READ_ERROR).expect_err("READ_ERROR flag must fail");
        assert_eq!(error, DecodeError::StreamError);
        assert!(!error.to_string().contains("0x00000000"));
    }
}
