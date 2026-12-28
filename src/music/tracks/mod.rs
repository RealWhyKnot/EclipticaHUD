use super::catalog;
use super::pcm::{MICRO_ALIGN_PAD_MS, SEAMLESS_LOOP_MS};

pub(crate) use super::id::VideoId;

pub(crate) const TRIM_MARGIN_MS: u32 = 250;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CacheWindow {
    pub start_ms: u32,
    pub end_ms: u32,
}

impl CacheWindow {
    pub(crate) const FULL: CacheWindow = CacheWindow {
        start_ms: 0,
        end_ms: 0,
    };

    pub(crate) const fn covers(self, needed: CacheWindow) -> bool {
        self.start_ms <= needed.start_ms
            && (self.end_ms == 0 || (needed.end_ms > 0 && needed.end_ms <= self.end_ms))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Track {
    pub id: VideoId,
    pub start_ms: u32,
    pub loop_start_ms: u32,
    pub loop_end_ms: u32,
    pub skip_start_ms: u32,
    pub skip_end_ms: u32,
    pub lead_in_ms: u32,
    pub fade_in_ms: u32,
    pub loop_fade_ms: u32,
    pub is_looping: bool,
}

impl Track {
    #[cfg(test)]
    pub(crate) const fn from(id: &'static str) -> Track {
        Track {
            id: VideoId::new(id),
            start_ms: 0,
            loop_start_ms: 0,
            loop_end_ms: 0,
            skip_start_ms: 0,
            skip_end_ms: 0,
            lead_in_ms: 0,
            fade_in_ms: 0,
            loop_fade_ms: 0,
            is_looping: true,
        }
    }

    #[cfg(test)]
    pub(crate) const fn looped(
        id: &'static str,
        start_ms: u32,
        loop_start_ms: u32,
        loop_end_ms: u32,
    ) -> Track {
        Track {
            id: VideoId::new(id),
            start_ms,
            loop_start_ms,
            loop_end_ms,
            skip_start_ms: 0,
            skip_end_ms: 0,
            lead_in_ms: 0,
            fade_in_ms: 0,
            loop_fade_ms: 0,
            is_looping: true,
        }
    }

    #[cfg(test)]
    pub(crate) const fn with_skip(
        id: &'static str,
        start_ms: u32,
        loop_start_ms: u32,
        loop_end_ms: u32,
        skip_start_ms: u32,
        skip_end_ms: u32,
    ) -> Track {
        Track {
            id: VideoId::new(id),
            start_ms,
            loop_start_ms,
            loop_end_ms,
            skip_start_ms,
            skip_end_ms,
            lead_in_ms: 0,
            fade_in_ms: 0,
            loop_fade_ms: 0,
            is_looping: true,
        }
    }

    #[cfg(test)]
    pub(crate) const fn one_shot(id: &'static str, start_ms: u32, end_ms: u32) -> Track {
        Track {
            id: VideoId::new(id),
            start_ms,
            loop_start_ms: 0,
            loop_end_ms: end_ms,
            skip_start_ms: 0,
            skip_end_ms: 0,
            lead_in_ms: 0,
            fade_in_ms: 0,
            loop_fade_ms: 0,
            is_looping: false,
        }
    }

    #[cfg(test)]
    pub(crate) const fn with_entry(mut self, lead_in_ms: u32, fade_in_ms: u32) -> Track {
        self.lead_in_ms = lead_in_ms;
        self.fade_in_ms = fade_in_ms;
        self
    }

    #[cfg(test)]
    pub(crate) const fn with_loop_fade(mut self, loop_fade_ms: u32) -> Track {
        self.loop_fade_ms = loop_fade_ms;
        self
    }

    pub(crate) const fn effective_fade_in_ms(self, default_ms: u32) -> u32 {
        if self.fade_in_ms > 0 {
            self.fade_in_ms
        } else {
            default_ms
        }
    }

    pub(crate) const fn has_skip(self) -> bool {
        self.skip_end_ms > self.skip_start_ms
    }

    pub(crate) const fn needed_window(self) -> CacheWindow {
        let mut start = if self.is_looping && self.loop_start_ms > 0 {
            if self.loop_start_ms < self.start_ms {
                self.loop_start_ms
            } else {
                self.start_ms
            }
        } else {
            self.start_ms
        };
        if self.is_looping && self.loop_start_ms > 0 {
            let pre_loop_pad = if self.loop_fade_ms > 0 {
                self.loop_fade_ms
            } else {
                SEAMLESS_LOOP_MS
            }
            .saturating_add(MICRO_ALIGN_PAD_MS);
            let pre_loop = self.loop_start_ms.saturating_sub(pre_loop_pad);
            if pre_loop < start {
                start = pre_loop;
            }
        }
        CacheWindow {
            start_ms: start,
            end_ms: self.loop_end_ms,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum StageTier {
    Early,
    Middle,
    Late,
}

impl StageTier {
    #[cfg(test)]
    pub(crate) const ALL: [StageTier; 3] = [StageTier::Early, StageTier::Middle, StageTier::Late];
}

pub(crate) fn lobby() -> Track {
    catalog::snapshot().lobby
}

pub(crate) fn bringer_desert() -> Track {
    catalog::snapshot().bringer_desert
}

pub(crate) fn jim_ending() -> Track {
    catalog::snapshot().jim_ending
}

pub(crate) fn end_of_time() -> Track {
    catalog::snapshot().end_of_time
}

#[cfg(test)]
pub(crate) fn gilgamesh_climax() -> Track {
    catalog::snapshot().gilgamesh_climax
}

pub(crate) fn intermission() -> Vec<Track> {
    catalog::snapshot().intermission.clone()
}

pub(crate) fn stage_early() -> Vec<Track> {
    catalog::snapshot().stage_early.clone()
}

pub(crate) fn stage_middle() -> Vec<Track> {
    catalog::snapshot().stage_middle.clone()
}

pub(crate) fn stage_late() -> Vec<Track> {
    catalog::snapshot().stage_late.clone()
}

pub(crate) fn stage_key_for(normalized: &str) -> Option<String> {
    catalog::snapshot().stage_key_for(normalized)
}

pub(crate) fn stage_tracks(stage_key: &str, tier: StageTier) -> Vec<Track> {
    catalog::snapshot().stage_tracks(stage_key, tier).to_vec()
}

pub(crate) fn track_for(base: &str, phase: u32) -> Option<Track> {
    catalog::snapshot().track_for(base, phase)
}

pub(crate) fn track_for_boss(base: &str, phase: u32, subphase: u8) -> Option<Track> {
    catalog::snapshot().track_for_boss(base, phase, subphase)
}

pub(crate) fn named(selector: &str) -> Option<Track> {
    catalog::snapshot().named(selector)
}

pub(crate) fn next_phase(track: Track) -> Option<Track> {
    catalog::snapshot().next_phase(track)
}

pub(crate) fn track_by_id(id: &str) -> Option<Track> {
    catalog::snapshot().track_by_id(id)
}

pub(crate) fn cache_window(id: &str) -> CacheWindow {
    catalog::snapshot().cache_window(id)
}

pub(crate) fn all() -> Vec<VideoId> {
    catalog::snapshot().all_ids()
}

#[cfg(test)]
pub(crate) fn prefetch_order() -> Vec<VideoId> {
    prefetch_order_for(true)
}

pub(crate) fn prefetch_order_for(include_redone_stage: bool) -> Vec<VideoId> {
    catalog::snapshot().prefetch_order(include_redone_stage)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::run::phase_number;
    use crate::music::id::is_youtube_id;

    fn boss_track(boss: &str) -> Option<Track> {
        track_for(boss, phase_number(boss))
    }

    fn boss_id(boss: &str) -> Option<VideoId> {
        boss_track(boss).map(|track| track.id)
    }

    #[test]
    fn boss_lookup_resolves_all_38_bosses_and_aliases() {
        assert_eq!(boss_track("ERNASlicer(Clone)"), track_for("ERNA Slicer", 1));
        assert_eq!(
            boss_track("ERNASlicer(Clone)"),
            Some(Track::looped("aCu93MKq7ec", 16_000, 52_001, 222_231).with_entry(9_400, 1_200))
        );
        assert_eq!(
            boss_track("DoctorBeefcake(Clone)"),
            Some(Track::looped("eCf5RFjRy7M", 6_100, 60_812, 165_812).with_entry(5_500, 1_000))
        );
        assert_eq!(boss_track("QueenVolt(Clone)"), track_for("Zaveah", 1));
        assert_eq!(boss_id("ConeHeadPhase3"), Some(VideoId::new("MeZ6ECW4tWk")));
        assert_eq!(boss_id("AntKingPhase3"), Some(VideoId::new("E-ioB0f0Ot0")));
        assert_eq!(
            boss_id("JimBringerPhase4"),
            Some(VideoId::new("kxrsAVfW4Nw"))
        );
        assert_eq!(track_for("Corus", 0), track_for("Corus", 1));
        assert_eq!(boss_track("SomeNewBoss"), None);
    }

    #[test]
    fn next_phase_chains_multi_phase_bosses_and_endings() {
        let cat = catalog::snapshot();
        let gilgamesh_one = boss_track("Gilgamesh").expect("Gilgamesh P1");
        let gilgamesh_two = boss_track("GilgameshPhase2").expect("Gilgamesh P2");
        let gilgamesh_three = boss_track("GilgameshPhase3").expect("Gilgamesh P3");
        assert_eq!(next_phase(gilgamesh_one), Some(gilgamesh_two));
        assert_eq!(next_phase(gilgamesh_two), Some(gilgamesh_three));
        assert_eq!(next_phase(gilgamesh_three), Some(cat.gilgamesh_climax));
        assert_eq!(next_phase(cat.gilgamesh_climax), Some(cat.end_of_time));
        assert_eq!(
            next_phase(boss_track("JimBringerPhase3").expect("Jim P3")),
            Some(cat.jim_ending)
        );
        assert_eq!(next_phase(cat.jim_ending), Some(cat.end_of_time));

        for boss in [
            "M41D",
            "Oone",
            "Pandora",
            "Yuki",
            "ManalyteAncient",
            "AntKing",
            "ConeHead",
            "Bravera",
            "Mephiel",
            "OnyxPilot",
        ] {
            let phase_one = boss_track(boss).expect("boss P1");
            let phase_two = track_for(boss, 2).expect("boss P2");
            assert_eq!(next_phase(phase_one), Some(phase_two), "{boss}");
            assert_eq!(next_phase(phase_two), None, "{boss} P2 has no next phase");
        }
    }

    #[test]
    fn every_id_is_a_youtube_id_and_safe_as_a_file_name() {
        let cat = catalog::snapshot();
        let track_ids = all();
        assert_eq!(track_ids.len(), 129);
        assert!(track_ids.iter().all(|id| is_youtube_id(id.as_str())));
        let mut folded: Vec<String> = track_ids
            .iter()
            .map(|id| id.as_str().to_ascii_lowercase())
            .collect();
        folded.sort();
        folded.dedup();
        assert_eq!(folded.len(), track_ids.len());

        let boss_id_set: std::collections::HashSet<VideoId> =
            cat.boss_tracks().map(|track| track.id).collect();
        for track in cat.non_boss_tracks() {
            assert!(
                !boss_id_set.contains(&track.id),
                "stage/non-boss track {} duplicates a boss video id",
                track.id
            );
        }

        let ordered = prefetch_order();
        assert_eq!(ordered.len(), track_ids.len());
        assert_eq!(ordered[0], cat.lobby.id);
        let hall_early = stage_tracks("hallofbeginnings", StageTier::Early);
        assert_eq!(hall_early, vec![cat.stage_early[4]]);
        assert_eq!(ordered[1], hall_early[0].id);
        assert_eq!(ordered[2], cat.stage_early[0].id);
        assert_eq!(ordered[1 + cat.stage_early.len()], cat.intermission[0].id);

        let base_only = prefetch_order_for(false);
        assert_eq!(base_only.len(), 79);
        assert_eq!(base_only[0], cat.lobby.id);
        assert_eq!(base_only[1], cat.stage_early[0].id);
        for redone in cat.redone_stage_tracks() {
            assert!(!base_only.contains(&redone.id));
        }
    }

    #[test]
    fn curated_stage_playlists_have_unique_single_track_slots() {
        let cat = catalog::snapshot();
        let mut flagships = std::collections::HashSet::new();
        for stage_key in &cat.stage_order {
            let early = cat.stage_tracks(stage_key, StageTier::Early);
            let middle = cat.stage_tracks(stage_key, StageTier::Middle);
            let late = cat.stage_tracks(stage_key, StageTier::Late);
            if stage_key == "hallofbeginnings" {
                for pool in [early, middle, late] {
                    assert_eq!(pool, &[cat.stage_early[4]]);
                }
                assert!(flagships.insert(early[0]));
                continue;
            }
            for (tier, pool) in [
                (StageTier::Early, early),
                (StageTier::Middle, middle),
                (StageTier::Late, late),
            ] {
                assert_eq!(
                    pool.len(),
                    1,
                    "{stage_key} {tier:?} should have a single looping Slot 1 track"
                );
                assert!(
                    flagships.insert(pool[0]),
                    "{stage_key} {tier:?} flagship {} duplicates another stage flagship",
                    pool[0].id
                );
            }
        }
        assert_eq!(flagships.len(), (cat.stage_order.len() - 1) * 3 + 1);
    }

    #[test]
    fn cache_window_computes_unions_and_margins() {
        let corus = cache_window("_ysPpT7-f4o");
        assert_eq!(
            corus,
            CacheWindow {
                start_ms: 6_920 - TRIM_MARGIN_MS,
                end_ms: 388_004 + TRIM_MARGIN_MS,
            }
        );
        assert!(corus.covers(track_for("Corus", 1).expect("Corus P1").needed_window()));
        assert!(corus.covers(track_for("Corus", 2).expect("Corus P2").needed_window()));
        assert_eq!(cache_window("unknown0000"), CacheWindow::FULL);
    }

    #[test]
    fn every_boss_track_has_pre_start_margin_and_active_bosses_pre_cue() {
        let cat = catalog::snapshot();
        for key in &cat.boss_order {
            let phases = &cat.bosses[key];
            for (phase_index, track) in phases.iter().enumerate() {
                assert!(
                    track.lead_in_ms >= track.fade_in_ms + 600,
                    "{key} phase {} fades in too late: lead={} fade={}",
                    phase_index + 1,
                    track.lead_in_ms,
                    track.fade_in_ms
                );
            }
        }
        assert!(cat.gilgamesh_climax.lead_in_ms >= cat.gilgamesh_climax.fade_in_ms + 600);

        for boss in [
            "Amaziah",
            "AntKing",
            "AntKingPhase2",
            "BlackLily",
            "Bravera",
            "BraveraPhase2",
            "BuffNoob",
            "ConeHead",
            "ConeHeadPhase2",
            "Corus",
            "CorusPhase2",
            "DarkMouth",
            "DoctorBeefcake",
            "ERNASlicer",
            "FlyLord",
            "Gilgamesh",
            "GilgameshPhase2",
            "GilgameshPhase3",
            "GoldenGrouch",
            "Gravetender",
            "Hakli",
            "JackedPumpkin",
            "JimBringer",
            "JimBringerPhase2",
            "JimBringerPhase3",
            "Kakarot",
            "Kodama",
            "M41D",
            "ManalyteAncient",
            "ManalyteAncientPhase2",
            "Maxipuss",
            "Mephiel",
            "MephielPhase2",
            "Middleman",
            "Nan",
            "NeoPilot",
            "OnyxPilot",
            "Oone",
            "Pandora",
            "Pride",
            "QueenBug",
            "QueenVolt",
            "Steven",
            "Yuki",
            "YukiPhase2",
            "Zaveah",
        ] {
            let phase = phase_number(boss);
            let track = track_for(boss, phase).expect(boss);
            let cutscene = crate::music::timing::intro_duration_ms(boss);
            let min_hold = if phase > 1 {
                crate::music::timing::PHASE_NEXT_MIN_HOLD_MS
            } else {
                crate::music::timing::PHASE_ONE_MIN_HOLD_MS
            };
            let trigger =
                crate::music::timing::pre_cue_start_ms(cutscene, track.lead_in_ms, min_hold);
            assert!(
                trigger.is_some_and(|at| at < cutscene.expect("known cutscene")),
                "{boss} must pre-cue before cutscene ends (cutscene={cutscene:?}, lead={})",
                track.lead_in_ms
            );
        }
    }
}
