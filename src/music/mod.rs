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
mod titles;
mod tracks;

use director::Director;
pub(crate) use director::Scene;
use library::Job;
use output::Command;
pub(crate) use pcm::DEFAULT_VOLUME;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
pub(crate) use titles::track_info;
pub(crate) use tracks::Track;

const CHECK_START_LIMIT: Duration = Duration::from_secs(30);
const CHECK_POLL: Duration = Duration::from_millis(1);

pub(crate) struct Status {
    is_track_failing: AtomicBool,
    is_device_failing: AtomicBool,
    has_played: AtomicBool,
    follow_up_track_index: AtomicUsize,
}

impl Default for Status {
    fn default() -> Self {
        Status {
            is_track_failing: AtomicBool::new(false),
            is_device_failing: AtomicBool::new(false),
            has_played: AtomicBool::new(false),
            follow_up_track_index: AtomicUsize::new(usize::MAX),
        }
    }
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

    pub(crate) fn set_follow_up_track(&self, track: Option<Track>) {
        let index = track
            .and_then(|value| tracks::index_of(value.id))
            .unwrap_or(usize::MAX);
        self.follow_up_track_index.store(index, Ordering::Relaxed);
    }

    pub(crate) fn follow_up_track_id(&self) -> Option<&'static str> {
        let index = self.follow_up_track_index.load(Ordering::Relaxed);
        if index == usize::MAX {
            None
        } else {
            tracks::id_by_index(index)
        }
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
        if is_enabled {
            let _ = self.engine();
            if let Some(engine) = &self.engine
                && !self.is_enabled
            {
                self.is_enabled = true;
                let _ = engine.library.send(Job::Resume);
            }
        } else if let Some(engine) = &self.engine
            && self.is_enabled
        {
            self.is_enabled = false;
            let _ = engine.library.send(Job::Pause);
        }
    }

    pub(crate) fn drive(&mut self, scene: &Scene, volume: u8) {
        let cue = self.director.update(scene);
        if cue.is_some() {
            self.status.set_follow_up_track(None);
            self.status.set_track_failing(false);
        }
        if !scene.is_wanted && !self.has_started {
            return;
        }
        let Some(audio) = self.engine().map(|engine| engine.audio.clone()) else {
            return;
        };
        self.set_volume(volume);
        if let Some(cue) = cue {
            let _ = audio.send(Command::Want(cue));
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

    pub(crate) fn active_track(&self) -> Option<Track> {
        let directed = self.director.active_track()?;
        if let Some(follow_up) = self.director.follow_up()
            && self.status.follow_up_track_id() == Some(follow_up.id)
        {
            return Some(follow_up);
        }
        Some(directed)
    }

    pub(crate) fn can_reroll(&self) -> bool {
        self.director.can_reroll()
    }

    pub(crate) fn reroll(&mut self) -> bool {
        let Some(cue) = self.director.reroll() else {
            return false;
        };
        self.status.set_follow_up_track(None);
        self.status.set_track_failing(false);
        if let Some(audio) = self.engine().map(|engine| engine.audio.clone()) {
            let _ = audio.send(Command::Want(cue));
        }
        true
    }

    #[cfg(test)]
    pub(crate) fn track(&self) -> Option<&'static str> {
        self.active_track().map(|track| track.id)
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
    let _ = engine.audio.send(Command::Want(director::Cue::new(
        track,
        director::FADE_IN_MS,
    )));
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

    #[test]
    fn player_active_track_tracks_rerolls_silencing_and_end_of_time_chain() {
        let mut state = crate::game::state::GameState::default();
        let mut seconds = 0u64;
        let feed =
            |game_state: &mut crate::game::state::GameState, clock: &mut u64, message: &str| {
                *clock += 1;
                let raw = format!(
                    "2026.11.30 18:{:02}:{:02} Debug      -  {message}",
                    *clock / 60 % 60,
                    *clock % 60
                );
                game_state.feed(&raw);
            };
        feed(
            &mut state,
            &mut seconds,
            "[Behaviour] Entering Room: Ecliptica",
        );
        feed(
            &mut state,
            &mut seconds,
            "[Behaviour] Joining wrld_1:1~hidden(usr_1)~region(use)",
        );
        let mut player = Player::default();
        assert_eq!(player.active_track(), None);
        assert!(!player.can_reroll());
        assert!(!player.reroll());

        player.drive(&Scene::of(&state, true), DEFAULT_VOLUME);
        assert_eq!(player.active_track(), Some(tracks::LOBBY));
        assert!(!player.can_reroll());

        player.status.set_track_failing(true);
        assert!(player.is_failing());

        feed(&mut state, &mut seconds, "ECLIPTICA - now in intermission");
        player.drive(&Scene::of(&state, true), DEFAULT_VOLUME);
        assert!(!player.is_failing());
        let first = player.active_track().expect("intermission track");
        assert!(player.can_reroll());
        assert!(player.reroll());
        let second = player.active_track().expect("rerolled track");
        assert_ne!(first, second);

        player.drive(&Scene::of(&state, false), DEFAULT_VOLUME);
        assert_eq!(player.active_track(), None);
        assert!(!player.can_reroll());

        feed(
            &mut state,
            &mut seconds,
            "ECLIPTICA - now in stage: Stage_Bringer on phase: 0.9 as class: Blade",
        );
        feed(
            &mut state,
            &mut seconds,
            "ECLIPTICA - now fighting boss: JimBringerPhase3(Clone) on phase: 0.9",
        );
        feed(
            &mut state,
            &mut seconds,
            "Boss JimBringerPhase3 dead, personal damage dealt: ",
        );
        player.drive(&Scene::of(&state, true), DEFAULT_VOLUME);
        assert_eq!(player.active_track(), Some(tracks::JIM_ENDING));
        assert!(!player.can_reroll());

        player.status.set_follow_up_track(Some(tracks::END_OF_TIME));
        assert_eq!(player.active_track(), Some(tracks::END_OF_TIME));
        assert!(!player.can_reroll());

        feed(
            &mut state,
            &mut seconds,
            "ECLIPTICA - now in stage: Stage_Gilgamesh on phase: 1.0 as class: Blade",
        );
        player.drive(&Scene::of(&state, true), DEFAULT_VOLUME);
        assert_eq!(player.active_track(), None);
    }

    #[test]
    fn stale_status_cannot_override_director_active_track_while_follow_up_chains() {
        let mut state = crate::game::state::GameState::default();
        let mut seconds = 0u64;
        let feed =
            |game_state: &mut crate::game::state::GameState, clock: &mut u64, message: &str| {
                *clock += 1;
                let raw = format!(
                    "2026.11.30 18:{:02}:{:02} Debug      -  {message}",
                    *clock / 60 % 60,
                    *clock % 60
                );
                game_state.feed(&raw);
            };
        feed(
            &mut state,
            &mut seconds,
            "[Behaviour] Entering Room: Ecliptica",
        );
        feed(
            &mut state,
            &mut seconds,
            "[Behaviour] Joining wrld_1:1~hidden(usr_1)~region(use)",
        );
        feed(&mut state, &mut seconds, "ECLIPTICA - now in intermission");
        let mut player = Player::default();
        player.drive(&Scene::of(&state, true), DEFAULT_VOLUME);
        assert_eq!(player.active_track(), Some(tracks::INTERMISSION[0]));

        player.status.set_follow_up_track(Some(tracks::END_OF_TIME));
        assert_eq!(player.active_track(), Some(tracks::INTERMISSION[0]));

        assert!(player.reroll());
        assert_eq!(player.status.follow_up_track_id(), None);
        assert_eq!(player.active_track(), Some(tracks::INTERMISSION[1]));
        player
            .status
            .set_follow_up_track(Some(tracks::INTERMISSION[0]));
        assert_eq!(player.active_track(), Some(tracks::INTERMISSION[1]));

        assert!(player.reroll());
        assert_eq!(player.status.follow_up_track_id(), None);
        assert_eq!(player.active_track(), Some(tracks::INTERMISSION[2]));

        feed(
            &mut state,
            &mut seconds,
            "ECLIPTICA - now in stage: Stage_Bringer on phase: 0.9 as class: Blade",
        );
        feed(
            &mut state,
            &mut seconds,
            "ECLIPTICA - now fighting boss: JimBringerPhase3(Clone) on phase: 0.9",
        );
        feed(
            &mut state,
            &mut seconds,
            "Boss JimBringerPhase3 dead, personal damage dealt: ",
        );
        player.drive(&Scene::of(&state, true), DEFAULT_VOLUME);
        assert_eq!(player.active_track(), Some(tracks::JIM_ENDING));

        player.status.set_follow_up_track(Some(tracks::LOBBY));
        assert_eq!(player.active_track(), Some(tracks::JIM_ENDING));

        player.status.set_follow_up_track(Some(tracks::END_OF_TIME));
        assert_eq!(player.active_track(), Some(tracks::END_OF_TIME));

        feed(
            &mut state,
            &mut seconds,
            "ECLIPTICA - now in stage: Stage_Gilgamesh on phase: 1.0 as class: Blade",
        );
        player.drive(&Scene::of(&state, true), DEFAULT_VOLUME);
        assert_eq!(player.status.follow_up_track_id(), None);
        assert_eq!(player.active_track(), None);

        player.status.set_follow_up_track(Some(tracks::END_OF_TIME));
        assert_eq!(player.active_track(), None);
    }
}
