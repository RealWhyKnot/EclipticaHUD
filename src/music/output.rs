use super::com::{Apartment, Hr, Ptr, UnknownVt, check, out, wide};
use super::mixer::Mixer;
use super::pcm::{CHANNELS, Clip, RATE_HZ};
use super::tracks::Track;
use super::{Job, Status};
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows_sys::Win32::Media::Audio::{
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX,
    eMultimedia, eRender,
};
use windows_sys::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows_sys::core::{GUID, HRESULT};

static IID_ENUMERATOR: GUID = GUID::from_u128(0xa956_64d2_9614_4f35_a746_de8d_b636_17e6);
static IID_CLIENT: GUID = GUID::from_u128(0x1cb9_ad4c_dbfa_4c32_b178_c2f5_68a7_03b2);
static IID_RENDER: GUID = GUID::from_u128(0xf294_acfc_3146_4483_a7bf_addc_a7c2_60e2);
static IID_SESSION: GUID = GUID::from_u128(0xf4b1_a599_7266_4319_a8ca_e70a_cb11_e8cd);
const BUFFER_100NS: i64 = 2_000_000;
const PUMP: Duration = Duration::from_millis(10);
const IDLE_CLOSE: Duration = Duration::from_secs(5);
const DEVICE_CHECK: Duration = Duration::from_secs(2);
const SESSION_NAME: &str = "Ecliptica HUD music";

