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
use output::Command;
pub(crate) use pcm::DEFAULT_VOLUME;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const CHECK_START_LIMIT: Duration = Duration::from_secs(30);
const CHECK_POLL: Duration = Duration::from_millis(1);

#[derive(Default)]
pub(crate) struct Status {
    is_track_failing: AtomicBool,
    is_device_failing: AtomicBool,
    has_played: AtomicBool,
}

impl Status {
    pub(crate) fn set_track_failing(&self, is_failing: bool) {
        self.is_track_failing.store(is_failing, Ordering::Relaxed);
    }

    pub(crate) fn set_device_failing(&self, is_failing: bool) {
        self.is_device_failing.store(is_failing, Ordering::Relaxed);
    }

    pub(crate) fn is_failing(&self) -> bool {
        self.is_track_failing.load(Ordering::Relaxed)
            || self.is_device_failing.load(Ordering::Relaxed)
    }

    pub(crate) fn set_played(&self) {
        self.has_played.store(true, Ordering::Relaxed);
    }

    pub(crate) fn has_played(&self) -> bool {
        self.has_played.load(Ordering::Relaxed)
    }
}

struct Engine {
    audio: Sender<Command>,
    library: Sender<Job>,
}

impl Engine {
    fn start(status: &Arc<Status>) -> Option<Engine> {
        if cfg!(test) {
            return None;
        }
        match Engine::spawn(status) {
            Ok((engine, _threads)) => Some(engine),
            Err(error) => {
                tracing::warn!("old music threads didn't start: {error}");
                None
            }
        }
    }

    fn spawn(status: &Arc<Status>) -> std::io::Result<(Engine, [JoinHandle<()>; 2])> {
        let (audio, audio_receiver) = channel();
        let (library, library_receiver) = channel();
        let (from_output, to_library, to_audio) = (library.clone(), library.clone(), audio.clone());
        let status = Arc::clone(status);
        let output = std::thread::Builder::new()
            .name("ehud-music-out".into())
            .spawn(move || output::run(&audio_receiver, &from_output, &status))?;
        let library_thread = std::thread::Builder::new()
            .name("ehud-music-lib".into())
            .spawn(move || library::run(&library_receiver, &to_library, &to_audio))?;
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
        let Some(audio) = self.engine().map(|engine| engine.audio.clone()) else {
            return;
        };
        self.set_volume(volume);
        if let Some(cue) = cue {
            if cue.track.is_none() {
                self.status.set_track_failing(false);
            }
            let _ = audio.send(Command::Want(cue.track, cue.fade_ms, cue.follow_up));
        }
    }

    pub(crate) fn set_volume(&mut self, volume: u8) {
        if let Some(engine) = &self.engine
            && self.sent_volume != Some(volume)
        {
            self.sent_volume = Some(volume);
            let _ = engine.audio.send(Command::Gain(pcm::gain(volume)));
        }
    }

    #[cfg(test)]
    pub(crate) fn track(&self) -> Option<&'static str> {
        self.director.track().map(|track| track.id)
    }

    pub(crate) fn is_failing(&self) -> bool {
        self.status.is_failing()
    }
}

fn check_track(directory: &Path, track: tracks::Track) {
    let was_cached = fetch::is_media(&fetch::cached(directory, track.id));
    let asked = Instant::now();
    let path = match fetch::fetch(directory, track.id, &fetch::Cancel::default()) {
        Ok(path) => path,
        Err(error) => {
            crate::console::complain(format_args!("{}: fetch failed: {error}", track.id));
            return;
        }
    };
    let bytes = std::fs::metadata(&path).map_or(0, |metadata| metadata.len());
    let clip = pcm::Clip::default();
    let mut first_audio = None;
    let filled = library::fill(
        &path,
        track,
        &clip,
        || true,
        || first_audio = Some(asked.elapsed()),
    );
    let (secs, loop_start, loop_start_secs) = {
        let body = clip.read();
        (body.secs(), body.loop_start(), body.loop_start_secs())
    };
    match filled {
        Ok(()) => crate::console::say(format_args!(
            "{} (start={}ms): {bytes} bytes, {secs:.2} s, loop_start {loop_start_secs:.2} s (frame {loop_start}), {}, first audio after {} ms, all decoded after {:.2} s",
            track.id,
            track.start_ms,
            if was_cached {
                "from cache"
            } else {
                "downloaded"
            },
            first_audio.map_or(0, |elapsed| elapsed.as_millis()),
            asked.elapsed().as_secs_f32()
        )),
        Err(error) => crate::console::complain(format_args!("{}: {error}", track.id)),
    }
}

