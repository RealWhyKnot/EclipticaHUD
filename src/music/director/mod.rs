mod pool;

use super::scene::{Ending, Scene, SceneCues};
use super::timing;
use super::tracks::{self, StageId, StageTier, Track};
use crate::game::run::{base_name, phase_number};
use crate::game::state::Mode;

pub(crate) const FADE_IN_MS: u32 = 1000;
pub(crate) const CROSSFADE_MS: u32 = 2000;
pub(crate) const BOSS_PHASE_CROSSFADE_MS: u32 = 900;
pub(crate) const POOL_CROSSFADE_MS: u32 = 2500;
pub(crate) const CUTSCENE_FADE_OUT_MS: u32 = 1500;
pub(crate) const PHASE_CUTSCENE_FADE_OUT_MS: u32 = 900;
pub(crate) const DEATH_CUTSCENE_FADE_MS: u32 = 1800;
pub(crate) const BOSS_DOWN_FADE_MS: u32 = 1500;
pub(crate) const LEAVE_FADE_MS: u32 = 1500;

pub(crate) use pool::{Cue, PoolUpdate};
use pool::{DesiredCue, PoolCursors, RerollZone, normalize_stage, phase_tier, tier_for};

pub(crate) struct Director {
    is_enabled: bool,
    use_redone_stage_music: bool,
    reroll_zone: Option<RerollZone>,
    failed_in_pool: Vec<Track>,
    base: Option<String>,
    phase: u32,
    subphase: u8,
    track: Option<Track>,
    follow_up: Option<Track>,
    warmed: Option<Track>,
    intermission_track: Option<Track>,
    stage_key: Option<(u64, String)>,
    stage_track: Option<Track>,
    stage_tier: Option<StageTier>,
    stage_phase_tier: Option<StageTier>,
    stage_id: Option<StageId>,
    last_stage_track: Option<Track>,
    cursors: PoolCursors,
}

impl Default for Director {
    fn default() -> Director {
        Director {
            is_enabled: false,
            use_redone_stage_music: true,
            reroll_zone: None,
            failed_in_pool: Vec::new(),
            base: None,
            phase: 0,
            subphase: 0,
            track: None,
            follow_up: None,
            warmed: None,
            intermission_track: None,
            stage_key: None,
            stage_track: None,
            stage_tier: None,
            stage_phase_tier: None,
            stage_id: None,
            last_stage_track: None,
            cursors: PoolCursors::default(),
        }
    }
}

impl Director {
    fn reset_active(&mut self) {
        self.base = None;
        self.phase = 0;
        self.subphase = 0;
        self.follow_up = None;
        self.warmed = None;
        self.reroll_zone = None;
        self.failed_in_pool.clear();
        self.intermission_track = None;
        self.stage_key = None;
        self.stage_track = None;
        self.stage_tier = None;
        self.stage_phase_tier = None;
        self.stage_id = None;
    }

    fn set_reroll_zone(&mut self, zone: Option<RerollZone>) {
        if self.reroll_zone != zone {
            self.reroll_zone = zone;
            self.failed_in_pool.clear();
        }
    }

    fn next_pool_follow_up(&self, zone: RerollZone, current: Track) -> Option<Track> {
        self.cursors
            .next_follow_up(zone, current, &self.failed_in_pool)
    }

    pub(crate) fn is_redone_stage_music_enabled(&self) -> bool {
        self.use_redone_stage_music
    }

    pub(crate) fn set_redone_stage_music(&mut self, is_enabled: bool) -> PoolUpdate {
        if self.use_redone_stage_music == is_enabled {
            return PoolUpdate::None;
        }
        self.use_redone_stage_music = is_enabled;
        let Some(stage_id) = self.stage_id else {
            return PoolUpdate::None;
        };
        if self.track.is_none() || self.base.is_some() {
            return PoolUpdate::None;
        }
        let tier = self.stage_tier.unwrap_or(StageTier::Early);
        if is_enabled {
            let prev_follow_up = self.follow_up;
            let redone_tier = self.stage_phase_tier.unwrap_or(tier);
            let zone = RerollZone::StageCurated(stage_id, redone_tier);
            self.set_reroll_zone(Some(zone));
            self.cursors.reset_curated(stage_id, redone_tier);
            let next = self.cursors.pick_curated(stage_id, redone_tier, None);
            let follow_up = self.next_pool_follow_up(zone, next);
            self.stage_track = Some(next);
            self.last_stage_track = Some(next);
            self.follow_up = follow_up;
            self.warmed = None;
            if self.track == Some(next) {
                return if follow_up == prev_follow_up {
                    PoolUpdate::None
                } else {
                    PoolUpdate::FollowUp(next, follow_up)
                };
            }
            self.track = Some(next);
            return PoolUpdate::Cue(Cue {
                track: Some(next),
                fade_ms: CROSSFADE_MS,
                follow_up,
                warm: None,
            });
        }
        if stage_id == StageId::BringerMothership {
            let prev_follow_up = self.follow_up;
            self.set_reroll_zone(None);
            self.stage_track = Some(tracks::BRINGER_DESERT);
            self.last_stage_track = Some(tracks::BRINGER_DESERT);
            self.follow_up = None;
            self.warmed = None;
            if self.track == Some(tracks::BRINGER_DESERT) {
                return if prev_follow_up.is_some() {
                    PoolUpdate::FollowUp(tracks::BRINGER_DESERT, None)
                } else {
                    PoolUpdate::None
                };
            }
            self.track = Some(tracks::BRINGER_DESERT);
            return PoolUpdate::Cue(Cue::new(tracks::BRINGER_DESERT, CROSSFADE_MS));
        }
        let zone = RerollZone::StageTier(tier);
        self.set_reroll_zone(Some(zone));
        let pool = zone.tracks();
        let Some(current) = self.track else {
            return PoolUpdate::None;
        };
        if !pool.contains(&current) {
            let next = self.cursors.pick_tier(tier, 0);
            let follow_up = self.next_pool_follow_up(zone, next);
            self.stage_track = Some(next);
            self.last_stage_track = Some(next);
            self.track = Some(next);
            self.follow_up = follow_up;
            self.warmed = None;
            return PoolUpdate::Cue(Cue {
                track: Some(next),
                fade_ms: CROSSFADE_MS,
                follow_up,
                warm: None,
            });
        }
        let next = self.next_pool_follow_up(zone, current);
        if next == self.follow_up {
            return PoolUpdate::None;
        }
        self.follow_up = next;
        PoolUpdate::FollowUp(current, next)
    }

    fn pick_stage_track(&mut self, scene: &Scene) -> Option<Track> {
        let normalized = normalize_stage(scene.stage);
        match normalized.as_str() {
            "" | "gilgamesh" => {
                self.set_reroll_zone(None);
                self.stage_key = None;
                self.stage_track = None;
                self.stage_tier = None;
                self.stage_phase_tier = None;
                self.stage_id = None;
                None
            }
            "bringer" | "bringersdesert" | "jim" => {
                self.set_reroll_zone(None);
                self.stage_key = None;
                self.stage_track = None;
                self.stage_tier = None;
                self.stage_phase_tier = None;
                self.stage_id = None;
                self.last_stage_track = Some(tracks::BRINGER_DESERT);
                Some(tracks::BRINGER_DESERT)
            }
            "bringermothership" if !self.use_redone_stage_music => {
                self.set_reroll_zone(None);
                self.stage_key = Some((scene.stage_start_timestamp, scene.stage.to_string()));
                self.stage_track = Some(tracks::BRINGER_DESERT);
                self.last_stage_track = Some(tracks::BRINGER_DESERT);
                self.stage_tier = Some(tier_for(scene.progress, scene.stage_number));
                self.stage_phase_tier = Some(phase_tier(scene.progress));
                self.stage_id = Some(StageId::BringerMothership);
                Some(tracks::BRINGER_DESERT)
            }
            _ => {
                let stage_id = StageId::from_normalized(&normalized);
                let base_tier = tier_for(scene.progress, scene.stage_number);
                let redone_tier = phase_tier(scene.progress);
                let is_current_stage =
                    self.stage_key
                        .as_ref()
                        .is_some_and(|(start_timestamp, name)| {
                            *start_timestamp == scene.stage_start_timestamp && name == scene.stage
                        })
                        && if self.use_redone_stage_music && stage_id.is_some() {
                            self.stage_phase_tier == Some(redone_tier)
                        } else {
                            self.stage_tier == Some(base_tier)
                        };
                if !is_current_stage || self.stage_track.is_none() {
                    let chosen = match (self.use_redone_stage_music, stage_id) {
                        (true, Some(id)) => {
                            self.cursors
                                .pick_curated(id, redone_tier, self.last_stage_track)
                        }
                        _ => self
                            .cursors
                            .pick_tier(base_tier, scene.stage_start_timestamp),
                    };
                    self.stage_key = Some((scene.stage_start_timestamp, scene.stage.to_string()));
                    self.stage_track = Some(chosen);
                    self.last_stage_track = Some(chosen);
                    self.stage_tier = Some(base_tier);
                    self.stage_phase_tier = Some(redone_tier);
                    self.stage_id = stage_id;
                    self.failed_in_pool.clear();
                }
                let active_base_tier = self.stage_tier.unwrap_or(base_tier);
                let active_redone_tier = self.stage_phase_tier.unwrap_or(redone_tier);
                let zone = match (self.use_redone_stage_music, self.stage_id) {
                    (true, Some(id)) => RerollZone::StageCurated(id, active_redone_tier),
                    _ => RerollZone::StageTier(active_base_tier),
                };
                self.set_reroll_zone(Some(zone));
                self.stage_track
            }
        }
    }

