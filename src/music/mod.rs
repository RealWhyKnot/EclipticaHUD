mod catalog;
mod check;
mod com;
mod compress;
mod decode;
mod director;
mod fetch;
mod id;
mod library;
mod mixer;
mod output;
mod pcm;
mod pipe;
mod resolve;
mod scene;
mod status;
mod timing;
mod titles;
mod tracks;

pub(crate) use check::check;
use director::{Director, PoolUpdate};
pub(crate) use id::VideoId;
use library::Job;
use output::Command;
pub(crate) use pcm::DEFAULT_VOLUME;
pub(crate) use scene::Scene;
use status::Status;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;
pub(crate) use titles::{TrackOrigin, track_info};
pub(crate) use tracks::Track;

struct Engine {
    audio: Sender<Command>,
    library: Sender<Job>,
}

impl Engine {
    fn start(status: &Arc<Status>) -> Option<Engine> {
        if cfg!(test) {
            return None;
        }
        Self::start_with(status, Engine::spawn)
    }

    fn start_with(
        status: &Arc<Status>,
        spawn: impl FnOnce(&Arc<Status>) -> std::io::Result<(Engine, [JoinHandle<()>; 2])>,
    ) -> Option<Engine> {
        match spawn(status) {
            Ok((engine, _threads)) => Some(engine),
            Err(error) => {
                tracing::warn!("old music threads didn't start: {error}");
                status.set_device_failing(true);
                None
            }
        }
    }

    fn spawn(status: &Arc<Status>) -> std::io::Result<(Engine, [JoinHandle<()>; 2])> {
        let (audio, audio_receiver) = channel();
        let (library, library_receiver) = channel();
        let (from_output, to_library, to_audio) = (library.clone(), library.clone(), audio.clone());
        let output_status = Arc::clone(status);
        let library_status = Arc::clone(status);
        let output = std::thread::Builder::new()
            .name("ehud-music-out".into())
            .spawn(move || output::run(&audio_receiver, &from_output, &output_status))?;
        let library_thread = std::thread::Builder::new()
            .name("ehud-music-lib".into())
            .spawn(move || {
                library::run(&library_receiver, &to_library, &to_audio, &library_status);
            })?;
        catalog::spawn_refresh(library.clone());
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
    is_muted: bool,
    sent_volume: Option<u8>,
    status: Arc<Status>,
}

impl Player {
    pub(crate) fn new() -> Player {
        let player = Player::default();
        player.refresh_cache_size();
        player
    }

    pub(crate) fn refresh_cache_size(&self) {
        if self.engine.is_some() || cfg!(test) {
            return;
        }
        let status = Arc::clone(&self.status);
        let _ = std::thread::Builder::new()
            .name("ehud-music-scan".into())
            .spawn(move || {
                if let Some(directory) = fetch::cache_directory() {
                    status.set_cache_bytes(fetch::cache_size_bytes(&directory));
                }
            });
    }

    fn engine(&mut self) -> Option<&Engine> {
        if !self.has_started {
            self.has_started = true;
            self.engine = Engine::start(&self.status);
            if let Some(engine) = &self.engine {
                self.is_enabled = true;
                let _ = engine.library.send(Job::SetRedoneStageMusic(
                    self.director.is_redone_stage_music_enabled(),
                ));
                let _ = engine.library.send(Job::Resume);
            }
        }
        self.engine.as_ref()
    }