fn check_start(track: tracks::Track) {
    let status = Arc::new(Status::default());
    let (engine, _threads) = match Engine::spawn(&status) {
        Ok(spawned) => spawned,
        Err(error) => {
            crate::console::complain(format_args!("music threads didn't start: {error}"));
            return;
        }
    };
    let _ = engine.audio.send(Command::Gain(0.0));
    let asked = Instant::now();
    let _ = engine
        .audio
        .send(Command::Want(Some(track), director::FADE_IN_MS, None));
    while !status.has_played() && !status.is_failing() && asked.elapsed() < CHECK_START_LIMIT {
        std::thread::sleep(CHECK_POLL);
    }
    if status.has_played() {
        crate::console::say(format_args!(
            "{} (start={}ms): first audio frame reached the output {} ms after the request (muted)",
            track.id,
            track.start_ms,
            asked.elapsed().as_millis()
        ));
    } else {
        crate::console::complain(format_args!(
            "{}: music didn't start within {} s",
            track.id,
            CHECK_START_LIMIT.as_secs()
        ));
    }
}

fn resolve_check_tracks(args: impl Iterator<Item = String>) -> Vec<tracks::Track> {
    let wanted: Vec<String> = args.collect();
    if wanted.is_empty() {
        return [tracks::track_for("Corus", 1), tracks::track_for("Corus", 2)]
            .into_iter()
            .flatten()
            .collect();
    }
    let mut out = Vec::new();
    let mut index = 0;
    while index < wanted.len() {
        let argument = &wanted[index];
        if let Some(track) = tracks::named(argument) {
            out.push(track);
            index += 1;
        } else if let Some(track) = tracks::track_by_id(argument) {
            out.push(track);
            index += 1;
        } else if let Some((boss, phase_text)) = argument.split_once(':')
            && let Ok(phase) = phase_text.parse::<u32>()
            && let Some(track) = tracks::track_for(boss, phase)
        {
            out.push(track);
            index += 1;
        } else if index + 1 < wanted.len()
            && let Ok(phase) = wanted[index + 1].parse::<u32>()
            && let Some(track) = tracks::track_for(argument, phase)
        {
            out.push(track);
            index += 2;
        } else {
            if let Some(track) = tracks::track_for(
                crate::game::run::base_name(argument),
                crate::game::run::phase_number(argument),
            ) {
                out.push(track);
            }
            index += 1;
        }
    }
    out
}

pub(crate) fn check(args: impl Iterator<Item = String>) {
    let list = resolve_check_tracks(args);
    let _apartment = com::Apartment::enter();
    let Some(directory) = fetch::cache_directory() else {
        crate::console::complain(format_args!("no APPDATA folder"));
        return;
    };
    match decode::MediaFoundation::start() {
        Ok(_media) => {
            for track in &list {
                check_track(&directory, *track);
            }
        }
        Err(error) => crate::console::complain(format_args!("decoder: {error}")),
    }
    match output::probe_device() {
        Ok(frames) => crate::console::say(format_args!("audio output ok, {frames} frame buffer")),
        Err(error) => crate::console::complain(format_args!("audio output: {error}")),
    }
    if let Some(track) = list.first() {
        check_start(*track);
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
        while threads.iter().any(|thread| !thread.is_finished()) {
            assert!(Instant::now() < deadline, "music threads kept running");
            std::thread::yield_now();
        }
        for thread in threads {
            thread.join().expect("music threads exit without panicking");
        }
    }

    #[test]
    fn resolve_check_tracks_supports_ids_boss_phases_and_named_zones() {
        let resolved = resolve_check_tracks(
            [
                "j4xCb_OU_lM",
                "Corus:2",
                "JimBringerPhase3",
                "Corus",
                "1",
                "Lobby",
                "intermission",
                "BRINGER",
                "jim-ending",
                "End-Of-Time",
            ]
            .into_iter()
            .map(String::from),
        );
        assert_eq!(
            resolved,
            vec![
                tracks::track_for("JimBringer", 1).expect("Jim P1"),
                tracks::track_for("Corus", 2).expect("Corus P2"),
                tracks::track_for("JimBringer", 3).expect("Jim P3"),
                tracks::track_for("Corus", 1).expect("Corus P1"),
                tracks::LOBBY,
                tracks::INTERMISSION[0],
                tracks::BRINGER_DESERT,
                tracks::JIM_ENDING,
                tracks::END_OF_TIME,
            ]
        );
    }
}