    fn cutscene_cue(
        boss_track: Option<Track>,
        cutscene_ms: Option<u32>,
        elapsed_ms: u32,
        min_hold_ms: u32,
        fade_out_ms: u32,
    ) -> DesiredCue {
        if let Some(track) = boss_track
            && timing::should_pre_cue(cutscene_ms, elapsed_ms, track.lead_in_ms, min_hold_ms)
        {
            DesiredCue {
                track: Some(track),
                follow_up: None,
                warm: None,
                fade_override_ms: Some(track.effective_fade_in_ms(FADE_IN_MS)),
            }
        } else {
            DesiredCue {
                track: None,
                follow_up: None,
                warm: boss_track,
                fade_override_ms: Some(fade_out_ms),
            }
        }
    }

    fn resolve_boss(&mut self, name: &str, cues: SceneCues) -> DesiredCue {
        self.set_reroll_zone(None);
        self.intermission_track = None;
        let (base, phase) = (base_name(name), phase_number(name));
        let is_same_boss = self.base.as_deref() == Some(base);
        if is_same_boss {
            if phase > self.phase {
                self.phase = phase;
                self.subphase = 0;
            }
            self.subphase = self.subphase.max(cues.boss_subphase);
        } else {
            self.base = Some(base.to_string());
            self.phase = phase;
            self.subphase = cues.boss_subphase;
        }
        let boss_track = tracks::track_for_boss(base, self.phase, self.subphase);
        if cues.is_boss_death {
            DesiredCue::silent(Some(DEATH_CUTSCENE_FADE_MS))
        } else if let Some(elapsed_ms) = cues.boss_intro_elapsed_ms {
            let (min_hold_ms, fade_out_ms) = if self.phase > 1 {
                (timing::PHASE_NEXT_MIN_HOLD_MS, PHASE_CUTSCENE_FADE_OUT_MS)
            } else {
                (timing::PHASE_ONE_MIN_HOLD_MS, CUTSCENE_FADE_OUT_MS)
            };
            Self::cutscene_cue(
                boss_track,
                timing::intro_duration_ms(name),
                elapsed_ms,
                min_hold_ms,
                fade_out_ms,
            )
        } else if let Some(elapsed_ms) = cues.boss_phase_transition_elapsed_ms {
            Self::cutscene_cue(
                boss_track,
                timing::phase_transition_duration_ms(name),
                elapsed_ms,
                timing::PHASE_NEXT_MIN_HOLD_MS,
                PHASE_CUTSCENE_FADE_OUT_MS,
            )
        } else if let Some(elapsed_ms) = cues.boss_midfight_transition_elapsed_ms
            && elapsed_ms >= timing::MIDFIGHT_IMMOBILE_DEBOUNCE_MS
        {
            let next_track = tracks::track_for_boss(base, self.phase, 1);
            let duration_ms = timing::phase_transition_duration_ms(name);
            let min_hold_ms = timing::midfight_transition_min_hold_ms(name)
                .unwrap_or(timing::PHASE_NEXT_MIN_HOLD_MS);
            Self::cutscene_cue(
                next_track,
                duration_ms,
                elapsed_ms,
                min_hold_ms,
                PHASE_CUTSCENE_FADE_OUT_MS,
            )
        } else {
            let fade_override_ms = if self.track.is_none() {
                boss_track.map(|track| track.effective_fade_in_ms(FADE_IN_MS))
            } else if is_same_boss && boss_track != self.track {
                Some(BOSS_PHASE_CROSSFADE_MS)
            } else {
                None
            };
            DesiredCue {
                track: boss_track,
                follow_up: None,
                warm: None,
                fade_override_ms,
            }
        }
    }

    fn resolve_scene(&mut self, scene: &Scene) -> DesiredCue {
        if !scene.is_wanted {
            self.reset_active();
            self.last_stage_track = None;
            return DesiredCue::silent(None);
        }
        if scene.cues.is_fading_out {
            self.warmed = None;
            return DesiredCue::silent(Some(CUTSCENE_FADE_OUT_MS));
        }
        if scene.cues.is_ending_fading_out && scene.boss.is_none() && scene.ending != Ending::None {
            self.warmed = None;
            return DesiredCue::silent(Some(LEAVE_FADE_MS));
        }
        match scene.mode {
            Mode::Idle | Mode::Lobby => {
                self.reset_active();
                self.last_stage_track = None;
                DesiredCue::play(Some(tracks::LOBBY))
            }
            Mode::Intermission => {
                self.base = None;
                self.phase = 0;
                self.subphase = 0;
                self.stage_key = None;
                self.stage_track = None;
                self.stage_tier = None;
                self.stage_phase_tier = None;
                self.stage_id = None;
                let zone = RerollZone::Intermission;
                self.set_reroll_zone(Some(zone));
                if self.intermission_track.is_none() {
                    self.intermission_track = Some(self.cursors.next_intermission());
                }
                let chosen = self.intermission_track;
                DesiredCue {
                    track: chosen,
                    follow_up: chosen.and_then(|track| self.next_pool_follow_up(zone, track)),
                    warm: None,
                    fade_override_ms: None,
                }
            }
            Mode::Stage => {
                if let Some(name) = scene.boss {
                    self.resolve_boss(name, scene.cues)
                } else if scene.ending == Ending::JimPhaseThree {
                    self.reset_active();
                    self.last_stage_track = None;
                    DesiredCue {
                        track: Some(tracks::JIM_ENDING),
                        follow_up: Some(tracks::END_OF_TIME),
                        warm: None,
                        fade_override_ms: Some(FADE_IN_MS),
                    }
                } else if scene.ending == Ending::GilgameshPhaseThree {
                    self.reset_active();
                    self.last_stage_track = None;
                    DesiredCue {
                        track: Some(tracks::END_OF_TIME),
                        follow_up: None,
                        warm: None,
                        fade_override_ms: Some(FADE_IN_MS),
                    }
                } else if scene.is_pre_boss {
                    self.base = None;
                    self.phase = 0;
                    self.subphase = 0;
                    self.intermission_track = None;
                    let chosen = self.pick_stage_track(scene);
                    let follow_up = chosen.and_then(|track| {
                        self.reroll_zone
                            .and_then(|zone| self.next_pool_follow_up(zone, track))
                    });
                    DesiredCue {
                        track: chosen,
                        follow_up,
                        warm: None,
                        fade_override_ms: None,
                    }
                } else {
                    self.reset_active();
                    DesiredCue::silent(None)
                }
            }
        }
    }

    pub(crate) fn update(&mut self, scene: &Scene) -> Option<Cue> {
        self.is_enabled = scene.is_wanted;
        let desired = self.resolve_scene(scene);
        let should_warm = desired.warm.is_some() && desired.warm != self.warmed;
        if desired.track == self.track && !should_warm {
            if desired.warm.is_none() {
                self.warmed = None;
            }
            return None;
        }
        let fade_ms =
            desired
                .fade_override_ms
                .unwrap_or_else(|| match (self.track, desired.track) {
                    (None, _) => FADE_IN_MS,
                    (Some(_), Some(_)) => CROSSFADE_MS,
                    (Some(_), None)
                        if scene.is_wanted
                            && scene.mode == Mode::Stage
                            && !scene.is_pre_boss
                            && scene.boss.is_none() =>
                    {
                        BOSS_DOWN_FADE_MS
                    }
                    (Some(_), None) => LEAVE_FADE_MS,
                });
        self.track = desired.track;
        self.follow_up = desired.follow_up;
        self.warmed = desired.warm;
        Some(Cue {
            track: desired.track,
            fade_ms,
            follow_up: desired.follow_up,
            warm: desired.warm,
        })
    }

    pub(crate) fn active_track(&self) -> Option<Track> {
        self.track
    }

    pub(crate) fn follow_up(&self) -> Option<Track> {
        self.follow_up
    }

    pub(crate) fn can_reroll(&self) -> bool {
        self.is_enabled
            && self.track.is_some()
            && self.reroll_zone.is_some_and(|zone| zone.len() > 1)
    }

    pub(crate) fn accept_follow_up(&mut self, started_id: &str) -> Option<(Track, Track)> {
        let zone = self.reroll_zone?;
        let follow_up = self.follow_up?;
        if follow_up.id != started_id {
            return None;
        }
        self.track = Some(follow_up);
        match zone {
            RerollZone::Intermission => self.intermission_track = Some(follow_up),
            RerollZone::StageTier(_) | RerollZone::StageCurated(_, _) => {
                self.stage_track = Some(follow_up);
                self.last_stage_track = Some(follow_up);
            }
        }
        let pool = zone.tracks();
        if let Some(index) = pool.iter().position(|candidate| *candidate == follow_up) {
            self.cursors.set_cursor(zone, index + 1);
        }
        let next = self.next_pool_follow_up(zone, follow_up);
        self.follow_up = next;
        next.map(|next_track| (follow_up, next_track))
    }

    pub(crate) fn reroll(&mut self) -> Option<Cue> {
        if !self.can_reroll() {
            return None;
        }
        let zone = self.reroll_zone?;
        self.failed_in_pool.clear();
        let current = self.track;
        let next = self.advance_pool(zone, |candidate| Some(candidate) != current)?;
        let follow_up = self.next_pool_follow_up(zone, next);
        self.track = Some(next);
        self.follow_up = follow_up;
        self.warmed = None;
        Some(Cue {
            track: Some(next),
            fade_ms: CROSSFADE_MS,
            follow_up,
            warm: None,
        })
    }

