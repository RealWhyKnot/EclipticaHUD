use super::tracks::{Track, track_for};
use crate::game::run::{base_name, phase_num};
use crate::game::state::{GameState, Mode};

pub(crate) const FADE_IN_MS: u32 = 1000;
pub(crate) const CROSSFADE_MS: u32 = 1500;
pub(crate) const BOSS_DOWN_FADE_MS: u32 = 3000;
pub(crate) const LEAVE_FADE_MS: u32 = 1500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Scene<'a> {
    pub is_wanted: bool,
    pub is_stage: bool,
    pub boss: Option<&'a str>,
}

impl<'a> Scene<'a> {
    pub(crate) fn of(state: &'a GameState, is_wanted: bool) -> Scene<'a> {
        Scene {
            is_wanted: is_wanted && state.in_ecliptica(),
            is_stage: state.mode == Mode::Stage,
            boss: state
                .boss
                .as_deref()
                .filter(|_| state.fight_start >= state.stage_stats.start_ts),
        }
    }

    fn fight(&self) -> Option<&'a str> {
        self.boss.filter(|_| self.is_wanted && self.is_stage)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cue {
    pub track: Option<Track>,
    pub fade_ms: u32,
}

#[derive(Default)]
pub(crate) struct Director {
    base: Option<String>,
    phase: u32,
    track: Option<Track>,
}

impl Director {
    pub(crate) fn update(&mut self, scene: &Scene) -> Option<Cue> {
        let next = if let Some(name) = scene.fight() {
            let (base, phase) = (base_name(name), phase_num(name));
            if self.base.as_deref() == Some(base) {
                self.phase = self.phase.max(phase);
            } else {
                self.base = Some(base.to_string());
                self.phase = phase;
            }
            track_for(base, self.phase)
        } else {
            self.base = None;
            self.phase = 0;
            None
        };
        if next == self.track {
            return None;
        }
        let fade_ms = match (self.track, next) {
            (None, _) => FADE_IN_MS,
            (Some(_), Some(_)) => CROSSFADE_MS,
            (Some(_), None) if scene.is_wanted && scene.is_stage => BOSS_DOWN_FADE_MS,
            (Some(_), None) => LEAVE_FADE_MS,
        };
        self.track = next;
        Some(Cue {
            track: next,
            fade_ms,
        })
    }

    #[cfg(test)]
    pub(crate) fn track(&self) -> Option<Track> {
        self.track
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corus_phase_one() -> Track {
        track_for("Corus", 1).expect("Corus P1")
    }

    fn corus_phase_two() -> Track {
        track_for("Corus", 2).expect("Corus P2")
    }

    fn middleman() -> Track {
        track_for("Middleman", 1).expect("Middleman")
    }

    fn yuki_phase_one() -> Track {
        track_for("Yuki", 1).expect("Yuki P1")
    }

    struct Feed {
        state: GameState,
        director: Director,
        seconds: u64,
    }

    impl Feed {
        fn new() -> Feed {
            let mut feed = Feed {
                state: GameState::default(),
                director: Director::default(),
                seconds: 0,
            };
            feed.line("[Behaviour] Entering Room: Ecliptica");
            feed.line("[Behaviour] Joining wrld_1:1~hidden(usr_1)~region(use)");
            feed
        }

        fn line(&mut self, message: &str) {
            self.seconds += 1;
            let raw = format!(
                "2026.11.30 18:{:02}:{:02} Debug      -  {message}",
                self.seconds / 60 % 60,
                self.seconds % 60
            );
            assert!(self.state.feed(&raw).is_some(), "line should parse: {raw}");
        }

        fn cue(&mut self, message: &str) -> Option<Cue> {
            self.line(message);
            self.tick(true)
        }

        fn tick(&mut self, is_wanted: bool) -> Option<Cue> {
            self.director.update(&Scene::of(&self.state, is_wanted))
        }
    }

    fn play(track: Track, fade_ms: u32) -> Cue {
        Cue {
            track: Some(track),
            fade_ms,
        }
    }

    fn stop(fade_ms: u32) -> Cue {
        Cue {
            track: None,
            fade_ms,
        }
    }

    #[test]
    fn corus_fades_in_crossfades_at_phase_two_and_fades_out_when_dead() {
        let mut feed = Feed::new();
        assert_eq!(
            feed.cue("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade"),
            None
        );
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4"),
            Some(play(corus_phase_one(), FADE_IN_MS))
        );
        assert_eq!(feed.cue("Dealing 120 STRIKE damage"), None);
        assert_eq!(
            feed.cue("Boss Corus dead, personal damage dealt: "),
            Some(stop(BOSS_DOWN_FADE_MS))
        );
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: CorusPhase2(Clone) on phase: 0.4"),
            Some(play(corus_phase_two(), FADE_IN_MS))
        );
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4"),
            None
        );
        assert_eq!(
            feed.cue("Boss CorusPhase2 dead, personal damage dealt: "),
            Some(stop(BOSS_DOWN_FADE_MS))
        );
        assert_eq!(feed.director.track(), None);
    }

