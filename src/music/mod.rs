mod com;
mod decode;
mod director;
mod fetch;
mod library;
mod mixer;
mod output;
mod pcm;
mod pipe;
mod resolve;
mod tracks;

use director::Director;
pub(crate) use director::Scene;
use library::Job;
use output::Cmd;
pub(crate) use pcm::DEFAULT_VOLUME;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const CHECK_TRACKS: [&str; 2] = ["lhuJa0xypYc", "y-aXXWtoQYc"];
const CHECK_START_LIMIT: Duration = Duration::from_secs(30);
const CHECK_POLL: Duration = Duration::from_millis(1);

#[derive(Default)]
pub(crate) struct Status {
    track: AtomicBool,
    device: AtomicBool,
    played: AtomicBool,
}

impl Status {
    pub(crate) fn set_track_failing(&self, is_failing: bool) {
        self.track.store(is_failing, Ordering::Relaxed);
    }

    pub(crate) fn set_device_failing(&self, is_failing: bool) {
        self.device.store(is_failing, Ordering::Relaxed);
    }

    pub(crate) fn is_failing(&self) -> bool {
        self.track.load(Ordering::Relaxed) || self.device.load(Ordering::Relaxed)
    }

    pub(crate) fn set_played(&self) {
        self.played.store(true, Ordering::Relaxed);
    }

    pub(crate) fn has_played(&self) -> bool {
        self.played.load(Ordering::Relaxed)
    }
}

struct Engine {
    audio: Sender<Cmd>,
    library: Sender<Job>,
}

impl Engine {
    fn start(status: &Arc<Status>) -> Option<Engine> {
        if cfg!(test) {
            return None;
        }
        match Engine::spawn(status) {
            Ok((engine, _threads)) => Some(engine),
            Err(e) => {
                tracing::warn!("boss music threads didn't start: {e}");
                None
            }
        }
    }

    fn spawn(status: &Arc<Status>) -> std::io::Result<(Engine, [JoinHandle<()>; 2])> {
        let (audio, audio_rx) = channel();
        let (library, library_rx) = channel();
        let (from_output, to_library, to_audio) = (library.clone(), library.clone(), audio.clone());
        let status = Arc::clone(status);
        let output = std::thread::Builder::new()
            .name("ehud-music-out".into())
            .spawn(move || output::run(&audio_rx, &from_output, &status))?;
        let library_thread = std::thread::Builder::new()
            .name("ehud-music-lib".into())
            .spawn(move || library::run(&library_rx, &to_library, &to_audio))?;
        Ok((Engine { audio, library }, [output, library_thread]))
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.library.send(Job::Quit);
    }
}

#[derive(Default)]
pub(crate) struct Player {
    director: Director,
    engine: Option<Engine>,
    has_started: bool,
    is_enabled: bool,
    sent_volume: Option<u8>,
    status: Arc<Status>,
}

impl Player {
    fn engine(&mut self) -> Option<&Engine> {
        if !self.has_started {
            self.has_started = true;
            self.engine = Engine::start(&self.status);
            if let Some(engine) = &self.engine {
                self.is_enabled = true;
                let _ = engine.library.send(Job::Resume);
            }
        }
        self.engine.as_ref()
    }

    pub(crate) fn set_enabled(&mut self, is_enabled: bool) {
        if let Some(engine) = &self.engine
            && self.is_enabled != is_enabled
        {
            self.is_enabled = is_enabled;
            let _ = engine
                .library
                .send(if is_enabled { Job::Resume } else { Job::Pause });
        }
    }

    pub(crate) fn drive(&mut self, scene: &Scene, volume: u8) {
        let cue = self.director.update(scene);
        if !scene.is_wanted && !self.has_started {
            return;
        }
        let Some(audio) = self.engine().map(|e| e.audio.clone()) else {
            return;
        };
        self.set_volume(volume);
        if let Some(cue) = cue {
            if cue.track.is_none() {
                self.status.set_track_failing(false);
            }
            let _ = audio.send(Cmd::Want(cue.track, cue.fade_ms));
        }
    }