#[repr(C)]
struct EnumeratorVt {
    base: UnknownVt,
    endpoints: usize,
    default_endpoint: unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct DeviceVt {
    base: UnknownVt,
    activate: unsafe extern "system" fn(
        *mut c_void,
        *const GUID,
        u32,
        *const c_void,
        *mut *mut c_void,
    ) -> HRESULT,
    properties: usize,
    get_id: unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> HRESULT,
}

#[repr(C)]
struct ClientVt {
    base: UnknownVt,
    initialize: unsafe extern "system" fn(
        *mut c_void,
        i32,
        u32,
        i64,
        i64,
        *const WAVEFORMATEX,
        *const GUID,
    ) -> HRESULT,
    buffer_size: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT,
    latency: usize,
    padding: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT,
    supported: usize,
    mix_format: usize,
    period: usize,
    start: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    stop: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    reset: usize,
    set_event: usize,
    service: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
}

#[repr(C)]
struct RenderVt {
    base: UnknownVt,
    get_buffer: unsafe extern "system" fn(*mut c_void, u32, *mut *mut u8) -> HRESULT,
    release_buffer: unsafe extern "system" fn(*mut c_void, u32, u32) -> HRESULT,
}

#[repr(C)]
struct SessionVt {
    base: UnknownVt,
    state: usize,
    display_name: usize,
    set_display_name: unsafe extern "system" fn(*mut c_void, *const u16, *const GUID) -> HRESULT,
}

pub(super) enum Cmd {
    Want(Option<Track>, u32),
    Gain(f32),
    Loaded(Track, Arc<Clip>),
    Failed(Track),
}

fn enumerator() -> Result<Ptr<EnumeratorVt>, Hr> {
    let mut raw = std::ptr::null_mut();
    // SAFETY: the CLSID and IID are constants and the out pointer is a valid local.
    let hr = unsafe {
        CoCreateInstance(
            std::ptr::from_ref(&MMDeviceEnumerator),
            std::ptr::null_mut(),
            CLSCTX_ALL,
            &raw const IID_ENUMERATOR,
            &raw mut raw,
        )
    };
    out(hr, raw)
}

fn default_device(list: &Ptr<EnumeratorVt>) -> Result<(Ptr<DeviceVt>, Vec<u16>), Hr> {
    let mut raw = std::ptr::null_mut();
    // SAFETY: `list` is a live IMMDeviceEnumerator and the out pointer is a valid local.
    let device: Ptr<DeviceVt> = out(
        unsafe { (list.vt().default_endpoint)(list.raw(), eRender, eMultimedia, &raw mut raw) },
        raw,
    )?;
    let mut id = std::ptr::null_mut();
    // SAFETY: `device` is a live IMMDevice and the out pointer is a valid local.
    check(unsafe { (device.vt().get_id)(device.raw(), &raw mut id) })?;
    let mut text = Vec::new();
    if !id.is_null() {
        // SAFETY: GetId returned a NUL-terminated string that this code frees once after copying it.
        unsafe {
            let mut at = id;
            while *at != 0 {
                text.push(*at);
                at = at.add(1);
            }
            CoTaskMemFree(id.cast_const().cast());
        }
    }
    Ok((device, text))
}

struct Device {
    list: Ptr<EnumeratorVt>,
    id: Vec<u16>,
    client: Ptr<ClientVt>,
    render: Ptr<RenderVt>,
    _session: Option<Ptr<SessionVt>>,
    frames: u32,
    scratch: Vec<i16>,
}

impl Device {
    fn open(mixer: &mut Mixer) -> Result<Device, Hr> {
        let list = enumerator()?;
        let (device, id) = default_device(&list)?;
        let mut raw = std::ptr::null_mut();
        // SAFETY: `device` is a live IMMDevice, the IID is a constant and the out pointer is a valid local.
        let client: Ptr<ClientVt> = out(
            unsafe {
                (device.vt().activate)(
                    device.raw(),
                    &raw const IID_CLIENT,
                    CLSCTX_ALL,
                    std::ptr::null(),
                    &raw mut raw,
                )
            },
            raw,
        )?;
        let block = crate::num::to_u16(CHANNELS * 2);
        let format = WAVEFORMATEX {
            wFormatTag: crate::num::to_u16(WAVE_FORMAT_PCM),
            nChannels: crate::num::to_u16(CHANNELS),
            nSamplesPerSec: RATE_HZ,
            nAvgBytesPerSec: RATE_HZ * u32::from(block),
            nBlockAlign: block,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut frames = 0u32;
        // SAFETY: `client` is a live IAudioClient, `format` outlives the call, and a null session GUID is allowed.
        unsafe {
            check((client.vt().initialize)(
                client.raw(),
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                BUFFER_100NS,
                0,
                &raw const format,
                std::ptr::null(),
            ))?;
            check((client.vt().buffer_size)(client.raw(), &raw mut frames))?;
        }
        let render = service::<RenderVt>(&client, &IID_RENDER)?;
        let session = service::<SessionVt>(&client, &IID_SESSION).ok();
        if let Some(control) = &session {
            let name = wide(SESSION_NAME);
            // SAFETY: `control` is a live IAudioSessionControl and `name` is NUL-terminated and outlives the call.
            unsafe {
                (control.vt().set_display_name)(control.raw(), name.as_ptr(), std::ptr::null())
            };
        }
        let mut opened = Device {
            list,
            id,
            client,
            render,
            _session: session,
            frames,
            scratch: Vec::new(),
        };
        opened.write(mixer, frames)?;
        // SAFETY: `client` is a live, initialised IAudioClient.
        check(unsafe { (opened.client.vt().start)(opened.client.raw()) })?;
        Ok(opened)
    }

    fn write(&mut self, mixer: &mut Mixer, frames: u32) -> Result<(), Hr> {
        if frames == 0 {
            return Ok(());
        }
        let count = crate::num::to_usize(frames) * CHANNELS;
        self.scratch.resize(count, 0);
        mixer.render(&mut self.scratch);
        let mut data = std::ptr::null_mut();
        // SAFETY: `render` is live, GetBuffer hands back room for `frames` frames, and ReleaseBuffer returns it.
        unsafe {
            check((self.render.vt().get_buffer)(
                self.render.raw(),
                frames,
                &raw mut data,
            ))?;
            std::ptr::copy_nonoverlapping(self.scratch.as_ptr().cast::<u8>(), data, count * 2);
            check((self.render.vt().release_buffer)(
                self.render.raw(),
                frames,
                0,
            ))
        }
    }

    fn fill(&mut self, mixer: &mut Mixer) -> Result<(), Hr> {
        let mut padding = 0u32;
        // SAFETY: `client` is live and the out pointer is a valid local.
        check(unsafe { (self.client.vt().padding)(self.client.raw(), &raw mut padding) })?;
        self.write(mixer, self.frames.saturating_sub(padding))
    }

    fn moved(&self) -> bool {
        default_device(&self.list).map_or(true, |(_, id)| id != self.id)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: `client` is a live IAudioClient, and Stop on a stopped stream is harmless.
        unsafe { (self.client.vt().stop)(self.client.raw()) };
    }
}

fn service<V>(client: &Ptr<ClientVt>, iid: &GUID) -> Result<Ptr<V>, Hr> {
    let mut raw = std::ptr::null_mut();
    // SAFETY: `client` is live, `iid` outlives the call and the out pointer is a valid local.
    let hr = unsafe { (client.vt().service)(client.raw(), std::ptr::from_ref(iid), &raw mut raw) };
    out(hr, raw)
}

struct Output {
    mixer: Mixer,
    pending: Option<(Track, u32)>,
    device: Option<Device>,
    retry_at: Option<Instant>,
    idle_since: Option<Instant>,
    checked_at: Instant,
    has_warned: bool,
}

impl Output {
    fn new() -> Output {
        Output {
            mixer: Mixer::default(),
            pending: None,
            device: None,
            retry_at: None,
            idle_since: None,
            checked_at: Instant::now(),
            has_warned: false,
        }
    }

    fn handle(&mut self, command: Cmd, library: &Sender<Job>, status: &Status) {
        match command {
            Cmd::Gain(gain) => self.mixer.set_gain(gain),
            Cmd::Want(None, fade_ms) => {
                self.pending = None;
                self.mixer.fade_all(fade_ms);
            }
            Cmd::Want(Some(id), fade_ms) => {
                if self.mixer.resume(id, fade_ms) {
                    self.pending = None;
                } else {
                    self.mixer.fade_all(fade_ms);
                    self.pending = Some((id, fade_ms));
                    let _ = library.send(Job::Need(id));
                }
            }
            Cmd::Loaded(id, clip) => {
                if let Some((want, fade_ms)) = self.pending.filter(|pending| pending.0 == id) {
                    self.pending = None;
                    self.mixer
                        .play(want, clip, fade_ms.max(super::director::FADE_IN_MS));
                    status.set_track_failing(false);
                }
            }
            Cmd::Failed(id) => {
                if self.pending.is_some_and(|pending| pending.0 == id) {
                    self.pending = None;
                    status.set_track_failing(true);
                } else if self.mixer.has(id) {
                    status.set_track_failing(true);
                }
            }
        }
    }

