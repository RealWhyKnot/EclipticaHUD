use super::tracks::{self, Track, track_for};
use crate::game::run::{base_name, phase_number};
use crate::game::state::{GameState, Mode};

pub(crate) const FADE_IN_MS: u32 = 1000;
pub(crate) const CROSSFADE_MS: u32 = 1500;
pub(crate) const BOSS_DOWN_FADE_MS: u32 = 3000;
pub(crate) const LEAVE_FADE_MS: u32 = 1500;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Scene<'a> {
    pub is_wanted: bool,
    pub mode: Mode,
    pub stage: &'a str,
    pub stage_start_timestamp: u64,
    pub progress: f32,
    pub stage_number: Option<u32>,
    pub boss: Option<&'a str>,
    pub is_pre_boss: bool,
    pub is_jim_phase_three_killed: bool,
}

impl<'a> Scene<'a> {
    pub(crate) fn of(state: &'a GameState, is_wanted: bool) -> Scene<'a> {
        let boss = state.boss.as_deref().filter(|_| {
            state.mode == Mode::Stage && state.fight_start >= state.stage_stats.start_timestamp
        });
        let is_killed_in_last = state.last_kill.as_ref().is_some_and(|kill| {
            kill.timestamp >= state.stage_stats.start_timestamp
                && base_name(&kill.boss) == "JimBringer"
                && phase_number(&kill.boss) == 3
        });
        let is_killed_in_fight = state
            .live_run()
            .and_then(|run| run.fights.last())
            .is_some_and(|fight| {
                !fight.is_lost
                    && fight.end_timestamp.is_some_and(|end_timestamp| {
                        end_timestamp >= state.stage_stats.start_timestamp
                    })
                    && base_name(&fight.name) == "JimBringer"
                    && phase_number(&fight.name) == 3
            });
        Scene {
            is_wanted: is_wanted && state.is_in_ecliptica(),
            mode: state.mode.clone(),
            stage: &state.stage,
            stage_start_timestamp: state.stage_stats.start_timestamp,
            progress: state.progress,
            stage_number: state.stage_number,
            boss,
            is_pre_boss: state.is_pre_boss(),
            is_jim_phase_three_killed: state.mode == Mode::Stage
                && boss.is_none()
                && (is_killed_in_last || is_killed_in_fight),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cue {
    pub track: Option<Track>,
    pub fade_ms: u32,
    pub follow_up: Option<Track>,
}

impl Cue {
    pub(crate) const fn new(track: Track, fade_ms: u32) -> Cue {
        Cue {
            track: Some(track),
            fade_ms,
            follow_up: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tier {
    Early,
    Middle,
    Late,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RerollZone {
    Intermission,
    Stage(Tier),
}

fn normalize_stage(stage: &str) -> String {
    stage
        .strip_prefix("Stage_")
        .unwrap_or(stage)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

fn tier_for(progress: f32, stage_no: Option<u32>) -> Tier {
    if progress <= 0.0 {
        match stage_no.unwrap_or(1) {
            0..=4 => Tier::Early,
            5..=8 => Tier::Middle,
            _ => Tier::Late,
        }
    } else if progress < 0.33 {
        Tier::Early
    } else if progress < 0.67 {
        Tier::Middle
    } else {
        Tier::Late
    }
}

fn pick_from_pool(cursor: &mut Option<usize>, pool: &[Track], seed: u64) -> Track {
    let index = cursor
        .unwrap_or_else(|| crate::numeric::to_usize(seed % crate::numeric::to_u64(pool.len())));
    *cursor = Some((index + 1) % pool.len());
    pool[index]
}

#[derive(Default)]
pub(crate) struct Director {
    is_enabled: bool,
    reroll_zone: Option<RerollZone>,
    base: Option<String>,
    phase: u32,
    track: Option<Track>,
    follow_up: Option<Track>,
    intermission_cursor: usize,
    intermission_track: Option<Track>,
    stage_key: Option<(u64, String)>,
    stage_track: Option<Track>,
    stage_tier: Option<Tier>,
    early_cursor: Option<usize>,
    middle_cursor: Option<usize>,
    late_cursor: Option<usize>,
}

impl Director {
    fn reset_active(&mut self) {
        self.base = None;
        self.phase = 0;
        self.follow_up = None;
        self.reroll_zone = None;
        self.intermission_track = None;
        self.stage_key = None;
        self.stage_track = None;
        self.stage_tier = None;
    }

    fn next_intermission_track(&mut self) -> Track {
        let chosen = tracks::INTERMISSION[self.intermission_cursor % tracks::INTERMISSION.len()];
        self.intermission_cursor = self.intermission_cursor.wrapping_add(1);
        chosen
    }

    fn pick_tier_track(&mut self, tier: Tier, seed: u64) -> Track {
        match tier {
            Tier::Early => pick_from_pool(&mut self.early_cursor, tracks::STAGE_EARLY, seed),
            Tier::Middle => pick_from_pool(&mut self.middle_cursor, tracks::STAGE_MIDDLE, seed),
            Tier::Late => pick_from_pool(&mut self.late_cursor, tracks::STAGE_LATE, seed),
        }
    }

    fn pick_stage_track(&mut self, scene: &Scene) -> Option<Track> {
        let normalized = normalize_stage(scene.stage);
        match normalized.as_str() {
            "" | "gilgamesh" => {
                self.reroll_zone = None;
                self.stage_key = None;
                self.stage_track = None;
                self.stage_tier = None;
                None
            }
            "bringer" | "bringersdesert" => {
                self.reroll_zone = None;
                self.stage_key = None;
                self.stage_track = None;
                self.stage_tier = None;
                Some(tracks::BRINGER_DESERT)
            }
            _ => {
                let is_current_stage =
                    self.stage_key
                        .as_ref()
                        .is_some_and(|(start_timestamp, name)| {
                            *start_timestamp == scene.stage_start_timestamp && name == scene.stage
                        });
                if !is_current_stage || self.stage_track.is_none() {
                    let tier = tier_for(scene.progress, scene.stage_number);
                    let chosen = self.pick_tier_track(tier, scene.stage_start_timestamp);
                    self.stage_key = Some((scene.stage_start_timestamp, scene.stage.to_string()));
                    self.stage_track = Some(chosen);
                    self.stage_tier = Some(tier);
                }
                let active_tier = self
                    .stage_tier
                    .unwrap_or_else(|| tier_for(scene.progress, scene.stage_number));
                self.reroll_zone = Some(RerollZone::Stage(active_tier));
                self.stage_track
            }
        }
    }

    pub(crate) fn update(&mut self, scene: &Scene) -> Option<Cue> {
        self.is_enabled = scene.is_wanted;
        let (next, follow_up, is_jim_ending) = if scene.is_wanted {
            match scene.mode {
                Mode::Idle | Mode::Lobby => {
                    self.reset_active();
                    (Some(tracks::LOBBY), None, false)
                }
                Mode::Intermission => {
                    self.base = None;
                    self.phase = 0;
                    self.stage_key = None;
                    self.stage_track = None;
                    self.stage_tier = None;
                    self.reroll_zone = Some(RerollZone::Intermission);
                    if self.intermission_track.is_none() {
                        self.intermission_track = Some(self.next_intermission_track());
                    }
                    (self.intermission_track, None, false)
                }
                Mode::Stage => {
                    if let Some(name) = scene.boss {
                        self.reroll_zone = None;
                        self.intermission_track = None;
                        let (base, phase) = (base_name(name), phase_number(name));
                        if self.base.as_deref() == Some(base) {
                            self.phase = self.phase.max(phase);
                        } else {
                            self.base = Some(base.to_string());
                            self.phase = phase;
                        }
                        (track_for(base, self.phase), None, false)
                    } else if scene.is_jim_phase_three_killed {
                        self.reset_active();
                        (Some(tracks::JIM_ENDING), Some(tracks::END_OF_TIME), true)
                    } else if scene.is_pre_boss {
                        self.base = None;
                        self.phase = 0;
                        self.intermission_track = None;
                        (self.pick_stage_track(scene), None, false)
                    } else {
                        self.reset_active();
                        (None, None, false)
                    }
                }
            }
        } else {
            self.reset_active();
            (None, None, false)
        };
        if next == self.track {
            return None;
        }
        let fade_ms = if is_jim_ending {
            FADE_IN_MS
        } else {
            match (self.track, next) {
                (None, _) => FADE_IN_MS,
                (Some(_), Some(_)) => CROSSFADE_MS,
                (Some(_), None)
                    if scene.is_wanted && scene.mode == Mode::Stage && !scene.is_pre_boss =>
                {
                    BOSS_DOWN_FADE_MS
                }
                (Some(_), None) => LEAVE_FADE_MS,
            }
        };
        self.track = next;
        self.follow_up = follow_up;
        Some(Cue {
            track: next,
            fade_ms,
            follow_up,
        })
    }

    pub(crate) fn active_track(&self) -> Option<Track> {
        self.track
    }

    pub(crate) fn follow_up(&self) -> Option<Track> {
        self.follow_up
    }

    pub(crate) fn can_reroll(&self) -> bool {
        self.is_enabled && self.track.is_some() && self.reroll_zone.is_some()
    }

    pub(crate) fn reroll(&mut self) -> Option<Cue> {
        if !self.can_reroll() {
            return None;
        }
        let zone = self.reroll_zone?;
        let current = self.track;
        let next = match zone {
            RerollZone::Intermission => {
                let mut chosen = self.next_intermission_track();
                if Some(chosen) == current {
                    chosen = self.next_intermission_track();
                }
                self.intermission_track = Some(chosen);
                chosen
            }
            RerollZone::Stage(tier) => {
                let mut chosen = self.pick_tier_track(tier, 0);
                if Some(chosen) == current {
                    chosen = self.pick_tier_track(tier, 0);
                }
                self.stage_track = Some(chosen);
                chosen
            }
        };
        self.track = Some(next);
        self.follow_up = None;
        Some(Cue::new(next, FADE_IN_MS))
    }

    #[cfg(test)]
    pub(crate) fn track(&self) -> Option<Track> {
        self.active_track()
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
            follow_up: None,
        }
    }

    fn play_chain(track: Track, fade_ms: u32, follow_up: Track) -> Cue {
        Cue {
            track: Some(track),
            fade_ms,
            follow_up: Some(follow_up),
        }
    }

    fn stop(fade_ms: u32) -> Cue {
        Cue {
            track: None,
            fade_ms,
            follow_up: None,
        }
    }

    #[test]
    fn corus_fades_in_crossfades_at_phase_two_and_fades_out_when_dead() {
        let mut feed = Feed::new();
        let stage_cue = feed
            .cue("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade")
            .expect("stage music starts");
        assert_eq!(stage_cue.fade_ms, FADE_IN_MS);
        assert!(tracks::STAGE_MIDDLE.contains(&stage_cue.track.expect("mid stage track")));
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4"),
            Some(play(corus_phase_one(), CROSSFADE_MS))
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
            mode: Mode::Stage,
            stage: "OuterHeven",
            stage_start_timestamp: 0,
            progress: 0.4,
            stage_number: Some(1),
            boss: Some("CorusPhase2"),
            is_pre_boss: false,
            is_jim_phase_three_killed: false,
        };
        let phase_one = Scene {
            boss: Some("Corus"),
            ..phase_two.clone()
        };
        assert_eq!(
            director.update(&phase_two),
            Some(play(corus_phase_two(), FADE_IN_MS))
        );
        assert_eq!(director.update(&phase_one), None);
        assert_eq!(director.track(), Some(corus_phase_two()));
    }

    #[test]
    fn returning_to_the_lobby_crossfades_to_lobby_and_a_new_fight_crossfades_in() {
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4"),
            Some(play(corus_phase_one(), FADE_IN_MS))
        );
        assert_eq!(feed.cue("Local controller dead, switching off."), None);
        assert_eq!(
            feed.cue("ECLIPTICA - now in lobby"),
            Some(play(tracks::LOBBY, CROSSFADE_MS))
        );
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0 as class: Blade");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Middleman(Clone) on phase: 0"),
            Some(play(middleman(), CROSSFADE_MS))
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
    fn a_boss_without_music_stays_silent_and_the_intermission_crossfades() {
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
            Some(play(tracks::INTERMISSION[0], CROSSFADE_MS))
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

    #[test]
    fn initial_world_join_plays_lobby_and_stays_steady() {
        let mut feed = Feed::new();
        assert_eq!(feed.tick(true), Some(play(tracks::LOBBY, FADE_IN_MS)));
        assert_eq!(feed.tick(true), None);
        assert_eq!(feed.cue("ECLIPTICA - now in lobby"), None);
        assert_eq!(
            feed.cue("[Behaviour] Entering Room: Somewhere Else"),
            Some(stop(LEAVE_FADE_MS))
        );
    }

    #[test]
    fn intermission_rotates_without_back_to_back_repeats() {
        let mut feed = Feed::new();
        assert_eq!(feed.tick(true), Some(play(tracks::LOBBY, FADE_IN_MS)));
        let mut seen = Vec::new();
        for stage_index in 0..5 {
            let intermission_cue = feed
                .cue("ECLIPTICA - now in intermission")
                .expect("intermission starts");
            assert_eq!(intermission_cue.fade_ms, CROSSFADE_MS);
            assert_eq!(feed.tick(true), None);
            let track = intermission_cue.track.expect("intermission track");
            assert!(tracks::INTERMISSION.contains(&track));
            if let Some(previous) = seen.last() {
                assert_ne!(previous, &track);
            }
            seen.push(track);
            let _ = feed.cue(&format!(
                "ECLIPTICA - now in stage: Stage_S{stage_index} on phase: 0.1 as class: Blade"
            ));
        }
        assert_eq!(seen[0], seen[4]);
    }

    #[test]
    fn stage_tiers_pick_early_middle_late_and_avoid_repeats_within_tier() {
        let mut feed = Feed::new();
        assert_eq!(feed.tick(true), Some(play(tracks::LOBBY, FADE_IN_MS)));
        let early_one = feed
            .cue("ECLIPTICA - now in stage: Stage_A on phase: 0 as class: Blade")
            .expect("stage 1 starts")
            .track
            .expect("early track");
        assert!(tracks::STAGE_EARLY.contains(&early_one));
        assert_eq!(
            feed.cue("ECLIPTICA - now in stage: Stage_A on phase: 0.1 as class: Blade"),
            None
        );

        let early_two = feed
            .cue("ECLIPTICA - now in stage: Stage_B on phase: 0.2 as class: Blade")
            .expect("stage 2 starts")
            .track
            .expect("early track 2");
        assert!(tracks::STAGE_EARLY.contains(&early_two));
        assert_ne!(early_one, early_two);

        let middle_cue = feed
            .cue("ECLIPTICA - now in stage: Stage_C on phase: 0.4 as class: Blade")
            .expect("stage 5 starts");
        assert_eq!(middle_cue.fade_ms, CROSSFADE_MS);
        assert!(tracks::STAGE_MIDDLE.contains(&middle_cue.track.expect("mid track")));

        let late_cue = feed
            .cue("ECLIPTICA - now in stage: Stage_D on phase: 0.8 as class: Blade")
            .expect("stage 9 starts");
        assert_eq!(late_cue.fade_ms, CROSSFADE_MS);
        assert!(tracks::STAGE_LATE.contains(&late_cue.track.expect("late track")));
    }

    #[test]
    fn bringer_desert_and_gilgamesh_stage_follow_special_rules() {
        let mut feed = Feed::new();
        assert_eq!(feed.tick(true), Some(play(tracks::LOBBY, FADE_IN_MS)));
        assert_eq!(
            feed.cue("ECLIPTICA - now in stage: Stage_Bringer on phase: 0.9 as class: Blade"),
            Some(play(tracks::BRINGER_DESERT, CROSSFADE_MS))
        );
        assert_eq!(
            feed.cue("ECLIPTICA - now in stage: Stage_Gilgamesh on phase: 1.0 as class: Blade"),
            Some(stop(LEAVE_FADE_MS))
        );
        assert_eq!(feed.tick(true), None);
    }

    #[test]
    fn jim_phase_three_kill_queues_ending_and_end_of_time_until_lobby() {
        let mut feed = Feed::new();
        assert_eq!(feed.tick(true), Some(play(tracks::LOBBY, FADE_IN_MS)));
        assert_eq!(
            feed.cue("ECLIPTICA - now in stage: Stage_Bringer on phase: 0.9 as class: Blade"),
            Some(play(tracks::BRINGER_DESERT, CROSSFADE_MS))
        );
        let jim_three = track_for("JimBringer", 3).expect("Jim P3");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: JimBringerPhase3(Clone) on phase: 0.9"),
            Some(play(jim_three, CROSSFADE_MS))
        );
        assert_eq!(
            feed.cue("Boss JimBringerPhase3 dead, personal damage dealt: "),
            Some(play_chain(
                tracks::JIM_ENDING,
                FADE_IN_MS,
                tracks::END_OF_TIME
            ))
        );
        assert_eq!(feed.cue("STRIKE DMG: 12000"), None);
        assert_eq!(feed.cue("NON-STRIKE DMG: 300"), None);
        assert_eq!(
            feed.cue("ECLIPTICA - now in lobby"),
            Some(play(tracks::LOBBY, CROSSFADE_MS))
        );
    }

    #[test]
    fn returning_to_pre_boss_on_the_same_stage_keeps_the_stage_track() {
        let mut director = Director::default();
        let pre_boss = Scene {
            is_wanted: true,
            mode: Mode::Stage,
            stage: "OuterHeven",
            stage_start_timestamp: 100,
            progress: 0.4,
            stage_number: Some(5),
            boss: None,
            is_pre_boss: true,
            is_jim_phase_three_killed: false,
        };
        let boss_fight = Scene {
            boss: Some("Corus"),
            is_pre_boss: false,
            ..pre_boss.clone()
        };
        let initial = director
            .update(&pre_boss)
            .expect("initial pre-boss stage cue")
            .track
            .expect("stage track");
        assert_eq!(
            director.update(&boss_fight),
            Some(play(corus_phase_one(), CROSSFADE_MS))
        );
        assert_eq!(
            director.update(&pre_boss),
            Some(play(initial, CROSSFADE_MS))
        );
    }

    #[test]
    fn can_reroll_is_true_only_in_intermission_and_standard_pre_boss_stages() {
        let mut feed = Feed::new();
        assert!(!feed.director.can_reroll());
        assert!(feed.tick(true).is_some());
        assert!(!feed.director.can_reroll());

        assert!(feed.cue("ECLIPTICA - now in lobby").is_none());
        assert!(!feed.director.can_reroll());

        assert!(feed.cue("ECLIPTICA - now in intermission").is_some());
        assert!(feed.director.can_reroll());

        assert!(
            feed.cue("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.1 as class: Blade")
                .is_some()
        );
        assert!(feed.director.can_reroll());

        assert!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.1")
                .is_some()
        );
        assert!(!feed.director.can_reroll());

        assert!(
            feed.cue("Boss Corus dead, personal damage dealt: ")
                .is_some()
        );
        assert!(!feed.director.can_reroll());

        assert!(
            feed.cue("ECLIPTICA - now in stage: Stage_Bringer on phase: 0.9 as class: Blade")
                .is_some()
        );
        assert!(!feed.director.can_reroll());

        assert!(
            feed.cue("ECLIPTICA - now in stage: Stage_Gilgamesh on phase: 1.0 as class: Blade")
                .is_some()
        );
        assert!(!feed.director.can_reroll());

        assert!(
            feed.cue("ECLIPTICA - now in stage: Stage_Bringer on phase: 0.9 as class: Blade")
                .is_some()
        );
        assert!(
            feed.cue("ECLIPTICA - now fighting boss: JimBringerPhase3(Clone) on phase: 0.9")
                .is_some()
        );
        assert!(!feed.director.can_reroll());
        assert!(
            feed.cue("Boss JimBringerPhase3 dead, personal damage dealt: ")
                .is_some()
        );
        assert!(!feed.director.can_reroll());

        assert!(feed.cue("ECLIPTICA - now in intermission").is_some());
        assert!(feed.director.can_reroll());
        assert!(feed.tick(false).is_some());
        assert!(!feed.director.can_reroll());

        assert!(feed.tick(true).is_some());
        assert!(feed.director.can_reroll());
        assert!(feed.cue("[Behaviour] Entering Room: Elsewhere").is_some());
        assert!(!feed.director.can_reroll());
    }

    #[test]
    fn reroll_cycles_all_intermission_and_stage_tier_tracks_without_repeats() {
        let mut feed = Feed::new();
        assert!(feed.tick(true).is_some());
        assert_eq!(feed.director.reroll(), None);

        let first_intermission = feed
            .cue("ECLIPTICA - now in intermission")
            .expect("intermission starts")
            .track
            .expect("intermission track");
        let mut seen_intermission = vec![first_intermission];
        for _ in 0..tracks::INTERMISSION.len() - 1 {
            let cue = feed.director.reroll().expect("intermission rerolls");
            assert_eq!(cue.fade_ms, FADE_IN_MS);
            assert_eq!(cue.follow_up, None);
            let next = cue.track.expect("next intermission track");
            assert!(tracks::INTERMISSION.contains(&next));
            assert_ne!(Some(&next), seen_intermission.last());
            assert_eq!(feed.director.active_track(), Some(next));
            assert_eq!(feed.tick(true), None);
            seen_intermission.push(next);
        }
        assert_eq!(seen_intermission.len(), tracks::INTERMISSION.len());
        let unique_intermission: std::collections::HashSet<_> =
            seen_intermission.iter().copied().collect();
        assert_eq!(unique_intermission.len(), tracks::INTERMISSION.len());

        let first_stage = feed
            .cue("ECLIPTICA - now in stage: Stage_Mid on phase: 0.4 as class: Blade")
            .expect("stage starts")
            .track
            .expect("mid track");
        assert!(tracks::STAGE_MIDDLE.contains(&first_stage));
        let mut seen_stage = vec![first_stage];
        for _ in 0..tracks::STAGE_MIDDLE.len() - 1 {
            let cue = feed.director.reroll().expect("stage rerolls");
            assert_eq!(cue.fade_ms, FADE_IN_MS);
            let next = cue.track.expect("next stage track");
            assert!(tracks::STAGE_MIDDLE.contains(&next));
            assert_ne!(Some(&next), seen_stage.last());
            assert_eq!(feed.director.active_track(), Some(next));
            assert_eq!(feed.tick(true), None);
            seen_stage.push(next);
        }
        assert_eq!(seen_stage.len(), tracks::STAGE_MIDDLE.len());
        let unique_stage: std::collections::HashSet<_> = seen_stage.iter().copied().collect();
        assert_eq!(unique_stage.len(), tracks::STAGE_MIDDLE.len());

        assert!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4")
                .is_some()
        );
        assert_eq!(feed.director.reroll(), None);
    }
}