    pub(crate) fn skip_failed(&mut self, failed_id: &str) -> Option<Cue> {
        if !self.can_reroll() {
            return None;
        }
        let current = self.track?;
        if current.id != failed_id {
            return None;
        }
        if !self.failed_in_pool.contains(&current) {
            self.failed_in_pool.push(current);
        }
        let zone = self.reroll_zone?;
        if self.failed_in_pool.len() >= zone.len() {
            return None;
        }
        let failed = self.failed_in_pool.clone();
        let next = self.advance_pool(zone, |candidate| !failed.contains(&candidate))?;
        let follow_up = self.next_pool_follow_up(zone, next);
        self.track = Some(next);
        self.follow_up = follow_up;
        self.warmed = None;
        Some(Cue {
            track: Some(next),
            fade_ms: CROSSFADE_MS,
            follow_up,
            warm: None,
        })
    }

    fn advance_pool(&mut self, zone: RerollZone, accept: impl Fn(Track) -> bool) -> Option<Track> {
        let count = zone.len();
        for _ in 0..count {
            let chosen = match zone {
                RerollZone::Intermission => self.cursors.next_intermission(),
                RerollZone::StageTier(tier) => self.cursors.pick_tier(tier, 0),
                RerollZone::StageCurated(stage_id, tier) => {
                    self.cursors.pick_curated(stage_id, tier, None)
                }
            };
            if accept(chosen) {
                match zone {
                    RerollZone::Intermission => self.intermission_track = Some(chosen),
                    RerollZone::StageTier(_) | RerollZone::StageCurated(_, _) => {
                        self.stage_track = Some(chosen);
                        self.last_stage_track = Some(chosen);
                    }
                }
                return Some(chosen);
            }
        }
        None
    }

    #[cfg(test)]
    pub(crate) fn track(&self) -> Option<Track> {
        self.active_track()
    }
}

#[cfg(test)]
mod tests {
    use super::tracks::track_for;
    use super::*;
    use crate::game::state::GameState;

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

        fn tick_at(&mut self, is_wanted: bool, now: u64) -> Option<Cue> {
            self.director
                .update(&Scene::of_at(&self.state, is_wanted, now))
        }

