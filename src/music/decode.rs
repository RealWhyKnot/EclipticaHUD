use super::com::{Hr, Ptr, UnknownVt, check, out, wide};
use super::pcm::{CHANNELS, RATE_HZ};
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
struct MediaTypeVt {
    base: UnknownVt,
    skip_get: [usize; 4],
    get_u32: unsafe extern "system" fn(*mut c_void, *const GUID, *mut u32) -> HRESULT,
    skip_mid: [usize; 13],
    set_u32: unsafe extern "system" fn(*mut c_void, *const GUID, u32) -> HRESULT,
    skip_set: [usize; 2],
    set_guid: unsafe extern "system" fn(*mut c_void, *const GUID, *const GUID) -> HRESULT,
}

#[repr(C)]
struct ReaderVt {
    base: UnknownVt,
    get_selection: usize,
    set_selection: unsafe extern "system" fn(*mut c_void, u32, i32) -> HRESULT,
    native_type: usize,
    current_type: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> HRESULT,
    set_type: unsafe extern "system" fn(*mut c_void, u32, *mut u32, *mut c_void) -> HRESULT,
    set_position: usize,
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

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum DecodeError {
    Startup(Hr),
    Open(Hr),
    Format(Hr),
    Read(Hr),
    Unsupported { rate_hz: u32, channels: u32 },
    TooLong,
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecodeError::Startup(hr) => write!(f, "Media Foundation didn't start ({hr})"),
            DecodeError::Open(hr) => write!(f, "couldn't open the file ({hr})"),
            DecodeError::Format(hr) => write!(f, "couldn't convert to PCM ({hr})"),
            DecodeError::Read(hr) => write!(f, "couldn't read audio ({hr})"),
            DecodeError::Unsupported { rate_hz, channels } => {
                write!(f, "decoder gave {rate_hz} Hz with {channels} channels")
            }
            DecodeError::TooLong => write!(f, "track is longer than 15 minutes"),
        }
    }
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

fn pcm_type() -> Result<Ptr<MediaTypeVt>, Hr> {
    let mut raw = std::ptr::null_mut();
    // SAFETY: the out pointer is a valid local.
    let media: Ptr<MediaTypeVt> = out(unsafe { MFCreateMediaType(&raw mut raw) }, raw)?;
    let vt = media.vt();
    let block = crate::num::to_u32(CHANNELS) * BITS / 8;
    // SAFETY: `media` is a live IMFMediaType, and every GUID pointer refers to a constant.
    unsafe {
        check((vt.set_guid)(
            media.raw(),
            &raw const MT_MAJOR_TYPE,
            &raw const MEDIA_AUDIO,
        ))?;
        check((vt.set_guid)(
            media.raw(),
            &raw const MT_SUBTYPE,
            &raw const FORMAT_PCM,
        ))?;
        check((vt.set_u32)(
            media.raw(),
            &raw const AUDIO_CHANNELS,
            crate::num::to_u32(CHANNELS),
        ))?;
        check((vt.set_u32)(media.raw(), &raw const AUDIO_RATE, RATE_HZ))?;
        check((vt.set_u32)(media.raw(), &raw const AUDIO_BITS, BITS))?;
        check((vt.set_u32)(media.raw(), &raw const AUDIO_ALIGN, block))?;
        check((vt.set_u32)(
            media.raw(),
            &raw const AUDIO_BYTES,
            block * RATE_HZ,
        ))?;
    }
    Ok(media)
}

fn current(reader: &Ptr<ReaderVt>) -> Result<(u32, u32), Hr> {
    let mut raw = std::ptr::null_mut();
    // SAFETY: `reader` is a live IMFSourceReader and the out pointer is a valid local.
    let media: Ptr<MediaTypeVt> = out(
        unsafe { (reader.vt().current_type)(reader.raw(), FIRST_AUDIO, &raw mut raw) },
        raw,
    )?;
    let (mut rate_hz, mut channels) = (0u32, 0u32);
    // SAFETY: `media` is a live IMFMediaType and both out pointers are valid locals.
    unsafe {
        check((media.vt().get_u32)(
            media.raw(),
            &raw const AUDIO_RATE,
            &raw mut rate_hz,
        ))?;
        check((media.vt().get_u32)(
            media.raw(),
            &raw const AUDIO_CHANNELS,
            &raw mut channels,
        ))?;
    }
    Ok((rate_hz, channels))
}

fn append(sample: &Ptr<SampleVt>, channels: u32, pcm: &mut Vec<i16>) -> Result<(), Hr> {
    let mut raw = std::ptr::null_mut();
    // SAFETY: `sample` is a live IMFSample and the out pointer is a valid local.
    let buffer: Ptr<BufferVt> = out(
        unsafe { (sample.vt().contiguous)(sample.raw(), &raw mut raw) },
        raw,
    )?;
    let mut data = std::ptr::null_mut();
    let mut len = 0u32;
    // SAFETY: `buffer` is a live IMFMediaBuffer, and Lock is paired with Unlock before the buffer drops.
    unsafe {
        check((buffer.vt().lock)(
            buffer.raw(),
            &raw mut data,
            std::ptr::null_mut(),
            &raw mut len,
        ))?;
    }
    // SAFETY: Lock returned `data` valid for `len` bytes until Unlock below.
    let bytes = unsafe { std::slice::from_raw_parts(data.cast_const(), crate::num::to_usize(len)) };
    let samples = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes(*b));
    pcm.clear();
    if channels == 1 {
        pcm.extend(samples.flat_map(|s| [s, s]));
    } else {
        pcm.extend(samples);
    }
    // SAFETY: the buffer was locked above and `bytes` is not used after this.
    unsafe { (buffer.vt().unlock)(buffer.raw()) };
    Ok(())
}

pub(crate) fn decode(
    path: &Path,
    mut sink: impl FnMut(&[i16]) -> ControlFlow<()>,
) -> Result<(), DecodeError> {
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
        check((reader.vt().set_selection)(reader.raw(), ALL_STREAMS, 0))
            .map_err(DecodeError::Open)?;
        check((reader.vt().set_selection)(reader.raw(), FIRST_AUDIO, 1))
            .map_err(DecodeError::Open)?;
        check((reader.vt().set_type)(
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
    let (mut pcm, mut frames) = (Vec::new(), 0usize);
    loop {
        let (mut flags, mut stamp) = (0u32, 0i64);
        let mut raw = std::ptr::null_mut();
        // SAFETY: `reader` is live and every out pointer is a valid local.
        let hr = unsafe {
            (reader.vt().read_sample)(
                reader.raw(),
                FIRST_AUDIO,
                0,
                std::ptr::null_mut(),
                &raw mut flags,
                &raw mut stamp,
                &raw mut raw,
            )
        };
        check(hr).map_err(DecodeError::Read)?;
        // SAFETY: a successful ReadSample leaves `raw` null or holding one owned IMFSample reference.
        if let Some(sample) = unsafe { Ptr::<SampleVt>::from_raw(raw) } {
            append(&sample, channels, &mut pcm).map_err(DecodeError::Read)?;
            frames += pcm.len() / CHANNELS;
            if sink(&pcm).is_break() {
                return Ok(());
            }
        }
        if flags & READ_ERROR != 0 {
            return Err(DecodeError::Read(Hr(hr)));
        }
        if flags & END_OF_STREAM != 0 {
            break;
        }
        if frames > MAX_FRAMES {
            return Err(DecodeError::TooLong);
        }
    }
    Ok(())
}