    pub(crate) fn set_volume(&mut self, volume: u8) {
        if let Some(engine) = &self.engine
            && self.sent_volume != Some(volume)
        {
            self.sent_volume = Some(volume);
            let _ = engine.audio.send(Cmd::Gain(pcm::gain(volume)));
        }
    }

    #[cfg(test)]
    pub(crate) fn track(&self) -> Option<&'static str> {
        self.director.track()
    }

    pub(crate) fn is_failing(&self) -> bool {
        self.status.is_failing()
    }
}

fn check_track(dir: &Path, id: tracks::VideoId) {
    let was_cached = fetch::is_media(&fetch::cached(dir, id));
    let asked = Instant::now();
    let path = match fetch::fetch(dir, id, &fetch::Cancel::default()) {
        Ok(path) => path,
        Err(e) => {
            crate::console::complain(format_args!("{id}: fetch failed: {e}"));
            return;
        }
    };
    let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
    let clip = pcm::Clip::default();
    let mut first_audio = None;
    let filled = library::fill(
        &path,
        &clip,
        || true,
        || first_audio = Some(asked.elapsed()),
    );
    let (secs, loop_start) = {
        let body = clip.read();
        (body.secs(), body.loop_start())
    };
    match filled {
        Ok(()) => crate::console::say(format_args!(
            "{id}: {bytes} bytes, {secs:.1} s, loop at frame {loop_start}, {}, first audio after {} ms, all decoded after {:.1} s",
            if was_cached {
                "from cache"
            } else {
                "downloaded"
            },
            first_audio.map_or(0, |t| t.as_millis()),
            asked.elapsed().as_secs_f32()
        )),
        Err(e) => crate::console::complain(format_args!("{id}: {e}")),
    }
}

fn check_start(id: tracks::VideoId) {
    let status = Arc::new(Status::default());
    let (engine, _threads) = match Engine::spawn(&status) {
        Ok(spawned) => spawned,
        Err(e) => {
            crate::console::complain(format_args!("music threads didn't start: {e}"));
            return;
        }
    };
    let _ = engine.audio.send(Cmd::Gain(0.0));
    let asked = Instant::now();
    let _ = engine.audio.send(Cmd::Want(Some(id), director::FADE_IN_MS));
    while !status.has_played() && !status.is_failing() && asked.elapsed() < CHECK_START_LIMIT {
        std::thread::sleep(CHECK_POLL);
    }
    if status.has_played() {
        crate::console::say(format_args!(
            "{id}: first audio frame reached the output {} ms after the request (muted)",
            asked.elapsed().as_millis()
        ));
    } else {
        crate::console::complain(format_args!(
            "{id}: music didn't start within {} s",
            CHECK_START_LIMIT.as_secs()
        ));
    }
}

pub(crate) fn check(args: impl Iterator<Item = String>) {
    let wanted: Vec<String> = args.collect();
    let ids: Vec<&'static str> = if wanted.is_empty() {
        CHECK_TRACKS.to_vec()
    } else {
        tracks::all()
            .into_iter()
            .filter(|id| wanted.iter().any(|w| w == id))
            .collect()
    };
    let _apartment = com::Apartment::enter();
    let Some(dir) = fetch::cache_dir() else {
        crate::console::complain(format_args!("no APPDATA folder"));
        return;
    };
    match decode::MediaFoundation::start() {
        Ok(_media) => {
            for id in &ids {
                check_track(&dir, id);
            }
        }
        Err(e) => crate::console::complain(format_args!("decoder: {e}")),
    }
    match output::probe_device() {
        Ok(frames) => crate::console::say(format_args!("audio output ok, {frames} frame buffer")),
        Err(e) => crate::console::complain(format_args!("audio output: {e}")),
    }
    if let Some(id) = ids.first() {
        check_start(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropping_the_engine_stops_both_music_threads() {
        let status = Arc::new(Status::default());
        let (engine, threads) = Engine::spawn(&status).expect("threads can start in tests");
        drop(engine);
        let deadline = Instant::now() + Duration::from_mins(1);
        while threads.iter().any(|t| !t.is_finished()) {
            assert!(Instant::now() < deadline, "music threads kept running");
            std::thread::yield_now();
        }
        for thread in threads {
            thread.join().expect("music threads exit without panicking");
        }
    }
}