    #[test]
    fn phase_change_inside_one_tick_crossfades_without_a_gap() {
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4"),
            Some(play(corus_phase_one(), FADE_IN_MS))
        );
        feed.line("Boss Corus dead, personal damage dealt: ");
        feed.line("ECLIPTICA - now fighting boss: CorusPhase2(Clone) on phase: 0.4");
        feed.line("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4");
        feed.line("ECLIPTICA - now fighting boss: CorusPhase2(Clone) on phase: 0.4");
        assert_eq!(feed.tick(true), Some(play(corus_phase_two(), CROSSFADE_MS)));
    }

    #[test]
    fn a_stray_phase_one_line_keeps_the_phase_two_track() {
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade");
        feed.line("ECLIPTICA - now fighting boss: CorusPhase2(Clone) on phase: 0.4");
        assert_eq!(feed.tick(true), Some(play(corus_phase_two(), FADE_IN_MS)));
        let mut director = Director::default();
        let phase_two = Scene {
            is_wanted: true,
            is_stage: true,
            boss: Some("CorusPhase2"),
        };
        let phase_one = Scene {
            boss: Some("Corus"),
            ..phase_two
        };
        assert_eq!(
            director.update(&phase_two),
            Some(play(corus_phase_two(), FADE_IN_MS))
        );
        assert_eq!(director.update(&phase_one), None);
        assert_eq!(director.track(), Some(corus_phase_two()));
    }

    #[test]
    fn returning_to_the_lobby_fades_out_and_a_new_fight_fades_in() {
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4"),
            Some(play(corus_phase_one(), FADE_IN_MS))
        );
        assert_eq!(feed.cue("Local controller dead, switching off."), None);
        assert_eq!(
            feed.cue("ECLIPTICA - now in lobby"),
            Some(stop(LEAVE_FADE_MS))
        );
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0 as class: Blade");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Middleman(Clone) on phase: 0"),
            Some(play(middleman(), FADE_IN_MS))
        );
    }

    #[test]
    fn leaving_the_world_or_losing_the_log_fades_out() {
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade");
        feed.line("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4");
        assert_eq!(feed.tick(true), Some(play(corus_phase_one(), FADE_IN_MS)));
        assert_eq!(feed.tick(false), Some(stop(LEAVE_FADE_MS)));
        assert_eq!(feed.tick(true), Some(play(corus_phase_one(), FADE_IN_MS)));
        assert_eq!(
            feed.cue("[Behaviour] Entering Room: Somewhere Else"),
            Some(stop(LEAVE_FADE_MS))
        );
    }

    #[test]
    fn turning_the_setting_off_fades_out_and_on_again_resumes() {
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade");
        feed.line("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4");
        assert_eq!(feed.tick(false), None);
        assert_eq!(feed.tick(true), Some(play(corus_phase_one(), FADE_IN_MS)));
        assert_eq!(feed.tick(false), Some(stop(LEAVE_FADE_MS)));
    }

    #[test]
    fn a_boss_without_music_stays_silent_and_the_intermission_ends_music() {
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Gilgamesh(Clone) on phase: 0.4"),
            None
        );
        feed.line("Boss Gilgamesh dead, personal damage dealt: ");
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.5 as class: Blade");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0.5"),
            Some(play(yuki_phase_one(), FADE_IN_MS))
        );
        assert_eq!(
            feed.cue("ECLIPTICA - now in intermission"),
            Some(stop(LEAVE_FADE_MS))
        );
    }

    #[test]
    fn a_new_stage_line_ends_the_boss_music() {
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4"),
            Some(play(corus_phase_one(), FADE_IN_MS))
        );
        assert_eq!(
            feed.cue("ECLIPTICA - now in stage: Stage_Garden on phase: 0.5 as class: Blade"),
            Some(stop(BOSS_DOWN_FADE_MS))
        );
    }
}