    fn wait(&self) -> Option<Duration> {
        if self.device.is_some() {
            return Some(PUMP);
        }
        if self.mixer.is_silent() {
            return None;
        }
        Some(self.retry_at.map_or(Duration::ZERO, |retry_at| {
            retry_at.saturating_duration_since(Instant::now())
        }))
    }

    fn pump(&mut self, status: &Status) {
        self.keep_device(status);
        if self.device.is_none() {
            self.mixer.drop_fading();
        }
        if self.mixer.take_played() {
            status.set_played();
        }
    }

    fn keep_device(&mut self, status: &Status) {
        let now = Instant::now();
        if self.mixer.is_silent() {
            let idle = *self.idle_since.get_or_insert(now);
            if now.duration_since(idle) >= IDLE_CLOSE {
                self.device = None;
            }
        } else {
            self.idle_since = None;
            if self.device.is_none() && self.retry_at.is_none_or(|retry_at| now >= retry_at) {
                self.open(status);
            }
        }
        if self.device.is_some() && now.duration_since(self.checked_at) >= DEVICE_CHECK {
            self.checked_at = now;
            if self.device.as_ref().is_some_and(Device::moved) {
                tracing::info!("default audio output changed; reopening music output");
                self.device = None;
                self.open(status);
            }
        }
        if let Some(device) = self.device.as_mut()
            && let Err(hr) = device.fill(&mut self.mixer)
        {
            tracing::info!("music output lost ({hr}); reopening");
            self.device = None;
            self.retry_at = Some(now + DEVICE_CHECK);
        }
    }

    fn open(&mut self, status: &Status) {
        match Device::open(&mut self.mixer) {
            Ok(device) => {
                self.device = Some(device);
                self.retry_at = None;
                self.has_warned = false;
                status.set_device_failing(false);
            }
            Err(hr) => {
                if !self.has_warned {
                    self.has_warned = true;
                    tracing::warn!("no audio output for boss music ({hr}); retrying");
                }
                status.set_device_failing(true);
                self.retry_at = Some(Instant::now() + DEVICE_CHECK);
            }
        }
    }
}

pub(super) fn run(receiver: &Receiver<Cmd>, library: &Sender<Job>, status: &Status) {
    let _apartment = Apartment::enter();
    let mut output = Output::new();
    loop {
        let first = match output.wait() {
            Some(limit) => receiver.recv_timeout(limit),
            None => receiver
                .recv()
                .map_err(|std::sync::mpsc::RecvError| RecvTimeoutError::Disconnected),
        };
        match first {
            Ok(command) => output.handle(command, library, status),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        while let Ok(command) = receiver.try_recv() {
            output.handle(command, library, status);
        }
        output.pump(status);
    }
}

pub(crate) fn probe_device() -> Result<u32, String> {
    let _apartment = Apartment::enter();
    let device = Device::open(&mut Mixer::default())
        .map_err(|hr| format!("opening the device failed: {hr}"))?;
    Ok(device.frames)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn clip() -> Arc<Clip> {
        Arc::new(Clip::new(&vec![2000; 2 * 48_000]).expect("a loud block makes a clip"))
    }

    fn offline() -> Output {
        let mut output = Output::new();
        output.retry_at = Some(Instant::now() + Duration::from_hours(1));
        output
    }

    #[test]
    fn without_a_device_a_fade_out_ends_at_once_and_the_thread_sleeps() {
        let (library, _jobs) = channel();
        let status = Status::default();
        let mut output = offline();
        let track = Track::from("a");
        output.handle(Cmd::Want(Some(track), 1000), &library, &status);
        output.handle(Cmd::Loaded(track, clip()), &library, &status);
        output.pump(&status);
        assert!(output.device.is_none());
        let wait = output
            .wait()
            .expect("a playing voice waits for the device retry");
        assert!(wait > Duration::from_mins(59));
        output.handle(Cmd::Want(None, 1000), &library, &status);
        output.pump(&status);
        assert!(output.mixer.is_silent());
        assert_eq!(output.wait(), None);
        assert!(!status.has_played());
    }

    #[test]
    fn a_failed_track_that_is_playing_marks_the_music_as_failing() {
        let (library, _jobs) = channel();
        let status = Status::default();
        let mut output = offline();
        let track = Track::from("a");
        output.handle(Cmd::Want(Some(track), 0), &library, &status);
        output.handle(Cmd::Loaded(track, clip()), &library, &status);
        assert!(!status.is_failing());
        output.handle(Cmd::Failed(track), &library, &status);
        assert!(status.is_failing());
    }
}
