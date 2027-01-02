use super::com::{Apartment, Hresult, Ptr, UnknownVt, check, out, wide};
use super::director::Cue;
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
const BUFFER_100NS: i64 = 800_000;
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

pub(super) enum Command {
    Want(Cue),
    FollowUp(Track, Option<Track>),
    Gain(f32),
    Loaded(Track, Arc<Clip>, Option<u64>),
    Failed(Track, Option<u64>),
}

fn enumerator() -> Result<Ptr<EnumeratorVt>, Hresult> {
    let mut raw = std::ptr::null_mut();
    // SAFETY: the CLSID and IID are constants and the out pointer is a valid local.
    let hresult = unsafe {
        CoCreateInstance(
            std::ptr::from_ref(&MMDeviceEnumerator),
            std::ptr::null_mut(),
            CLSCTX_ALL,
            &raw const IID_ENUMERATOR,
            &raw mut raw,
        )
    };
    out(hresult, raw)
}

fn default_device(list: &Ptr<EnumeratorVt>) -> Result<(Ptr<DeviceVt>, Vec<u16>), Hresult> {
    let mut raw = std::ptr::null_mut();
    // SAFETY: `list` is a live IMMDeviceEnumerator and the out pointer is a valid local.
    let device: Ptr<DeviceVt> = out(
        unsafe { (list.vtable().default_endpoint)(list.raw(), eRender, eMultimedia, &raw mut raw) },
        raw,
    )?;
    let mut id = std::ptr::null_mut();
    // SAFETY: `device` is a live IMMDevice and the out pointer is a valid local.
    check(unsafe { (device.vtable().get_id)(device.raw(), &raw mut id) })?;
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
    fn open(mixer: &mut Mixer) -> Result<(Device, Option<Track>), (Hresult, Option<Track>)> {
        let list = enumerator().map_err(|error| (error, None))?;
        let (device, id) = default_device(&list).map_err(|error| (error, None))?;
        let mut raw = std::ptr::null_mut();
        // SAFETY: `device` is a live IMMDevice, the IID is a constant and the out pointer is a valid local.
        let client: Ptr<ClientVt> = out(
            unsafe {
                (device.vtable().activate)(
                    device.raw(),
                    &raw const IID_CLIENT,
                    CLSCTX_ALL,
                    std::ptr::null(),
                    &raw mut raw,
                )
            },
            raw,
        )
        .map_err(|error| (error, None))?;
        let block = crate::numeric::to_u16(CHANNELS * 2);
        let format = WAVEFORMATEX {
            wFormatTag: crate::numeric::to_u16(WAVE_FORMAT_PCM),
            nChannels: crate::numeric::to_u16(CHANNELS),
            nSamplesPerSec: RATE_HZ,
            nAvgBytesPerSec: RATE_HZ * u32::from(block),
            nBlockAlign: block,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut frames = 0u32;
        // SAFETY: `client` is a live IAudioClient, `format` outlives the call, and a null session GUID is allowed.
        unsafe {
            check((client.vtable().initialize)(
                client.raw(),
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
                BUFFER_100NS,
                0,
                &raw const format,
                std::ptr::null(),
            ))
            .map_err(|error| (error, None))?;
            check((client.vtable().buffer_size)(client.raw(), &raw mut frames))
                .map_err(|error| (error, None))?;
        }
        let render = service::<RenderVt>(&client, &IID_RENDER).map_err(|error| (error, None))?;
        let session = service::<SessionVt>(&client, &IID_SESSION).ok();
        if let Some(control) = &session {
            let name = wide(SESSION_NAME);
            // SAFETY: `control` is a live IAudioSessionControl and `name` is NUL-terminated and outlives the call.
            unsafe {
                (control.vtable().set_display_name)(control.raw(), name.as_ptr(), std::ptr::null())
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
        let (finished, write_result) = opened.write(mixer, frames);
        if let Err(error) = write_result {
            return Err((error, finished));
        }
        // SAFETY: `client` is a live, initialised IAudioClient.
        if let Err(error) = check(unsafe { (opened.client.vtable().start)(opened.client.raw()) }) {
            return Err((error, finished));
        }
        Ok((opened, finished))
    }

    fn write(&mut self, mixer: &mut Mixer, frames: u32) -> (Option<Track>, Result<(), Hresult>) {
        if frames == 0 {
            return (None, Ok(()));
        }
        let count = crate::numeric::to_usize(frames) * CHANNELS;
        let mut data = std::ptr::null_mut();
        // SAFETY: `render` is live, GetBuffer hands back room for `frames` frames, and ReleaseBuffer returns it.
        unsafe {
            if let Err(error) = check((self.render.vtable().get_buffer)(
                self.render.raw(),
                frames,
                &raw mut data,
            )) {
                return (None, Err(error));
            }
            self.scratch.resize(count, 0);
            let finished = mixer.render(&mut self.scratch);
            std::ptr::copy_nonoverlapping(self.scratch.as_ptr().cast::<u8>(), data, count * 2);
            let release = check((self.render.vtable().release_buffer)(
                self.render.raw(),
                frames,
                0,
            ));
            (finished, release)
        }
    }

    fn fill(&mut self, mixer: &mut Mixer) -> (Option<Track>, Result<(), Hresult>) {
        let mut padding = 0u32;
        // SAFETY: `client` is live and the out pointer is a valid local.
        let status = unsafe { (self.client.vtable().padding)(self.client.raw(), &raw mut padding) };
        if let Err(error) = check(status) {
            return (None, Err(error));
        }
        self.write(mixer, self.frames.saturating_sub(padding))
    }

    fn has_moved(&self) -> bool {
        default_device(&self.list).map_or(true, |(_, id)| id != self.id)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: `client` is a live IAudioClient, and Stop on a stopped stream is harmless.
        unsafe { (self.client.vtable().stop)(self.client.raw()) };
    }
}

fn service<Vtable>(client: &Ptr<ClientVt>, iid: &GUID) -> Result<Ptr<Vtable>, Hresult> {
    let mut raw = std::ptr::null_mut();
    // SAFETY: `client` is live, `iid` outlives the call and the out pointer is a valid local.
    let hresult =
        unsafe { (client.vtable().service)(client.raw(), std::ptr::from_ref(iid), &raw mut raw) };
    out(hresult, raw)
}

struct Output {
    mixer: Mixer,
    pending: Option<(Track, u32, u64)>,
    active_request: Option<(Track, u64)>,
    next_request: u64,
    pending_follow_up: Option<(Track, Track)>,
    device: Option<Device>,
    retry_at: Option<Instant>,
    idle_since: Option<Instant>,
    checked_at: Instant,
    has_warned: bool,
    is_cutscene_warm: bool,
}

impl Output {
    fn new() -> Output {
        Output {
            mixer: Mixer::default(),
            pending: None,
            active_request: None,
            next_request: 1,
            pending_follow_up: None,
            device: None,
            retry_at: None,
            idle_since: None,
            checked_at: Instant::now(),
            has_warned: false,
            is_cutscene_warm: false,
        }
    }

    fn set_pending(&mut self, pending: Option<(Track, u32, u64)>, status: &Status) {
        self.pending = pending;
        status.set_loading(self.pending.is_some());
    }

    fn start_track(
        &mut self,
        id: Track,
        fade_ms: u32,
        follow_up: Option<Track>,
        library: &Sender<Job>,
        status: &Status,
    ) {
        self.pending_follow_up = follow_up.map(|next_track| (id, next_track));
        if self.mixer.resume(id, fade_ms) {
            self.set_pending(None, status);
            status.set_track_failing(false);
            self.mixer.set_early_finish(
                id,
                if follow_up.is_some() {
                    super::director::POOL_CROSSFADE_MS
                } else {
                    0
                },
            );
        } else {
            let request_id = self.next_request;
            self.next_request = self.next_request.wrapping_add(1).max(1);
            self.set_pending(Some((id, fade_ms, request_id)), status);
            let _ = library.send(Job::Need(id, Some(request_id)));
        }
        if let Some(next_track) = follow_up {
            let _ = library.send(Job::Warm(next_track));
        }
    }

    fn on_track_finished(&mut self, finished_track: Track, library: &Sender<Job>, status: &Status) {
        if let Some((expected, next_track)) = self.pending_follow_up
            && expected == finished_track
        {
            self.pending_follow_up = None;
            status.set_follow_up_track(Some(next_track));
            self.start_track(
                next_track,
                super::director::POOL_CROSSFADE_MS,
                None,
                library,
                status,
            );
        }
    }

    fn handle(&mut self, command: Command, library: &Sender<Job>, status: &Status) {
        match command {
            Command::Gain(gain) => self.mixer.set_gain(gain),
            Command::FollowUp(current, next) => {
                if self.mixer.is_active(current)
                    || self.pending.is_some_and(|(track, _, _)| track == current)
                {
                    self.pending_follow_up = next.map(|next_track| (current, next_track));
                    if self.mixer.is_active(current) {
                        self.mixer.set_early_finish(
                            current,
                            if next.is_some() {
                                super::director::POOL_CROSSFADE_MS
                            } else {
                                0
                            },
                        );
                    }
                    if let Some(next_track) = next {
                        let _ = library.send(Job::Warm(next_track));
                    }
                }
            }
            Command::Want(cue) => {
                status.set_track_failing(false);
                status.set_failed_track(None);
                match cue.track {
                    None => {
                        self.set_pending(None, status);
                        self.pending_follow_up = None;
                        self.is_cutscene_warm = cue.warm.is_some();
                        status.set_follow_up_track(None);
                        status.set_device_failing(false);
                        self.mixer.fade_all(cue.fade_ms);
                        if let Some(warm_track) = cue.warm {
                            let _ = library.send(Job::Warm(warm_track));
                        }
                    }
                    Some(id) => {
                        self.is_cutscene_warm = false;
                        status.set_follow_up_track(None);
                        self.start_track(id, cue.fade_ms, cue.follow_up, library, status);
                        if let Some(warm_track) = cue.warm {
                            let _ = library.send(Job::Warm(warm_track));
                        }
                    }
                }
            }
            Command::Loaded(id, clip, request_id) => {
                if let Some((want, fade_ms, pending_req)) =
                    self.pending.filter(|&(track, _, req)| {
                        track == id && request_id.is_none_or(|got| got == req)
                    })
                {
                    self.set_pending(None, status);
                    self.active_request = Some((want, pending_req));
                    self.mixer.play(want, clip, fade_ms);
                    if self
                        .pending_follow_up
                        .is_some_and(|(expected, _)| expected == want)
                    {
                        self.mixer
                            .set_early_finish(want, super::director::POOL_CROSSFADE_MS);
                    }
                    status.set_track_failing(false);
                    status.set_failed_track(None);
                }
            }
            Command::Failed(track, request_id) => {
                let is_pending = self.pending.is_some_and(|(pending_track, _, req)| {
                    pending_track == track && request_id.is_none_or(|got| got == req)
                });
                let is_active = self.mixer.is_active(track)
                    && request_id.is_none_or(|got| self.active_request == Some((track, got)));
                if !is_pending && !is_active {
                    return;
                }
                let is_chaining = !track.is_looping
                    && self
                        .pending_follow_up
                        .is_some_and(|(expected, _)| expected == track);
                if is_pending {
                    self.set_pending(None, status);
                }
                if !is_chaining {
                    status.set_track_failing(true);
                    self.pending_follow_up = None;
                    status.set_failed_track(Some(track));
                    self.mixer.fade_all(super::director::LEAVE_FADE_MS);
                }
                if is_chaining {
                    self.on_track_finished(track, library, status);
                }
            }
        }
    }

    fn wait(&self) -> Option<Duration> {
        if self.device.is_some() {
            return Some(PUMP);
        }
        if self.mixer.is_silent() && !self.is_cutscene_warm {
            return None;
        }
        Some(self.retry_at.map_or(Duration::ZERO, |retry_at| {
            retry_at.saturating_duration_since(Instant::now())
        }))
    }

    fn pump(&mut self, status: &Status, library: &Sender<Job>) {
        self.keep_device(status, library);
        if self.device.is_none() {
            self.mixer.drop_fading();
        }
        if self.mixer.take_played() {
            status.set_played();
        }
    }

    fn keep_device(&mut self, status: &Status, library: &Sender<Job>) {
        let now = Instant::now();
        if self.mixer.is_silent() && !self.is_cutscene_warm {
            status.set_device_failing(false);
            let idle = *self.idle_since.get_or_insert(now);
            if now.duration_since(idle) >= IDLE_CLOSE {
                self.device = None;
            }
        } else {
            self.idle_since = None;
            if self.device.is_none() && self.retry_at.is_none_or(|retry_at| now >= retry_at) {
                self.open(status, library);
            }
        }
        if self.device.is_some() && now.duration_since(self.checked_at) >= DEVICE_CHECK {
            self.checked_at = now;
            if self.device.as_ref().is_some_and(Device::has_moved) {
                tracing::info!("default audio output changed; reopening music output");
                self.device = None;
                self.open(status, library);
            }
        }
        if let Some(device) = self.device.as_mut() {
            let (finished_track, result) = device.fill(&mut self.mixer);
            if let Some(track) = finished_track {
                self.on_track_finished(track, library, status);
            }
            if let Err(hresult) = result {
                tracing::info!("music output lost ({hresult}); reopening");
                self.device = None;
                self.retry_at = Some(now + DEVICE_CHECK);
            }
        }
    }

    fn open(&mut self, status: &Status, library: &Sender<Job>) {
        match Device::open(&mut self.mixer) {
            Ok((device, finished_track)) => {
                self.device = Some(device);
                self.retry_at = None;
                self.has_warned = false;
                status.set_device_failing(false);
                if let Some(track) = finished_track {
                    self.on_track_finished(track, library, status);
                }
            }
            Err((hresult, finished_track)) => {
                if let Some(track) = finished_track {
                    self.on_track_finished(track, library, status);
                }
                if !self.has_warned {
                    self.has_warned = true;
                    tracing::warn!("no audio output for old music ({hresult}); retrying");
                }
                status.set_device_failing(true);
                self.retry_at = Some(Instant::now() + DEVICE_CHECK);
            }
        }
    }
}

pub(super) fn run(receiver: &Receiver<Command>, library: &Sender<Job>, status: &Status) {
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
        output.pump(status, library);
    }
}

pub(crate) fn probe_device() -> Result<u32, String> {
    let _apartment = Apartment::enter();
    let (device, _) = Device::open(&mut Mixer::default())
        .map_err(|(hresult, _)| format!("opening the device failed: {hresult}"))?;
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

    fn want(track: Option<Track>, fade_ms: u32, follow_up: Option<Track>) -> Command {
        Command::Want(Cue {
            track,
            fade_ms,
            follow_up,
            warm: None,
        })
    }

    #[test]
    fn without_a_device_a_fade_out_ends_at_once_and_the_thread_sleeps() {
        let (library, _jobs) = channel();
        let status = Status::default();
        let mut output = offline();
        let track = Track::from("a");
        output.handle(want(Some(track), 1000, None), &library, &status);
        output.handle(Command::Loaded(track, clip(), None), &library, &status);
        output.pump(&status, &library);
        assert!(output.device.is_none());
        let wait = output
            .wait()
            .expect("a playing voice waits for the device retry");
        assert!(wait > Duration::from_mins(59));
        output.handle(want(None, 1000, None), &library, &status);
        output.pump(&status, &library);
        assert!(output.mixer.is_silent());
        assert_eq!(output.wait(), None);
        assert!(!status.has_played());
    }

    #[test]
    fn a_failed_track_that_is_playing_marks_the_music_as_failing_but_a_fading_voice_does_not() {
        let (library, _jobs) = channel();
        let status = Status::default();
        let mut output = offline();
        let track = Track::from("a");
        output.handle(want(Some(track), 0, None), &library, &status);
        output.handle(Command::Loaded(track, clip(), None), &library, &status);
        assert!(!status.is_failing());
        output.handle(Command::Failed(track, None), &library, &status);
        assert!(status.is_failing());

        status.set_track_failing(false);
        output.handle(want(None, 1000, None), &library, &status);
        output.handle(Command::Failed(track, None), &library, &status);
        assert!(!status.is_failing());
    }

    #[test]
    fn silent_warm_cue_fades_out_and_warms_upcoming_track() {
        let (library, jobs) = channel();
        let status = Status::default();
        let mut output = offline();
        let boss_track = Track::from("L5q4uYj-gyg");
        output.handle(
            Command::Want(Cue {
                track: None,
                fade_ms: super::super::director::CUTSCENE_FADE_OUT_MS,
                follow_up: None,
                warm: Some(boss_track),
            }),
            &library,
            &status,
        );
        assert!(matches!(jobs.try_recv(), Ok(Job::Warm(warm)) if warm == boss_track));
        assert!(output.pending.is_none());
    }

    #[test]
    fn one_shot_warms_and_chains_into_follow_up_unless_cancelled() {
        let (library, jobs) = channel();
        let status = Status::default();
        let mut output = offline();
        let intro = Track::one_shot("6lCwwTUl2d0", 0, 1_000);
        let tail = Track::from("1Yl9jtK8fc4");

        output.handle(
            want(Some(intro), super::super::director::FADE_IN_MS, Some(tail)),
            &library,
            &status,
        );
        assert!(matches!(jobs.try_recv(), Ok(Job::Need(need, _)) if need == intro));
        assert!(matches!(jobs.try_recv(), Ok(Job::Warm(warm)) if warm == tail));

        let one_shot_clip = Arc::new(Clip::default());
        one_shot_clip.set_trim_start(false);
        one_shot_clip.append(&vec![2000; 4_000 * CHANNELS]);
        assert!(one_shot_clip.finish_at(0, false, super::super::pcm::Playback::OneShot));

        output.handle(
            Command::Loaded(intro, one_shot_clip, None),
            &library,
            &status,
        );
        assert_eq!(status.follow_up_track_id(), None);
        let mut buffer = vec![0i16; 5_000 * CHANNELS];
        let finished = output.mixer.render(&mut buffer);
        assert_eq!(finished, Some(intro));
        if let Some(track) = finished {
            output.on_track_finished(track, &library, &status);
        }
        assert_eq!(status.follow_up_track_id(), Some(tail.id));
        assert!(matches!(jobs.try_recv(), Ok(Job::Need(need, _)) if need == tail));
        assert!(output.pending_follow_up.is_none());
        output.handle(Command::Loaded(tail, clip(), None), &library, &status);
        assert_eq!(output.mixer.playing(), Some(tail));
        output.handle(
            want(None, super::super::director::LEAVE_FADE_MS, None),
            &library,
            &status,
        );
        assert_eq!(status.follow_up_track_id(), None);

        output.handle(
            want(Some(intro), super::super::director::FADE_IN_MS, Some(tail)),
            &library,
            &status,
        );
        let _ = jobs.try_iter().count();
        output.handle(
            want(None, super::super::director::LEAVE_FADE_MS, None),
            &library,
            &status,
        );
        assert!(output.pending_follow_up.is_none());
        output.on_track_finished(intro, &library, &status);
        assert!(jobs.try_recv().is_err());

        output.handle(
            want(Some(intro), super::super::director::FADE_IN_MS, Some(tail)),
            &library,
            &status,
        );
        let _ = jobs.try_iter().count();
        output.handle(
            want(Some(Track::from("C6Ir95oKIzg")), 1500, None),
            &library,
            &status,
        );
        assert_eq!(status.follow_up_track_id(), None);
        assert!(output.pending_follow_up.is_none());
        let _ = jobs.try_iter().count();
        output.on_track_finished(intro, &library, &status);
        assert!(jobs.try_recv().is_err());
    }

    #[test]
    fn failure_on_intro_before_or_during_playback_starts_follow_up() {
        let (library, jobs) = channel();
        let status = Status::default();
        let mut output = offline();
        let intro = Track::one_shot("6lCwwTUl2d0", 0, 1_000);
        let tail = Track::from("1Yl9jtK8fc4");

        output.handle(
            want(Some(intro), super::super::director::FADE_IN_MS, Some(tail)),
            &library,
            &status,
        );
        let _ = jobs.try_iter().count();
        output.handle(Command::Failed(intro, None), &library, &status);
        assert!(!status.is_failing());
        assert!(matches!(jobs.try_recv(), Ok(Job::Need(need, _)) if need == tail));
        assert!(output.pending_follow_up.is_none());
        output.handle(Command::Loaded(tail, clip(), None), &library, &status);
        assert_eq!(output.mixer.playing(), Some(tail));
        assert!(!status.is_failing());

        output.handle(
            want(Some(intro), super::super::director::FADE_IN_MS, Some(tail)),
            &library,
            &status,
        );
        let _ = jobs.try_iter().count();
        let partial_clip = Arc::new(Clip::default());
        partial_clip.append(&vec![2000; 2_000 * CHANNELS]);
        output.handle(
            Command::Loaded(intro, Arc::clone(&partial_clip), None),
            &library,
            &status,
        );
        let mut buffer = vec![0i16; 1_000 * CHANNELS];
        assert_eq!(output.mixer.render(&mut buffer), None);
        partial_clip.fail();
        let finished = output.mixer.render(&mut buffer);
        assert_eq!(finished, Some(intro));
        if let Some(track) = finished {
            output.on_track_finished(track, &library, &status);
        }
        assert!(matches!(jobs.try_recv(), Ok(Job::Need(need, _)) if need == tail));
        assert!(output.pending_follow_up.is_none());
    }

    #[test]
    fn want_clears_failure_when_failed_arrives_ahead_of_stop_or_resume() {
        let (library, jobs) = channel();
        let status = Status::default();
        let mut output = offline();
        let old = Track::from("old");
        let resumed = Track::from("resumed");

        output.handle(want(Some(old), 0, None), &library, &status);
        output.handle(Command::Failed(old, None), &library, &status);
        assert!(status.is_failing());
        output.handle(want(None, 1000, None), &library, &status);
        assert!(!status.is_failing());

        output.handle(want(Some(resumed), 0, None), &library, &status);
        output.handle(Command::Loaded(resumed, clip(), None), &library, &status);
        output.handle(want(Some(old), 1000, None), &library, &status);
        let _ = jobs.try_iter().count();
        output.handle(Command::Failed(old, None), &library, &status);
        assert!(status.is_failing());
        output.handle(want(Some(resumed), 1000, None), &library, &status);
        assert!(!status.is_failing());
        assert!(output.pending.is_none());
        assert_eq!(output.mixer.playing(), Some(resumed));
        assert!(jobs.try_recv().is_err());
    }

    #[test]
    fn device_failing_clears_when_silent_or_want_none_and_loading_tracks_pending() {
        let (library, _jobs) = channel();
        let status = Status::default();
        let mut output = offline();
        let track = Track::from("so2jp2gtVnk");

        status.set_device_failing(true);
        assert!(status.is_device_failing());
        output.pump(&status, &library);
        assert!(!status.is_device_failing());

        output.handle(want(Some(track), 1000, None), &library, &status);
        assert!(status.is_loading());
        status.set_device_failing(true);
        output.handle(want(None, 1000, None), &library, &status);
        assert!(!status.is_loading());
        assert!(!status.is_device_failing());

        output.handle(want(Some(track), 1000, None), &library, &status);
        assert!(status.is_loading());
        output.handle(Command::Loaded(track, clip(), None), &library, &status);
        assert!(!status.is_loading());

        let other = Track::from("M3S5hhvpDDg");
        output.handle(want(Some(other), 1000, None), &library, &status);
        assert!(status.is_loading());
        output.handle(Command::Failed(other, None), &library, &status);
        assert!(!status.is_loading());
        assert!(status.is_track_failing());
        assert_eq!(
            status.take_failed_track_id(),
            Some(crate::music::VideoId::new("M3S5hhvpDDg"))
        );
        assert_eq!(status.take_failed_track_id(), None);
    }

    #[test]
    fn zero_dead_air_crossfade_keeps_outgoing_active_until_loaded_and_fades_on_failure() {
        let (library, jobs) = channel();
        let status = Status::default();
        let mut output = offline();
        let first = Track::from("so2jp2gtVnk");
        let second = Track::from("M3S5hhvpDDg");
        let third = Track::from("0-jvmh_lMXI");

        output.handle(
            want(Some(first), super::super::director::FADE_IN_MS, None),
            &library,
            &status,
        );
        output.handle(Command::Loaded(first, clip(), None), &library, &status);
        let _ = jobs.try_iter().count();
        assert!(output.mixer.is_active(first));

        output.handle(
            want(Some(second), super::super::director::CROSSFADE_MS, None),
            &library,
            &status,
        );
        assert!(output.mixer.is_active(first));
        assert!(status.is_loading());
        assert!(matches!(jobs.try_recv(), Ok(Job::Need(need, _)) if need == second));

        output.handle(Command::Loaded(second, clip(), None), &library, &status);
        assert!(!status.is_loading());
        assert!(!output.mixer.is_active(first));
        assert!(output.mixer.is_active(second));
        assert_eq!(output.mixer.playing(), Some(second));

        output.handle(
            want(Some(third), super::super::director::CROSSFADE_MS, None),
            &library,
            &status,
        );
        assert!(output.mixer.is_active(second));
        output.handle(Command::Failed(third, None), &library, &status);
        assert!(!output.mixer.is_active(second));
        assert!(status.is_track_failing());
    }

    #[test]
    fn follow_up_command_warms_next_track_and_triggers_early_crossfade() {
        let (library, jobs) = channel();
        let status = Status::default();
        let mut output = offline();
        let first = Track::from("so2jp2gtVnk");
        let second = Track::from("M3S5hhvpDDg");

        let long_clip = Arc::new(Clip::new(&vec![2000; 240_000 * CHANNELS]).expect("5s loud clip"));
        output.handle(
            want(Some(first), super::super::director::FADE_IN_MS, None),
            &library,
            &status,
        );
        output.handle(Command::Loaded(first, long_clip, None), &library, &status);
        let _ = jobs.try_iter().count();

        output.handle(Command::FollowUp(first, Some(second)), &library, &status);
        assert!(matches!(jobs.try_recv(), Ok(Job::Warm(warm)) if warm == second));

        let mut buffer = vec![0i16; 120_000 * CHANNELS];
        let finished = output.mixer.render(&mut buffer);
        assert_eq!(finished, Some(first));
        assert!(output.mixer.is_active(first));

        output.on_track_finished(first, &library, &status);
        assert_eq!(status.follow_up_track_id(), Some(second.id));
        assert!(output.mixer.is_active(first));
        assert!(matches!(jobs.try_recv(), Ok(Job::Need(need, _)) if need == second));

        output.handle(Command::Loaded(second, clip(), None), &library, &status);
        assert_eq!(output.mixer.playing(), Some(second));
        assert!(!output.mixer.is_active(first));
    }

    #[test]
    fn follow_up_none_cancels_pending_crossfade_so_track_keeps_looping() {
        let (library, jobs) = channel();
        let status = Status::default();
        let mut output = offline();
        let first = Track::from("yVXwqsJHHFA");
        let second = Track::from("BR9LWCpVnzs");

        let long_clip = Arc::new(Clip::new(&vec![2000; 240_000 * CHANNELS]).expect("5s loud clip"));
        output.handle(
            want(
                Some(first),
                super::super::director::FADE_IN_MS,
                Some(second),
            ),
            &library,
            &status,
        );
        output.handle(Command::Loaded(first, long_clip, None), &library, &status);
        let _ = jobs.try_iter().count();

        output.handle(Command::FollowUp(first, None), &library, &status);
        assert!(output.pending_follow_up.is_none());
        assert!(jobs.try_recv().is_err());

        let mut buffer = vec![0i16; 180_000 * CHANNELS];
        assert_eq!(output.mixer.render(&mut buffer), None);
        assert!(output.mixer.is_active(first));
    }

    #[test]
    fn failed_looping_pool_track_with_follow_up_reports_failure_and_fades_stale_audio() {
        let (library, jobs) = channel();
        let status = Status::default();
        let mut output = offline();
        let stale = Track::from("so2jp2gtVnk");
        let failed = Track::from("M3S5hhvpDDg");
        let follow_up = Track::from("0-jvmh_lMXI");

        output.handle(
            want(Some(stale), super::super::director::FADE_IN_MS, None),
            &library,
            &status,
        );
        output.handle(Command::Loaded(stale, clip(), None), &library, &status);
        let _ = jobs.try_iter().count();
        assert!(output.mixer.is_active(stale));

        output.handle(
            want(
                Some(failed),
                super::super::director::CROSSFADE_MS,
                Some(follow_up),
            ),
            &library,
            &status,
        );
        let _ = jobs.try_iter().count();

        output.handle(Command::Failed(failed, None), &library, &status);
        assert_eq!(status.follow_up_track_id(), None);
        assert!(output.pending_follow_up.is_none());
        assert!(status.is_track_failing());
        assert_eq!(status.take_failed_track_id(), Some(failed.id));
        assert!(!output.mixer.is_active(stale));
        assert!(jobs.try_recv().is_err());
    }

    #[test]
    fn cutscene_warm_keeps_output_awake_and_clears_on_play_or_plain_stop() {
        let (library, jobs) = channel();
        let status = Status::default();
        let mut output = Output::new();
        let incoming = Track::from("aCu93MKq7ec");

        assert!(output.wait().is_none());
        output.handle(
            Command::Want(Cue {
                track: None,
                fade_ms: super::super::director::CUTSCENE_FADE_OUT_MS,
                follow_up: None,
                warm: Some(incoming),
            }),
            &library,
            &status,
        );
        assert!(output.is_cutscene_warm);
        assert_eq!(output.wait(), Some(Duration::ZERO));
        assert!(matches!(jobs.try_recv(), Ok(Job::Warm(warm)) if warm == incoming));

        output.handle(
            want(Some(incoming), super::super::director::FADE_IN_MS, None),
            &library,
            &status,
        );
        assert!(!output.is_cutscene_warm);
        let _ = jobs.try_iter().count();

        output.handle(
            Command::Want(Cue {
                track: None,
                fade_ms: super::super::director::LEAVE_FADE_MS,
                follow_up: None,
                warm: None,
            }),
            &library,
            &status,
        );
        assert!(!output.is_cutscene_warm);
        assert!(output.wait().is_none());
    }

    #[test]
    fn stale_failed_command_for_older_request_does_not_fail_replacement_load() {
        let (library, jobs) = channel();
        let status = Status::default();
        let mut output = offline();
        let track = Track::from("so2jp2gtVnk");

        output.handle(want(Some(track), 500, None), &library, &status);
        let Ok(Job::Need(_, Some(first_req))) = jobs.try_recv() else {
            panic!("first request should carry id");
        };
        output.handle(want(None, 500, None), &library, &status);
        output.handle(want(Some(track), 500, None), &library, &status);
        let Ok(Job::Need(_, Some(second_req))) = jobs.try_recv() else {
            panic!("second request should carry id");
        };
        assert_ne!(first_req, second_req);

        output.handle(Command::Failed(track, Some(first_req)), &library, &status);
        assert!(status.is_loading());
        assert!(!status.is_track_failing());
        assert!(output.pending.is_some());

        output.handle(
            Command::Loaded(track, clip(), Some(second_req)),
            &library,
            &status,
        );
        assert_eq!(output.mixer.playing(), Some(track));
        assert!(!status.is_track_failing());
    }
}