    pub(crate) fn set_redone_stage_music(&mut self, is_enabled: bool) {
        if let Some(engine) = &self.engine {
            let _ = engine.library.send(Job::SetRedoneStageMusic(is_enabled));
        }
        let update = self.director.set_redone_stage_music(is_enabled);
        match update {
            PoolUpdate::None => {}
            PoolUpdate::Cue(cue) => {
                self.status.set_follow_up_track(None);
                self.status.set_track_failing(false);
                self.status.set_failed_track(None);
                if !self.is_muted
                    && let Some(audio) = self.engine.as_ref().map(|engine| engine.audio.clone())
                {
                    let _ = audio.send(Command::Want(cue));
                }
            }
            PoolUpdate::FollowUp(current, next) => {
                if !self.is_muted
                    && let Some(audio) = self.engine.as_ref().map(|engine| engine.audio.clone())
                {
                    let _ = audio.send(Command::FollowUp(current, next));
                }
            }
        }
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
        let mut cue = None;
        let mut follow_up_command: Option<(Track, Option<Track>)> = None;
        match self.director.update_pool(scene) {
            PoolUpdate::Cue(next_cue) => {
                cue = Some(next_cue);
            }
            PoolUpdate::FollowUp(current, next) => {
                follow_up_command = Some((current, next));
            }
            PoolUpdate::None => {}
        }
        if cue.is_some() {
            self.status.set_follow_up_track(None);
            self.status.set_track_failing(false);
            self.status.set_failed_track(None);
        } else if !self.is_muted {
            if let Some(started_id) = self.status.follow_up_track_id()
                && let Some((current, next)) = self.director.accept_follow_up(started_id)
            {
                self.status.set_follow_up_track(None);
                follow_up_command = Some((current, Some(next)));
            }
            if let Some(failed_id) = self.status.take_failed_track_id()
                && let Some(reroll_cue) = self.director.skip_failed(failed_id)
            {
                self.status.set_follow_up_track(None);
                self.status.set_track_failing(false);
                follow_up_command = None;
                cue = Some(reroll_cue);
            }
        }
        if !scene.is_wanted && !self.has_started {
            return;
        }
        let Some(audio) = self.engine().map(|engine| engine.audio.clone()) else {
            return;
        };
        self.set_volume(volume);
        if self.is_muted {
            return;
        }
        if let Some(cue) = cue {
            let _ = audio.send(Command::Want(cue));
        } else if let Some((current, next)) = follow_up_command {
            let _ = audio.send(Command::FollowUp(current, next));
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

    pub(crate) fn is_muted(&self) -> bool {
        self.is_muted
    }

    pub(crate) fn set_muted(&mut self, muted: bool) {
        if self.is_muted == muted {
            return;
        }
        self.is_muted = muted;
        if muted {
            if let Some(engine) = &self.engine {
                let _ = engine.audio.send(Command::Want(director::Cue {
                    track: None,
                    fade_ms: director::LEAVE_FADE_MS,
                    follow_up: None,
                    warm: None,
                }));
            }
        } else if let Some(track) = self.director.active_track() {
            self.status.set_follow_up_track(None);
            self.status.set_track_failing(false);
            self.status.set_failed_track(None);
            if let Some(audio) = self.engine().map(|engine| engine.audio.clone()) {
                let _ = audio.send(Command::Want(director::Cue {
                    track: Some(track),
                    fade_ms: director::FADE_IN_MS,
                    follow_up: self.director.follow_up(),
                    warm: None,
                }));
            }
        }
    }

    pub(crate) fn toggle_muted(&mut self) -> bool {
        let next = !self.is_muted;
        self.set_muted(next);
        next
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
        self.status.set_failed_track(None);
        if !self.is_muted
            && let Some(audio) = self.engine().map(|engine| engine.audio.clone())
        {
            let _ = audio.send(Command::Want(cue));
        }
        true
    }

    pub(crate) fn is_failing(&self) -> bool {
        self.is_device_failing() || self.is_track_unavailable()
    }

    pub(crate) fn is_device_failing(&self) -> bool {
        !self.is_muted && self.status.is_device_failing()
    }

    pub(crate) fn is_track_unavailable(&self) -> bool {
        self.status.is_track_failing()
    }

    pub(crate) fn is_loading(&self) -> bool {
        !self.is_muted
            && self.active_track().is_some()
            && self.status.is_loading()
            && !self.is_failing()
    }

    pub(crate) fn cache_bytes(&self) -> u64 {
        self.status.cache_bytes()
    }

    pub(crate) fn clear_cache(&mut self) {
        self.status.set_cache_bytes(0);
        if let Some(engine) = &self.engine {
            let _ = engine.library.send(Job::ClearCache);
        } else if !cfg!(test) {
            let status = Arc::clone(&self.status);
            let _ = std::thread::Builder::new()
                .name("ehud-music-clear".into())
                .spawn(move || {
                    if let Some(directory) = fetch::cache_directory() {
                        let remaining = fetch::clear_cache_dir(&directory);
                        status.set_cache_bytes(remaining);
                    }
                });
        }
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
        let deadline = std::time::Instant::now() + std::time::Duration::from_mins(1);
        while threads.iter().any(|thread| !thread.is_finished()) {
            assert!(
                std::time::Instant::now() < deadline,
                "music threads kept running"
            );
            std::thread::yield_now();
        }
        for thread in threads {
            thread.join().expect("music threads exit without panicking");
        }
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
        assert_eq!(player.active_track(), Some(tracks::lobby()));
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
        assert_eq!(player.active_track(), Some(tracks::jim_ending()));
        assert!(!player.can_reroll());

        player
            .status
            .set_follow_up_track(Some(tracks::end_of_time()));
        assert_eq!(player.active_track(), Some(tracks::end_of_time()));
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
        assert_eq!(player.active_track(), Some(tracks::intermission()[0]));

        player
            .status
            .set_follow_up_track(Some(tracks::end_of_time()));
        assert_eq!(player.active_track(), Some(tracks::intermission()[0]));

        assert!(player.reroll());
        assert_eq!(player.status.follow_up_track_id(), None);
        assert_eq!(player.active_track(), Some(tracks::intermission()[1]));
        player
            .status
            .set_follow_up_track(Some(tracks::intermission()[0]));
        assert_eq!(player.active_track(), Some(tracks::intermission()[1]));

        assert!(player.reroll());
        assert_eq!(player.status.follow_up_track_id(), None);
        assert_eq!(player.active_track(), Some(tracks::intermission()[2]));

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
        assert_eq!(player.active_track(), Some(tracks::jim_ending()));

        player.status.set_follow_up_track(Some(tracks::lobby()));
        assert_eq!(player.active_track(), Some(tracks::jim_ending()));

        player
            .status
            .set_follow_up_track(Some(tracks::end_of_time()));
        assert_eq!(player.active_track(), Some(tracks::end_of_time()));

        feed(
            &mut state,
            &mut seconds,
            "ECLIPTICA - now in stage: Stage_Gilgamesh on phase: 1.0 as class: Blade",
        );
        player.drive(&Scene::of(&state, true), DEFAULT_VOLUME);
        assert_eq!(player.status.follow_up_track_id(), None);
        assert_eq!(player.active_track(), None);

        player
            .status
            .set_follow_up_track(Some(tracks::end_of_time()));
        assert_eq!(player.active_track(), None);
    }

    #[test]
    fn engine_start_failure_sets_device_failing_and_player_ux_apis_work() {
        let status = Arc::new(Status::default());
        let failed = Engine::start_with(&status, |_| Err(std::io::Error::other("no threads")));
        assert!(failed.is_none());
        assert!(status.is_device_failing());
        assert!(status.is_failing());

        let (audio, audio_rx) = channel();
        let (library, library_rx) = channel();
        let mut player = Player {
            engine: Some(Engine { audio, library }),
            has_started: true,
            is_enabled: true,
            ..Player::default()
        };
        let mut state = crate::game::state::GameState::default();
        state.feed("2026.11.30 18:00:01 Debug      -  [Behaviour] Entering Room: Ecliptica");
        state.feed(
            "2026.11.30 18:00:02 Debug      -  [Behaviour] Joining wrld_1:1~hidden(usr_1)~region(use)",
        );
        state.feed("2026.11.30 18:00:03 Debug      -  ECLIPTICA - now in intermission");
        player.drive(&Scene::of(&state, true), DEFAULT_VOLUME);
        let first = player.active_track().expect("intermission track");
        let _ = audio_rx.try_iter().count();

        player.status.set_loading(true);
        assert!(player.is_loading());
        player.status.set_device_failing(true);
        assert!(player.is_device_failing());
        assert!(!player.is_track_unavailable());
        assert!(player.is_failing());
        assert!(!player.is_loading());
        player.status.set_device_failing(false);

        assert!(!player.is_muted());
        assert!(player.toggle_muted());
        assert!(player.is_muted());
        assert!(!player.is_loading());
        assert!(matches!(
            audio_rx.try_recv(),
            Ok(Command::Want(cue)) if cue.track.is_none()
        ));
        assert!(library_rx.try_recv().is_err());

        assert!(!player.toggle_muted());
        assert!(matches!(
            audio_rx.try_recv(),
            Ok(Command::Want(cue)) if cue.track == Some(first)
        ));

        player.status.set_track_failing(true);
        player.status.set_failed_track(Some(first));
        assert!(player.is_track_unavailable());
        player.drive(&Scene::of(&state, true), DEFAULT_VOLUME);
        let rerolled = player.active_track().expect("auto-rerolled track");
        assert_ne!(rerolled, first);
        assert!(!player.is_track_unavailable());
        assert!(matches!(
            audio_rx.try_recv(),
            Ok(Command::Want(cue)) if cue.track == Some(rerolled)
        ));

        player.status.set_cache_bytes(12_345);
        assert_eq!(player.cache_bytes(), 12_345);
        player.clear_cache();
        assert_eq!(player.cache_bytes(), 0);
        assert!(matches!(library_rx.try_recv(), Ok(Job::ClearCache)));

        let next_in_pool = player
            .director
            .follow_up()
            .expect("pool track queues next follow-up");
        player.status.set_follow_up_track(Some(next_in_pool));
        player.drive(&Scene::of(&state, true), DEFAULT_VOLUME);
        assert_eq!(player.active_track(), Some(next_in_pool));
        assert_eq!(player.status.follow_up_track_id(), None);
        assert!(matches!(
            audio_rx.try_recv(),
            Ok(Command::FollowUp(current, Some(after))) if current == next_in_pool && after != next_in_pool
        ));
    }

    #[test]
    fn set_redone_stage_music_updates_library_and_switches_stage_tracks() {
        let (audio, audio_rx) = channel();
        let (library, library_rx) = channel();
        let mut player = Player {
            engine: Some(Engine { audio, library }),
            has_started: true,
            is_enabled: true,
            ..Player::default()
        };
        player.set_redone_stage_music(false);
        assert!(!player.director.is_redone_stage_music_enabled());
        assert!(matches!(
            library_rx.try_recv(),
            Ok(Job::SetRedoneStageMusic(false))
        ));

        let mut stage_state = crate::game::state::GameState::default();
        stage_state.feed("2026.11.30 18:00:01 Debug      -  [Behaviour] Entering Room: Ecliptica");
        stage_state.feed(
            "2026.11.30 18:00:02 Debug      -  [Behaviour] Joining wrld_1:1~hidden(usr_1)~region(use)",
        );
        stage_state.feed(
            "2026.11.30 18:00:03 Debug      -  ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0.0 as class: Blade",
        );
        player.set_redone_stage_music(true);
        assert!(matches!(
            library_rx.try_recv(),
            Ok(Job::SetRedoneStageMusic(true))
        ));
        player.drive(&Scene::of(&stage_state, true), DEFAULT_VOLUME);
        let _ = audio_rx.try_iter().count();
        assert_eq!(
            player.active_track(),
            Some(tracks::stage_tracks("hallofbeginnings", tracks::StageTier::Early)[0])
        );
        player.set_redone_stage_music(false);
        let kept = player.active_track().expect("original hall track kept");
        assert!(tracks::stage_early().contains(&kept));
        assert!(matches!(
            audio_rx.try_recv(),
            Ok(Command::FollowUp(current, Some(next)))
                if current == kept && tracks::stage_early().contains(&next) && next != kept
        ));
        assert!(matches!(
            library_rx.try_recv(),
            Ok(Job::SetRedoneStageMusic(false))
        ));

        player.set_redone_stage_music(true);
        let _ = library_rx.try_iter().count();
        let _ = audio_rx.try_iter().count();
        stage_state.feed(
            "2026.11.30 18:01:00 Debug      -  ECLIPTICA - now in stage: Stage_CopiedCity on phase: 0.1 as class: Blade",
        );
        player.drive(&Scene::of(&stage_state, true), DEFAULT_VOLUME);
        let _ = audio_rx.try_iter().count();
        assert_eq!(
            player.active_track(),
            Some(tracks::stage_tracks("copiedcity", tracks::StageTier::Early)[0])
        );
        player.set_redone_stage_music(false);
        let active = player.active_track().expect("base track");
        assert!(tracks::stage_early().contains(&active));
        assert!(matches!(
            audio_rx.try_recv(),
            Ok(Command::Want(cue)) if cue.track == Some(active)
        ));
        assert!(matches!(
            library_rx.try_recv(),
            Ok(Job::SetRedoneStageMusic(false))
        ));
    }
}