        fn tick_at_ms(&mut self, is_wanted: bool, now_ms: u64) -> Option<Cue> {
            self.director.update(&Scene::of_at_ms(
                &self.state,
                is_wanted,
                now_ms / 1000,
                now_ms,
            ))
        }
    }

    fn play(track: Track, fade_ms: u32) -> Cue {
        Cue {
            track: Some(track),
            fade_ms,
            follow_up: None,
            warm: None,
        }
    }

    fn play_chain(track: Track, fade_ms: u32, follow_up: Track) -> Cue {
        Cue {
            track: Some(track),
            fade_ms,
            follow_up: Some(follow_up),
            warm: None,
        }
    }

    fn stop(fade_ms: u32) -> Cue {
        Cue {
            track: None,
            fade_ms,
            follow_up: None,
            warm: None,
        }
    }

    fn warm_stop(track: Track, fade_ms: u32) -> Cue {
        Cue {
            track: None,
            fade_ms,
            follow_up: None,
            warm: Some(track),
        }
    }

    #[test]
    fn corus_fades_in_warms_phase_two_intro_and_fades_out_when_dead() {
        let mut feed = Feed::new();
        let stage_cue = feed
            .cue("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade")
            .expect("stage music starts");
        assert_eq!(stage_cue.fade_ms, FADE_IN_MS);
        assert_eq!(
            stage_cue.track.expect("outer heven track"),
            StageId::OuterHeven.tracks_for(StageTier::Middle)[0]
        );
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4"),
            Some(play(corus_phase_one(), CROSSFADE_MS))
        );
        assert_eq!(feed.cue("Dealing 120 STRIKE damage"), None);
        assert_eq!(
            feed.cue("Boss Corus dead, personal damage dealt: "),
            Some(stop(BOSS_DOWN_FADE_MS))
        );
        feed.line("ECLIPTICA - now fighting boss: CorusPhase2(Clone) on phase: 0.4");
        assert_eq!(
            feed.cue("fading out music 3"),
            Some(warm_stop(corus_phase_two(), PHASE_CUTSCENE_FADE_OUT_MS))
        );
        assert_eq!(
            feed.cue("Dealing 50 STRIKE damage"),
            Some(play(
                corus_phase_two(),
                corus_phase_two().effective_fade_in_ms(FADE_IN_MS)
            ))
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
            Some(play(
                corus_phase_one(),
                corus_phase_one().effective_fade_in_ms(FADE_IN_MS)
            ))
        );
        feed.line("Boss Corus dead, personal damage dealt: ");
        feed.line("ECLIPTICA - now fighting boss: CorusPhase2(Clone) on phase: 0.4");
        feed.line("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4");
        feed.line("ECLIPTICA - now fighting boss: CorusPhase2(Clone) on phase: 0.4");
        assert_eq!(
            feed.tick(true),
            Some(play(corus_phase_two(), BOSS_PHASE_CROSSFADE_MS))
        );
    }

    #[test]
    fn a_stray_phase_one_line_keeps_the_phase_two_track() {
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade");
        feed.line("ECLIPTICA - now fighting boss: CorusPhase2(Clone) on phase: 0.4");
        assert_eq!(
            feed.tick(true),
            Some(play(
                corus_phase_two(),
                corus_phase_two().effective_fade_in_ms(FADE_IN_MS)
            ))
        );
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
            ending: Ending::None,
            cues: SceneCues::default(),
        };
        let phase_one = Scene {
            boss: Some("Corus"),
            ..phase_two.clone()
        };
        assert_eq!(
            director.update(&phase_two),
            Some(play(
                corus_phase_two(),
                corus_phase_two().effective_fade_in_ms(FADE_IN_MS)
            ))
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
            Some(play(
                corus_phase_one(),
                corus_phase_one().effective_fade_in_ms(FADE_IN_MS)
            ))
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
        let corus_fade = corus_phase_one().effective_fade_in_ms(FADE_IN_MS);
        assert_eq!(feed.tick(true), Some(play(corus_phase_one(), corus_fade)));
        assert_eq!(feed.tick(false), Some(stop(LEAVE_FADE_MS)));
        assert_eq!(feed.tick(true), Some(play(corus_phase_one(), corus_fade)));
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
        assert_eq!(
            feed.tick(true),
            Some(play(
                corus_phase_one(),
                corus_phase_one().effective_fade_in_ms(FADE_IN_MS)
            ))
        );
        assert_eq!(feed.tick(false), Some(stop(LEAVE_FADE_MS)));
    }

    #[test]
    fn a_boss_without_music_stays_silent_and_the_intermission_crossfades() {
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: UnknownBoss(Clone) on phase: 0.4"),
            None
        );
        feed.line("Boss UnknownBoss dead, personal damage dealt: ");
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.5 as class: Blade");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0.5"),
            Some(play(
                yuki_phase_one(),
                yuki_phase_one().effective_fade_in_ms(FADE_IN_MS)
            ))
        );
        assert_eq!(
            feed.cue("ECLIPTICA - now in intermission"),
            Some(play_chain(
                tracks::INTERMISSION[0],
                CROSSFADE_MS,
                tracks::INTERMISSION[1]
            ))
        );
    }

    #[test]
    fn a_new_stage_line_clears_stale_boss_and_starts_stage_music() {
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4"),
            Some(play(
                corus_phase_one(),
                corus_phase_one().effective_fade_in_ms(FADE_IN_MS)
            ))
        );
        let stage_cue = feed
            .cue("ECLIPTICA - now in stage: Stage_Garden on phase: 0.5 as class: Blade")
            .expect("new stage starts music instead of going silent");
        assert_eq!(stage_cue.fade_ms, CROSSFADE_MS);
        assert!(tracks::STAGE_MIDDLE.contains(&stage_cue.track.expect("stage track")));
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
    fn mid_run_boss_join_plays_boss_music_instead_of_lobby() {
        let mut feed = Feed::new();
        assert_eq!(feed.tick(true), Some(play(tracks::LOBBY, FADE_IN_MS)));
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4"),
            Some(play(corus_phase_one(), CROSSFADE_MS))
        );
        assert_eq!(feed.state.mode, Mode::Idle);
        assert_eq!(
            feed.cue("Boss Corus dead, personal damage dealt: "),
            Some(stop(BOSS_DOWN_FADE_MS))
        );
        assert_eq!(feed.state.mode, Mode::Idle);
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: CorusPhase2(Clone) on phase: 0.4"),
            Some(play(
                corus_phase_two(),
                corus_phase_two().effective_fade_in_ms(FADE_IN_MS)
            ))
        );
        assert_eq!(feed.state.mode, Mode::Idle);

        let mut jim_feed = Feed::new();
        let jim_three = track_for("JimBringer", 3).expect("Jim P3");
        assert_eq!(jim_feed.tick(true), Some(play(tracks::LOBBY, FADE_IN_MS)));
        assert_eq!(
            jim_feed.cue("ECLIPTICA - now fighting boss: JimBringerPhase3(Clone) on phase: 0.9"),
            Some(play(jim_three, CROSSFADE_MS))
        );
        assert_eq!(jim_feed.state.mode, Mode::Idle);
        assert_eq!(
            jim_feed.cue("Boss JimBringerPhase3 dead, personal damage dealt: "),
            Some(play_chain(
                tracks::JIM_ENDING,
                FADE_IN_MS,
                tracks::END_OF_TIME
            ))
        );
        assert_eq!(jim_feed.state.mode, Mode::Idle);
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
    fn stage_tiers_follow_stage_number_when_known_and_fall_back_to_progress() {
        assert_eq!(tier_for(0.31, Some(5)), StageTier::Middle);
        assert_eq!(tier_for(0.698, Some(8)), StageTier::Middle);
        assert_eq!(tier_for(0.65, Some(9)), StageTier::Late);
        assert_eq!(tier_for(0.50, Some(4)), StageTier::Early);
        assert_eq!(tier_for(0.0, None), StageTier::Early);
        assert_eq!(tier_for(0.32, None), StageTier::Early);
        assert_eq!(tier_for(0.33, None), StageTier::Middle);
        assert_eq!(tier_for(0.66, None), StageTier::Middle);
        assert_eq!(tier_for(0.67, None), StageTier::Late);

        let mut feed = Feed::new();
        assert_eq!(feed.tick(true), Some(play(tracks::LOBBY, FADE_IN_MS)));
        let early_one = feed
            .cue("ECLIPTICA - now in stage: Stage_S1 on phase: 0 as class: Blade")
            .expect("stage 1 starts")
            .track
            .expect("early track");
        assert!(tracks::STAGE_EARLY.contains(&early_one));
        assert_eq!(
            feed.cue("ECLIPTICA - now in stage: Stage_S1 on phase: 0.1 as class: Blade"),
            None
        );

        let early_two = feed
            .cue("ECLIPTICA - now in stage: Stage_S2 on phase: 0.2 as class: Blade")
            .expect("stage 2 starts")
            .track
            .expect("early track 2");
        assert!(tracks::STAGE_EARLY.contains(&early_two));
        assert_ne!(early_one, early_two);

        let _ = feed.cue("ECLIPTICA - now in stage: Stage_S3 on phase: 0.25 as class: Blade");
        let _ = feed.cue("ECLIPTICA - now in stage: Stage_S4 on phase: 0.30 as class: Blade");

        let middle_cue = feed
            .cue("ECLIPTICA - now in stage: Stage_S5 on phase: 0.31 as class: Blade")
            .expect("stage 5 starts");
        assert_eq!(middle_cue.fade_ms, CROSSFADE_MS);
        assert!(tracks::STAGE_MIDDLE.contains(&middle_cue.track.expect("mid track")));

        let _ = feed.cue("ECLIPTICA - now in stage: Stage_S6 on phase: 0.45 as class: Blade");
        let _ = feed.cue("ECLIPTICA - now in stage: Stage_S7 on phase: 0.55 as class: Blade");
        let stage_eight = feed
            .cue("ECLIPTICA - now in stage: Stage_S8 on phase: 0.698 as class: Blade")
            .expect("stage 8 starts");
        assert!(tracks::STAGE_MIDDLE.contains(&stage_eight.track.expect("stage 8 mid track")));

        let late_cue = feed
            .cue("ECLIPTICA - now in stage: Stage_S9 on phase: 0.65 as class: Blade")
            .expect("stage 9 starts");
        assert_eq!(late_cue.fade_ms, CROSSFADE_MS);
        assert!(tracks::STAGE_LATE.contains(&late_cue.track.expect("late track")));
    }

    #[test]
    fn every_known_stage_and_alias_maps_to_its_curated_flagship() {
        let cases = [
            ("Stage_Hall of Beginnings", StageId::HallOfBeginnings),
            ("Stage_CopiedCity", StageId::CopiedCity),
            ("Stage_Geometric Citadel", StageId::GeometricCitadel),
            ("Stage_GeometricCitadel", StageId::GeometricCitadel),
            ("Stage_ProtoColony", StageId::ProtoColony),
            ("Stage_VRCHub", StageId::VrcHub),
            ("Stage_GMBigcity", StageId::GmBigCity),
            ("Stage_GMBigcity2", StageId::GmBigCity),
            ("Stage_GMFuncFlat", StageId::GmFuncFlat),
            ("Stage_GMFuncFlat3", StageId::GmFuncFlat),
            ("Stage_GMCarcon", StageId::GmCarCon),
            ("Stage_GMCarCon", StageId::GmCarCon),
            ("Stage_BalboaRuins", StageId::BalboaRuins),
            ("Stage_Hallow", StageId::Hallow),
            ("Stage_CrystalMines", StageId::HalramMines),
            ("Stage_HalramMines", StageId::HalramMines),
            ("Stage_LostElysia", StageId::LostElysia),
            ("Stage_OuterHeven", StageId::OuterHeven),
            ("Stage_OuterHeaven", StageId::OuterHeven),
            ("Stage_CalamityPalace", StageId::CalamityPalace),
            ("Stage_CalamityPalaceV2", StageId::CalamityPalace2),
            ("Stage_AltarOfDestruction", StageId::AltarOfDestruction),
            ("Stage_GroundZero", StageId::GroundZero),
            ("Stage_BringerMothership", StageId::BringerMothership),
        ];
        for (stage_raw, expected_stage) in cases {
            for (phase, tier) in [
                ("0.1", StageTier::Early),
                ("0.5", StageTier::Middle),
                ("0.9", StageTier::Late),
            ] {
                let mut feed = Feed::new();
                let cue = feed
                    .cue(&format!(
                        "ECLIPTICA - now in stage: {stage_raw} on phase: {phase} as class: Blade"
                    ))
                    .expect(stage_raw);
                let pool = expected_stage.tracks_for(tier);
                assert_eq!(
                    cue.track,
                    Some(pool[0]),
                    "{stage_raw} {tier:?} should cue flagship"
                );
                assert_eq!(
                    cue.follow_up,
                    pool.get(1).copied(),
                    "{stage_raw} {tier:?} follow_up should match slot count"
                );
                assert_eq!(
                    feed.director.can_reroll(),
                    pool.len() > 1,
                    "{stage_raw} {tier:?} reroll availability should match slot count"
                );
            }
        }
    }

    #[test]
    fn full_run_from_hall_of_beginnings_escalates_by_phase_even_on_revisited_stages() {
        let mut feed = Feed::new();
        assert_eq!(feed.tick(true), Some(play(tracks::LOBBY, FADE_IN_MS)));
        let hall = feed
            .cue("ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Blade")
            .expect("stage 1 hall")
            .track
            .expect("hall track");
        assert_eq!(
            hall,
            StageId::HallOfBeginnings.tracks_for(StageTier::Early)[0]
        );

        let _ = feed.cue("ECLIPTICA - now in intermission");
        let early = feed
            .cue("ECLIPTICA - now in stage: Stage_ProtoColony on phase: 0.18 as class: Blade")
            .expect("early proto colony")
            .track
            .expect("early track");
        assert_eq!(early, StageId::ProtoColony.tracks_for(StageTier::Early)[0]);

        let _ = feed.cue("ECLIPTICA - now in intermission");
        let mid = feed
            .cue("ECLIPTICA - now in stage: Stage_ProtoColony on phase: 0.50 as class: Blade")
            .expect("mid proto colony")
            .track
            .expect("mid track");
        assert_eq!(mid, StageId::ProtoColony.tracks_for(StageTier::Middle)[0]);
        assert_ne!(early, mid);

        let _ = feed.cue("ECLIPTICA - now in intermission");
        let late = feed
            .cue("ECLIPTICA - now in stage: Stage_ProtoColony on phase: 0.72 as class: Blade")
            .expect("late proto colony")
            .track
            .expect("late track");
        assert_eq!(late, StageId::ProtoColony.tracks_for(StageTier::Late)[0]);
        assert_ne!(mid, late);
        assert_ne!(early, late);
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
    fn boss_intro_and_death_cutscenes_fade_warm_and_blend_in() {
        let mut feed = Feed::new();
        assert!(
            feed.cue("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade")
                .is_some()
        );
        assert_eq!(
            feed.cue("fading out music 6"),
            Some(stop(CUTSCENE_FADE_OUT_MS))
        );
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4"),
            Some(warm_stop(corus_phase_one(), CUTSCENE_FADE_OUT_MS))
        );
        assert_eq!(
            feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: False"),
            None
        );
        assert_eq!(
            feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True"),
            None
        );
        assert_eq!(
            feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: False"),
            Some(play(
                corus_phase_one(),
                corus_phase_one().effective_fade_in_ms(FADE_IN_MS)
            ))
        );
        assert_eq!(
            feed.cue("fading out music 1"),
            Some(stop(DEATH_CUTSCENE_FADE_MS))
        );
        assert_eq!(feed.cue("Boss Corus dead, personal damage dealt: "), None);
        assert_eq!(
            feed.cue("ECLIPTICA - now in intermission"),
            Some(play_chain(
                tracks::INTERMISSION[0],
                FADE_IN_MS,
                tracks::INTERMISSION[1]
            ))
        );
    }

    #[test]
    fn non_immobilizing_boss_intro_expires_after_two_seconds() {
        let mut feed = Feed::new();
        assert!(
            feed.cue("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade")
                .is_some()
        );
        assert_eq!(
            feed.cue("fading out music 6"),
            Some(stop(CUTSCENE_FADE_OUT_MS))
        );
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4"),
            Some(warm_stop(corus_phase_one(), CUTSCENE_FADE_OUT_MS))
        );
        let spawned_at = feed.state.last_timestamp();
        assert_eq!(feed.tick_at(true, spawned_at + 2), None);
        assert_eq!(
            feed.tick_at(true, spawned_at + 3),
            Some(play(
                corus_phase_one(),
                corus_phase_one().effective_fade_in_ms(FADE_IN_MS)
            ))
        );
    }

    #[test]
    fn immobile_before_phase_two_or_gilgamesh_fade_stays_locked_past_two_seconds() {
        let mut phase_feed = Feed::new();
        assert!(
            phase_feed
                .cue("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade")
                .is_some()
        );
        assert_eq!(
            phase_feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4"),
            Some(play(corus_phase_one(), CROSSFADE_MS))
        );
        assert_eq!(
            phase_feed.cue("Boss Corus dead, personal damage dealt: "),
            Some(stop(BOSS_DOWN_FADE_MS))
        );
        assert_eq!(
            phase_feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True"),
            None
        );
        assert_eq!(
            phase_feed.cue("ECLIPTICA - now fighting boss: CorusPhase2(Clone) on phase: 0.4"),
            Some(warm_stop(corus_phase_two(), PHASE_CUTSCENE_FADE_OUT_MS))
        );
        assert_eq!(phase_feed.cue("fading out music 3"), None);
        let phase_locked_at = phase_feed.state.last_timestamp();
        assert_eq!(phase_feed.tick_at(true, phase_locked_at + 5), None);
        assert_eq!(
            phase_feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: False"),
            Some(play(
                corus_phase_two(),
                corus_phase_two().effective_fade_in_ms(FADE_IN_MS)
            ))
        );

        let gilgamesh = track_for("Gilgamesh", 1).expect("Gilgamesh P1");
        let mut gilgamesh_feed = Feed::new();
        assert_eq!(
            gilgamesh_feed
                .cue("ECLIPTICA - now in stage: Stage_Gilgamesh on phase: 1.0 as class: Blade"),
            None
        );
        gilgamesh_feed.line("ECLIPTICA - now fighting boss: Gilgamesh(Clone) on phase: 1.0");
        gilgamesh_feed.line("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True");
        assert_eq!(
            gilgamesh_feed.cue("fading out music 7"),
            Some(warm_stop(gilgamesh, CUTSCENE_FADE_OUT_MS))
        );
        let gilgamesh_locked_at = gilgamesh_feed.state.last_timestamp();
        assert_eq!(gilgamesh_feed.tick_at(true, gilgamesh_locked_at + 5), None);
        assert_eq!(
            gilgamesh_feed
                .cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: False"),
            Some(play(gilgamesh, gilgamesh.effective_fade_in_ms(FADE_IN_MS)))
        );
    }

    #[test]
    fn phase_one_teleporter_bounce_holds_silence_across_long_intro_until_unlock() {
        let grouch = track_for("GoldenGrouch", 1).expect("GoldenGrouch");
        let mut feed = Feed::new();
        assert!(
            feed.cue("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.5 as class: Blade")
                .is_some()
        );
        assert_eq!(
            feed.cue("fading out music 6"),
            Some(stop(CUTSCENE_FADE_OUT_MS))
        );
        assert_eq!(
            feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True"),
            None
        );
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: GoldenGrouch(Clone) on phase: 0.5"),
            Some(warm_stop(grouch, CUTSCENE_FADE_OUT_MS))
        );
        assert_eq!(
            feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: False"),
            None
        );
        assert_eq!(
            feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True"),
            None
        );
        let locked_at = feed.state.last_timestamp();
        assert_eq!(feed.tick_at(true, locked_at + 60), None);
        assert_eq!(
            feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: False"),
            Some(play(grouch, grouch.effective_fade_in_ms(FADE_IN_MS)))
        );
    }

    #[test]
    fn stray_fading_out_music_six_expires_after_timeout_or_combat_damage() {
        let mut feed = Feed::new();
        let stage_cue = feed
            .cue("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade")
            .expect("stage starts");
        let stage_track = stage_cue.track.expect("stage track");
        let stage_follow_up = stage_cue.follow_up.expect("stage follow-up");
        assert_eq!(
            feed.cue("fading out music 6"),
            Some(stop(CUTSCENE_FADE_OUT_MS))
        );
        let faded_at = feed.state.last_timestamp();
        assert_eq!(feed.tick_at(true, faded_at + 15), None);
        assert_eq!(
            feed.tick_at(true, faded_at + 16),
            Some(play_chain(stage_track, FADE_IN_MS, stage_follow_up))
        );

        assert_eq!(
            feed.cue("fading out music 6"),
            Some(stop(CUTSCENE_FADE_OUT_MS))
        );
        assert_eq!(
            feed.cue("Dealing 100 STRIKE damage"),
            Some(play_chain(stage_track, FADE_IN_MS, stage_follow_up))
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
            ending: Ending::None,
            cues: SceneCues::default(),
        };
        let boss_fight = Scene {
            boss: Some("Corus"),
            is_pre_boss: false,
            ..pre_boss.clone()
        };
        let initial_cue = director
            .update(&pre_boss)
            .expect("initial pre-boss stage cue");
        let initial = initial_cue.track.expect("stage track");
        let follow_up = initial_cue.follow_up.expect("stage follow-up");
        assert_eq!(
            director.update(&boss_fight),
            Some(play(corus_phase_one(), CROSSFADE_MS))
        );
        assert_eq!(
            director.update(&pre_boss),
            Some(play_chain(initial, CROSSFADE_MS, follow_up))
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
            feed.cue("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.5 as class: Blade")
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
            assert_eq!(cue.fade_ms, CROSSFADE_MS);
            let next = cue.track.expect("next intermission track");
            assert!(cue.follow_up.is_some_and(|follow_up| follow_up != next));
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

        let citadel_pool = StageId::GeometricCitadel.tracks_for(StageTier::Middle);
        let first_stage = feed
            .cue("ECLIPTICA - now in stage: Stage_GeometricCitadel on phase: 0.4 as class: Blade")
            .expect("stage starts")
            .track
            .expect("citadel flagship");
        assert_eq!(first_stage, citadel_pool[0]);
        let second_cue = feed.director.reroll().expect("stage rerolls");
        assert_eq!(second_cue.fade_ms, CROSSFADE_MS);
        let second_stage = second_cue.track.expect("paired stage track");
        assert_eq!(second_stage, citadel_pool[1]);
        assert_eq!(second_cue.follow_up, Some(citadel_pool[0]));
        assert_eq!(feed.director.active_track(), Some(second_stage));
        assert_eq!(feed.tick(true), None);

        let wrapped = feed
            .director
            .reroll()
            .expect("wraps back to flagship")
            .track
            .expect("flagship again");
        assert_eq!(wrapped, citadel_pool[0]);

        let copied_pool = StageId::CopiedCity.tracks_for(StageTier::Middle);
        let copied_cue = feed
            .cue("ECLIPTICA - now in stage: Stage_CopiedCity on phase: 0.4 as class: Blade")
            .expect("curated stage starts");
        assert_eq!(copied_cue.track, Some(copied_pool[0]));
        assert_eq!(copied_cue.follow_up, Some(copied_pool[1]));
        assert!(feed.director.can_reroll());

        let switched = match feed.director.set_redone_stage_music(false) {
            PoolUpdate::Cue(cue) => cue.track.expect("fallback base track"),
            _ => panic!("turning off redone stage music during added track should switch to base"),
        };
        assert!(tracks::STAGE_MIDDLE.contains(&switched));
        for _ in 0..tracks::STAGE_MIDDLE.len() {
            let next = feed
                .director
                .reroll()
                .expect("base reroll")
                .track
                .expect("base track");
            assert!(tracks::STAGE_MIDDLE.contains(&next));
        }

        let switched_back = match feed.director.set_redone_stage_music(true) {
            PoolUpdate::Cue(cue) => cue.track.expect("redone flagship track"),
            _ => panic!("turning on redone stage music should cue the stage flagship"),
        };
        assert_eq!(switched_back, copied_pool[0]);

        let unknown_first = feed
            .cue("ECLIPTICA - now in stage: Stage_FutureMap on phase: 0.4 as class: Blade")
            .expect("unknown stage starts")
            .track
            .expect("tier fallback track");
        assert!(tracks::STAGE_MIDDLE.contains(&unknown_first));

        assert!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4")
                .is_some()
        );
        assert_eq!(feed.director.reroll(), None);
    }

    #[test]
    fn bringer_mothership_uses_curated_pool_when_redone_and_desert_when_original() {
        let mut feed = Feed::new();
        assert_eq!(feed.tick(true), Some(play(tracks::LOBBY, FADE_IN_MS)));

        let early_pool = StageId::BringerMothership.tracks_for(StageTier::Early);
        let early_cue = feed
            .cue("ECLIPTICA - now in stage: Stage_BringerMothership on phase: 0.1 as class: Blade")
            .expect("mothership early starts");
        assert_eq!(early_cue.track, Some(early_pool[0]));
        assert_eq!(early_cue.follow_up, Some(early_pool[1]));
        assert!(feed.director.can_reroll());

        let PoolUpdate::Cue(switched_early) = feed.director.set_redone_stage_music(false) else {
            panic!("turning off redone on mothership early should switch to desert");
        };
        assert_eq!(switched_early.track, Some(tracks::BRINGER_DESERT));
        assert_eq!(switched_early.follow_up, None);
        assert!(!feed.director.can_reroll());

        let PoolUpdate::Cue(restored_early) = feed.director.set_redone_stage_music(true) else {
            panic!("turning on redone on mothership early should cue mothership flagship");
        };
        assert_eq!(restored_early.track, Some(early_pool[0]));
        assert_eq!(restored_early.follow_up, Some(early_pool[1]));
        assert!(feed.director.can_reroll());

        let mothership_pool = StageId::BringerMothership.tracks_for(StageTier::Late);
        let cue = feed
            .cue("ECLIPTICA - now in stage: Stage_BringerMothership on phase: 0.9 as class: Blade")
            .expect("mothership late starts");
        assert_eq!(cue.track, Some(mothership_pool[0]));
        assert_eq!(cue.follow_up, Some(mothership_pool[1]));
        assert!(feed.director.can_reroll());

        let PoolUpdate::Cue(switched) = feed.director.set_redone_stage_music(false) else {
            panic!("turning off redone stage music on mothership late should switch to desert");
        };
        assert_eq!(switched.track, Some(tracks::BRINGER_DESERT));
        assert!(!feed.director.can_reroll());

        let PoolUpdate::Cue(switched_on) = feed.director.set_redone_stage_music(true) else {
            panic!("turning on redone stage music on mothership late should cue mothership track");
        };
        assert_eq!(switched_on.track, Some(mothership_pool[0]));
        assert_eq!(switched_on.follow_up, Some(mothership_pool[1]));
        assert!(feed.director.can_reroll());

        assert_eq!(
            feed.cue("ECLIPTICA - now in stage: Stage_Bringer on phase: 0.9 as class: Blade"),
            Some(play(tracks::BRINGER_DESERT, CROSSFADE_MS))
        );
        assert!(!feed.director.can_reroll());
    }

    #[test]
    fn consecutive_stage_revisit_avoids_repeating_previous_stage_track() {
        let mut feed = Feed::new();
        assert_eq!(feed.tick(true), Some(play(tracks::LOBBY, FADE_IN_MS)));

        let bigcity_early = StageId::GmBigCity.tracks_for(StageTier::Early);
        let funcflat_early = StageId::GmFuncFlat.tracks_for(StageTier::Early);
        assert_eq!(bigcity_early[1], funcflat_early[0]);

        let first = feed
            .cue("ECLIPTICA - now in stage: Stage_GMBigcity on phase: 0.1 as class: Blade")
            .expect("first bigcity")
            .track
            .expect("first bigcity track");
        assert_eq!(first, bigcity_early[0]);

        let _ = feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.1");
        let _ = feed.cue("Boss Corus dead, personal damage dealt: ");
        let _ = feed.cue("ECLIPTICA - now in intermission");
        let second = feed
            .cue("ECLIPTICA - now in stage: Stage_GMFuncFlat on phase: 0.2 as class: Blade")
            .expect("funcflat")
            .track
            .expect("funcflat track");
        assert_eq!(second, funcflat_early[0]);

        let _ = feed.cue("ECLIPTICA - now fighting boss: Middleman(Clone) on phase: 0.2");
        let _ = feed.cue("Boss Middleman dead, personal damage dealt: ");
        let _ = feed.cue("ECLIPTICA - now in intermission");
        let revisit = feed
            .cue("ECLIPTICA - now in stage: Stage_GMBigcity on phase: 0.25 as class: Blade")
            .expect("revisit bigcity")
            .track
            .expect("revisit bigcity track");
        assert_ne!(
            revisit, second,
            "revisiting a stage whose slot 2 matches the prior stage must not repeat back-to-back"
        );
        assert_eq!(revisit, bigcity_early[0]);
    }

    #[test]
    fn gilgamesh_phase_three_death_fades_out_cutscene_then_enters_end_of_time() {
        let mut feed = Feed::new();
        assert_eq!(feed.tick(true), Some(play(tracks::LOBBY, FADE_IN_MS)));
        assert_eq!(
            feed.cue("ECLIPTICA - now in stage: Stage_Gilgamesh on phase: 1.0 as class: Blade"),
            Some(stop(LEAVE_FADE_MS))
        );
        let gilgamesh_three = track_for("Gilgamesh", 3).expect("Gilgamesh P3");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: GilgameshPhase3(Clone) on phase: 1.0"),
            Some(play(gilgamesh_three, FADE_IN_MS))
        );
        assert_eq!(
            feed.cue("fading out music 1"),
            Some(stop(DEATH_CUTSCENE_FADE_MS))
        );
        assert_eq!(
            feed.cue("Boss GilgameshPhase3 dead, personal damage dealt: "),
            Some(play(tracks::END_OF_TIME, FADE_IN_MS))
        );
        assert_eq!(feed.cue("STRIKE DMG: 12000"), None);
        assert_eq!(
            feed.cue("ECLIPTICA - now in lobby"),
            Some(play(tracks::LOBBY, CROSSFADE_MS))
        );
    }

    #[test]
    fn skip_failed_rerolls_multi_track_pool_and_stops_when_exhausted() {
        let mut feed = Feed::new();
        assert_eq!(feed.tick(true), Some(play(tracks::LOBBY, FADE_IN_MS)));
        assert_eq!(feed.director.skip_failed(tracks::LOBBY.id), None);

        let first = feed
            .cue("ECLIPTICA - now in intermission")
            .expect("intermission starts")
            .track
            .expect("intermission track");
        assert_eq!(feed.director.skip_failed("wrong-id"), None);

        let mut seen = vec![first];
        for _ in 0..tracks::INTERMISSION.len() - 1 {
            let current_id = seen.last().expect("has current").id;
            let cue = feed
                .director
                .skip_failed(current_id)
                .expect("pool skips to another unfailed track");
            let next = cue.track.expect("next track");
            assert!(!seen.contains(&next));
            seen.push(next);
        }
        let last_id = seen.last().expect("has last").id;
        assert_eq!(
            feed.director.skip_failed(last_id),
            None,
            "exhausted pool stops instead of looping"
        );
    }

    #[test]
    fn boss_intro_pre_cues_at_intro_minus_lead_in_with_custom_fade_in() {
        let gilgamesh = track_for("Gilgamesh", 1).expect("Gilgamesh P1");
        let mut gilgamesh_feed = Feed::new();
        assert_eq!(
            gilgamesh_feed
                .cue("ECLIPTICA - now in stage: Stage_Gilgamesh on phase: 1.0 as class: Blade"),
            None
        );
        gilgamesh_feed.line("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True");
        assert_eq!(
            gilgamesh_feed.cue("ECLIPTICA - now fighting boss: Gilgamesh(Clone) on phase: 1.0"),
            Some(warm_stop(gilgamesh, CUTSCENE_FADE_OUT_MS))
        );
        let gilgamesh_start_ms = gilgamesh_feed.state.last_timestamp() * 1000;
        assert_eq!(
            gilgamesh_feed.tick_at_ms(true, gilgamesh_start_ms + 97_599),
            None
        );
        assert_eq!(
            gilgamesh_feed.tick_at_ms(true, gilgamesh_start_ms + 97_600),
            Some(play(gilgamesh, gilgamesh.effective_fade_in_ms(FADE_IN_MS)))
        );
        gilgamesh_feed.seconds += 112;
        assert_eq!(
            gilgamesh_feed
                .cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: False"),
            None
        );

        let buff_noob = track_for("BuffNoob", 1).expect("BuffNoob");
        let mut buff_feed = Feed::new();
        assert!(
            buff_feed
                .cue("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.2 as class: Blade")
                .is_some()
        );
        assert_eq!(
            buff_feed.cue("fading out music 6"),
            Some(stop(CUTSCENE_FADE_OUT_MS))
        );
        buff_feed.line("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True");
        assert_eq!(
            buff_feed.cue("ECLIPTICA - now fighting boss: BuffNoob(Clone) on phase: 0.2"),
            Some(warm_stop(buff_noob, CUTSCENE_FADE_OUT_MS))
        );
        let buff_start_ms = buff_feed.state.last_timestamp() * 1000;
        assert_eq!(buff_feed.tick_at_ms(true, buff_start_ms + 23_529), None);
        assert_eq!(
            buff_feed.tick_at_ms(true, buff_start_ms + 23_530),
            Some(play(buff_noob, buff_noob.effective_fade_in_ms(FADE_IN_MS)))
        );

        let corus = corus_phase_one();
        let mut corus_feed = Feed::new();
        assert!(
            corus_feed
                .cue("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade")
                .is_some()
        );
        corus_feed.line("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True");
        assert_eq!(
            corus_feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4"),
            Some(warm_stop(corus, CUTSCENE_FADE_OUT_MS))
        );
        let corus_start_ms = corus_feed.state.last_timestamp() * 1000;
        assert_eq!(corus_feed.tick_at_ms(true, corus_start_ms + 14_799), None);
        assert_eq!(
            corus_feed.tick_at_ms(true, corus_start_ms + 14_800),
            Some(play(corus, 2_200))
        );
    }

    #[test]
    fn gilgamesh_phase_three_midfight_fade_zero_pre_cues_climax_and_anchors_immobile() {
        let gilgamesh_three = track_for("Gilgamesh", 3).expect("Gilgamesh P3");
        let mut feed = Feed::new();
        assert_eq!(
            feed.cue("ECLIPTICA - now in stage: Stage_Gilgamesh on phase: 1.0 as class: Blade"),
            None
        );
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: GilgameshPhase3(Clone) on phase: 1.0"),
            Some(play(gilgamesh_three, FADE_IN_MS))
        );
        feed.line("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True");
        let immobile_start_ms = feed.state.last_timestamp() * 1000;
        assert_eq!(
            feed.cue("fading out music 0"),
            Some(warm_stop(
                tracks::GILGAMESH_CLIMAX,
                PHASE_CUTSCENE_FADE_OUT_MS
            ))
        );
        assert_eq!(feed.tick_at_ms(true, immobile_start_ms + 14_699), None);
        assert_eq!(
            feed.tick_at_ms(true, immobile_start_ms + 14_700),
            Some(play(
                tracks::GILGAMESH_CLIMAX,
                tracks::GILGAMESH_CLIMAX.effective_fade_in_ms(FADE_IN_MS)
            ))
        );
        assert_eq!(
            feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: False"),
            None
        );
    }

    #[test]
    fn gilgamesh_phase_two_and_v065_bosses_pre_cue_their_buildups_before_unlock() {
        for (boss_line, phase_two_fade, boss_name, phase, expected_trigger_ms) in [
            (
                "ECLIPTICA - now fighting boss: GilgameshPhase2(Clone) on phase: 1.0",
                true,
                "Gilgamesh",
                2,
                5_600u64,
            ),
            (
                "ECLIPTICA - now fighting boss: DoctorBeefcake(Clone) on phase: 0.38",
                false,
                "DoctorBeefcake",
                1,
                18_500u64,
            ),
            (
                "ECLIPTICA - now fighting boss: ERNASlicer(Clone) on phase: 0.71",
                false,
                "ERNASlicer",
                1,
                29_700u64,
            ),
            (
                "ECLIPTICA - now fighting boss: YukiPhase2(Clone) on phase: 0.62",
                true,
                "Yuki",
                2,
                3_800u64,
            ),
            (
                "ECLIPTICA - now fighting boss: JimBringerPhase2(Clone) on phase: 1.0",
                true,
                "JimBringer",
                2,
                165_600u64,
            ),
            (
                "ECLIPTICA - now fighting boss: Pandora(Clone) on phase: 0.81",
                false,
                "Pandora",
                1,
                3_500u64,
            ),
        ] {
            let expected_track = track_for(boss_name, phase).expect(boss_name);
            let mut feed = Feed::new();
            feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.5 as class: Blade");
            if phase_two_fade {
                feed.line(boss_line);
                feed.line("fading out music 3");
                feed.line("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True");
            } else {
                feed.line("fading out music 6");
                feed.line("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True");
                feed.line(boss_line);
            }
            let expected_fade_out = if phase > 1 {
                PHASE_CUTSCENE_FADE_OUT_MS
            } else {
                CUTSCENE_FADE_OUT_MS
            };
            assert_eq!(
                feed.tick(true),
                Some(warm_stop(expected_track, expected_fade_out)),
                "{boss_name} P{phase} warms during intro"
            );
            let start_ms = feed
                .state
                .boss_intro_since_at(feed.state.last_timestamp())
                .expect("intro should be active")
                * 1000;
            assert_eq!(
                feed.tick_at_ms(true, start_ms + expected_trigger_ms - 1),
                None,
                "{boss_name} P{phase} waits until exact buildup lead"
            );
            assert_eq!(
                feed.tick_at_ms(true, start_ms + expected_trigger_ms),
                Some(play(
                    expected_track,
                    expected_track.effective_fade_in_ms(FADE_IN_MS)
                )),
                "{boss_name} P{phase} pre-cues before unlock"
            );
            feed.seconds = (start_ms + expected_trigger_ms) / 1000 + 4;
            assert_eq!(
                feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: False"),
                None,
                "{boss_name} P{phase} continues seamlessly on unlock"
            );
        }
    }

    #[test]
    fn phase_two_death_fade_and_same_second_carryover_damage_keep_intro_until_pre_cue() {
        let corus_one = track_for("Corus", 1).expect("Corus P1");
        let corus_two = track_for("Corus", 2).expect("Corus P2");
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.7 as class: Blade");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.7"),
            Some(play(corus_one, corus_one.effective_fade_in_ms(FADE_IN_MS)))
        );
        feed.line("Dealing 100 STRIKE damage");
        let transition_ts = feed.state.last_timestamp() + 1;
        feed.state
            .feed_message(transition_ts, "Boss Corus dead, personal damage dealt: ");
        feed.state.feed_message(transition_ts, "fading out music 2");
        feed.state.feed_message(
            transition_ts,
            "ECLIPTICA - now fighting boss: CorusPhase2(Clone) on phase: 0.7",
        );
        assert_eq!(
            feed.tick(true),
            Some(warm_stop(corus_two, PHASE_CUTSCENE_FADE_OUT_MS)),
            "phase 2 spawn right after fade 2 must warm instead of flashing play"
        );
        feed.state.feed_message(transition_ts, "fading out music 3");
        feed.state
            .feed_message(transition_ts, "Dealing 38 STRIKE damage");
        feed.state.feed_message(
            transition_ts,
            "[VRCVrIkController] [IK Debug Log] Immobile status changed to: True",
        );
        assert_eq!(
            feed.tick(true),
            None,
            "same-second carryover damage before Immobile:True must not kill intro"
        );
        let start_ms = transition_ts * 1000;
        assert_eq!(feed.tick_at_ms(true, start_ms + 7_799), None);
        assert_eq!(
            feed.tick_at_ms(true, start_ms + 7_800),
            Some(play(corus_two, corus_two.effective_fade_in_ms(FADE_IN_MS)))
        );
    }

    #[test]
    fn midfight_immobile_pre_cues_oone_and_m41d_and_recovers_from_brief_grabs() {
        let oone_one = track_for("Oone", 1).expect("Oone P1");
        let oone_two = track_for("Oone", 2).expect("Oone P2");
        let mut oone_feed = Feed::new();
        oone_feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.9 as class: Blade");
        assert_eq!(
            oone_feed.cue("ECLIPTICA - now fighting boss: Oone(Clone) on phase: 0.9"),
            Some(play(oone_one, oone_one.effective_fade_in_ms(FADE_IN_MS)))
        );
        assert_eq!(
            oone_feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True"),
            None
        );
        let imm_start_ms = oone_feed.state.last_timestamp() * 1000;
        assert_eq!(oone_feed.tick_at_ms(true, imm_start_ms + 999), None);
        assert_eq!(
            oone_feed.tick_at_ms(true, imm_start_ms + 1_000),
            Some(warm_stop(oone_two, PHASE_CUTSCENE_FADE_OUT_MS))
        );
        oone_feed.seconds += 3;
        assert_eq!(
            oone_feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: False"),
            Some(play(oone_one, oone_one.effective_fade_in_ms(FADE_IN_MS)))
        );

        assert_eq!(
            oone_feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True"),
            None
        );
        let transition_start_ms = oone_feed.state.last_timestamp() * 1000;
        assert_eq!(
            oone_feed.tick_at_ms(true, transition_start_ms + 1_000),
            Some(warm_stop(oone_two, PHASE_CUTSCENE_FADE_OUT_MS))
        );
        assert_eq!(
            oone_feed.tick_at_ms(true, transition_start_ms + 10_799),
            None
        );
        assert_eq!(
            oone_feed.tick_at_ms(true, transition_start_ms + 10_800),
            Some(play(oone_two, oone_two.effective_fade_in_ms(FADE_IN_MS)))
        );
        oone_feed.seconds += 24;
        assert_eq!(
            oone_feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: False"),
            None
        );

        let m41d_one = track_for("M41D", 1).expect("M41D P1");
        let m41d_two = track_for("M41D", 2).expect("M41D P2");
        let mut m41d_feed = Feed::new();
        m41d_feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.6 as class: Blade");
        assert_eq!(
            m41d_feed.cue("ECLIPTICA - now fighting boss: M41D(Clone) on phase: 0.6"),
            Some(play(m41d_one, m41d_one.effective_fade_in_ms(FADE_IN_MS)))
        );
        assert_eq!(
            m41d_feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True"),
            None
        );
        let m41d_start_ms = m41d_feed.state.last_timestamp() * 1000;
        assert_eq!(m41d_feed.tick_at_ms(true, m41d_start_ms + 999), None);
        assert_eq!(
            m41d_feed.tick_at_ms(true, m41d_start_ms + 1_000),
            Some(warm_stop(m41d_two, PHASE_CUTSCENE_FADE_OUT_MS))
        );
        assert_eq!(m41d_feed.tick_at_ms(true, m41d_start_ms + 2_499), None);
        assert_eq!(
            m41d_feed.tick_at_ms(true, m41d_start_ms + 2_500),
            Some(play(m41d_two, m41d_two.effective_fade_in_ms(FADE_IN_MS)))
        );
        m41d_feed.seconds += 6;
        assert_eq!(
            m41d_feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: False"),
            None
        );

        let onyx_one = track_for("OnyxPilot", 1).expect("OnyxPilot P1");
        let onyx_two = track_for("OnyxPilot", 2).expect("OnyxPilot P2");
        let mut onyx_feed = Feed::new();
        onyx_feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.9 as class: Blade");
        assert_eq!(
            onyx_feed.cue("ECLIPTICA - now fighting boss: OnyxPilot(Clone) on phase: 0.9"),
            Some(play(onyx_one, onyx_one.effective_fade_in_ms(FADE_IN_MS)))
        );
        assert_eq!(
            onyx_feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True"),
            None
        );
        let onyx_start_ms = onyx_feed.state.last_timestamp() * 1000;
        assert_eq!(
            onyx_feed.tick_at_ms(true, onyx_start_ms + 1_000),
            Some(warm_stop(onyx_two, PHASE_CUTSCENE_FADE_OUT_MS))
        );
        onyx_feed.seconds += 6;
        assert_eq!(
            onyx_feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: False"),
            Some(play(onyx_two, onyx_two.effective_fade_in_ms(FADE_IN_MS)))
        );
    }

    #[test]
    fn live_cutscene_elapsed_override_triggers_without_log_second_drift() {
        let beefcake = track_for("DoctorBeefcake", 1).expect("DoctorBeefcake");
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.38 as class: Blade");
        feed.line("fading out music 6");
        feed.line("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True");
        feed.line("ECLIPTICA - now fighting boss: DoctorBeefcake(Clone) on phase: 0.38");
        assert_eq!(
            feed.tick(true),
            Some(warm_stop(beefcake, CUTSCENE_FADE_OUT_MS))
        );
        let now = feed.state.last_timestamp();
        let before = Scene::of_at_live_ms(&feed.state, true, now, now * 1000, Some(18_499));
        assert_eq!(feed.director.update(&before), None);
        let at_drop = Scene::of_at_live_ms(&feed.state, true, now, now * 1000, Some(18_500));
        assert_eq!(
            feed.director.update(&at_drop),
            Some(play(beefcake, beefcake.effective_fade_in_ms(FADE_IN_MS)))
        );
    }

    #[test]
    fn midfight_subphase_switches_oone_m41d_and_onyx_pilot_to_phase_two() {
        for (boss, hold_secs) in [("Oone", 24u64), ("M41D", 6u64), ("OnyxPilot", 6u64)] {
            let phase_one = track_for(boss, 1).expect("boss P1");
            let phase_two = track_for(boss, 2).expect("boss P2");
            let mut feed = Feed::new();
            feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.6 as class: Blade");
            assert_eq!(
                feed.cue(&format!(
                    "ECLIPTICA - now fighting boss: {boss}(Clone) on phase: 0.6"
                )),
                Some(play(phase_one, phase_one.effective_fade_in_ms(FADE_IN_MS))),
                "{boss} P1"
            );
            assert_eq!(
                feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True"),
                None
            );
            feed.seconds += hold_secs;
            assert_eq!(
                feed.cue("[VRCVrIkController] [IK Debug Log] Immobile status changed to: False"),
                Some(play(phase_two, BOSS_PHASE_CROSSFADE_MS)),
                "{boss} P2 subphase"
            );
        }
    }

    #[test]
    fn fade_five_fades_out_end_of_time_before_lobby() {
        let gilgamesh_three = track_for("Gilgamesh", 3).expect("Gilgamesh P3");
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_Gilgamesh on phase: 1.0 as class: Blade");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: GilgameshPhase3(Clone) on phase: 1.0"),
            Some(play(gilgamesh_three, FADE_IN_MS))
        );
        assert_eq!(
            feed.cue("Boss GilgameshPhase3 dead, personal damage dealt: "),
            Some(play(tracks::END_OF_TIME, FADE_IN_MS))
        );
        assert_eq!(feed.cue("fading out music 5"), Some(stop(LEAVE_FADE_MS)));
        assert_eq!(
            feed.cue("ECLIPTICA - now in lobby"),
            Some(play(tracks::LOBBY, FADE_IN_MS))
        );
    }

    #[test]
    fn pool_playlist_rotation_sets_follow_up_and_advances_seamlessly() {
        let mut feed = Feed::new();
        assert_eq!(feed.tick(true), Some(play(tracks::LOBBY, FADE_IN_MS)));

        let intermission = feed
            .cue("ECLIPTICA - now in intermission")
            .expect("intermission starts");
        assert_eq!(
            intermission,
            play_chain(
                tracks::INTERMISSION[0],
                CROSSFADE_MS,
                tracks::INTERMISSION[1]
            )
        );
        assert_eq!(feed.tick(true), None);
        assert_eq!(
            feed.director.accept_follow_up(tracks::INTERMISSION[1].id),
            Some((tracks::INTERMISSION[1], tracks::INTERMISSION[2]))
        );
        assert_eq!(feed.director.active_track(), Some(tracks::INTERMISSION[1]));
        assert_eq!(feed.director.follow_up(), Some(tracks::INTERMISSION[2]));
        assert_eq!(feed.tick(true), None);

        let stage_cue = feed
            .cue("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade")
            .expect("stage starts");
        let first_stage = stage_cue.track.expect("first stage track");
        let second_stage = stage_cue.follow_up.expect("second stage track");
        assert_ne!(first_stage, second_stage);
        let (started, third_stage) = feed
            .director
            .accept_follow_up(second_stage.id)
            .expect("stage rotation advances");
        assert_eq!(started, second_stage);
        assert_ne!(third_stage, second_stage);
        assert_eq!(feed.director.active_track(), Some(second_stage));
        assert_eq!(feed.tick(true), None);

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
        assert_eq!(feed.director.accept_follow_up(tracks::END_OF_TIME.id), None);
    }

    #[test]
    fn yuki_phase_two_same_second_immobile_bounce_keeps_intro_cutscene() {
        let yuki_one = yuki_phase_one();
        let yuki_two = track_for("Yuki", 2).expect("Yuki P2");
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.62 as class: Blade");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Yuki(Clone) on phase: 0.62"),
            Some(play(yuki_one, yuki_one.effective_fade_in_ms(FADE_IN_MS)))
        );
        let ts = feed.state.last_timestamp() + 10;
        feed.state
            .feed_message(ts, "Boss Yuki dead, personal damage dealt: ");
        feed.state.feed_message(ts, "fading out music 2");
        feed.state.feed_message(
            ts,
            "ECLIPTICA - now fighting boss: YukiPhase2(Clone) on phase: 0.62",
        );
        assert_eq!(
            feed.tick_at(true, ts),
            Some(warm_stop(yuki_two, PHASE_CUTSCENE_FADE_OUT_MS))
        );
        feed.state.feed_message(ts, "fading out music 3");
        feed.state.feed_message(
            ts,
            "[VRCVrIkController] [IK Debug Log] Immobile status changed to: True",
        );
        assert_eq!(feed.tick_at(true, ts), None);
        feed.state.feed_message(
            ts,
            "[VRCVrIkController] [IK Debug Log] Immobile status changed to: False",
        );
        assert_eq!(
            feed.tick_at(true, ts),
            None,
            "same-second IK release bounce must not end YukiPhase2 intro"
        );
        feed.state.feed_message(
            ts,
            "[VRCVrIkController] [IK Debug Log] Immobile status changed to: True",
        );
        assert_eq!(feed.tick_at(true, ts), None);
        assert_eq!(feed.tick_at_ms(true, ts * 1000 + 3_799), None);
        assert_eq!(
            feed.tick_at_ms(true, ts * 1000 + 3_800),
            Some(play(yuki_two, yuki_two.effective_fade_in_ms(FADE_IN_MS)))
        );
    }

    #[test]
    fn player_death_and_revive_during_subphase_boss_never_triggers_phase_two() {
        let oone_one = track_for("Oone", 1).expect("Oone P1");
        let oone_two = track_for("Oone", 2).expect("Oone P2");
        let mut feed = Feed::new();
        feed.line("ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.9 as class: Blade");
        assert_eq!(
            feed.cue("ECLIPTICA - now fighting boss: Oone(Clone) on phase: 0.9"),
            Some(play(oone_one, oone_one.effective_fade_in_ms(FADE_IN_MS)))
        );

        let die_ts = feed.state.last_timestamp() + 5;
        feed.state.feed_message(
            die_ts,
            "[VRCVrIkController] [IK Debug Log] Immobile status changed to: True",
        );
        feed.state
            .feed_message(die_ts, "Local controller dead, switching off.");
        assert_eq!(
            feed.tick_at_ms(true, die_ts * 1000 + 5_000),
            None,
            "player death must not fade out Oone P1 for a fake mid-fight cutscene"
        );
        feed.state.feed_message(
            die_ts + 12,
            "[VRCVrIkController] [IK Debug Log] Immobile status changed to: False",
        );
        assert_eq!(
            feed.tick_at(true, die_ts + 12),
            None,
            "reviving after 12s dead must not flip Oone to P2"
        );
        assert_eq!(feed.state.boss_subphase(), 0);

        let die_two = die_ts + 20;
        feed.state
            .feed_message(die_two, "Local controller dead, switching off.");
        feed.state.feed_message(
            die_two,
            "[VRCVrIkController] [IK Debug Log] Immobile status changed to: True",
        );
        assert_eq!(feed.tick_at_ms(true, die_two * 1000 + 2_000), None);
        feed.state.feed_message(
            die_two + 14,
            "[VRCVrIkController] [IK Debug Log] Immobile status changed to: False",
        );
        assert_eq!(feed.tick_at(true, die_two + 14), None);
        assert_eq!(feed.state.boss_subphase(), 0);

        let real_p2 = die_two + 30;
        feed.state.feed_message(
            real_p2,
            "[VRCVrIkController] [IK Debug Log] Immobile status changed to: True",
        );
        assert_eq!(
            feed.tick_at_ms(true, real_p2 * 1000 + 1_000),
            Some(warm_stop(oone_two, PHASE_CUTSCENE_FADE_OUT_MS))
        );
        feed.state.feed_message(
            real_p2 + 24,
            "[VRCVrIkController] [IK Debug Log] Immobile status changed to: False",
        );
        assert_eq!(feed.state.boss_subphase(), 1);
    }

    #[test]
    fn gilgamesh_stage_entry_warms_without_flashing_before_fade_seven() {
        let gilgamesh = track_for("Gilgamesh", 1).expect("Gilgamesh P1");
        let mut feed = Feed::new();
        assert_eq!(
            feed.cue("ECLIPTICA - now in stage: Stage_Gilgamesh on phase: 1.0 as class: Blade"),
            None
        );
        let ts = feed.state.last_timestamp() + 10;
        feed.state.feed_message(
            ts,
            "ECLIPTICA - now fighting boss: Gilgamesh(Clone) on phase: 1",
        );
        assert_eq!(
            feed.tick_at(true, ts),
            Some(warm_stop(gilgamesh, CUTSCENE_FADE_OUT_MS)),
            "Gilgamesh P1 must warm immediately instead of flashing play before fade 7"
        );
        feed.state.feed_message(ts, "fading out music 7");
        feed.state.feed_message(
            ts,
            "[VRCVrIkController] [IK Debug Log] Immobile status changed to: True",
        );
        assert_eq!(feed.tick_at(true, ts), None);
        assert_eq!(feed.tick_at_ms(true, ts * 1000 + 97_599), None);
        assert_eq!(
            feed.tick_at_ms(true, ts * 1000 + 97_600),
            Some(play(gilgamesh, gilgamesh.effective_fade_in_ms(FADE_IN_MS)))
        );
    }
}
