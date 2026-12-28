use super::super::id::VideoId;
use super::super::titles::TrackInfo;
use super::super::tracks::{CacheWindow, StageTier, TRIM_MARGIN_MS, Track};
use crate::game::names::{boss_name, clean_boss_name};
use crate::game::run::base_name;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct BossTiming {
    pub intro: Option<u32>,
    pub phase_transition: Option<u32>,
    pub midfight_min_hold: Option<u32>,
}

#[derive(Debug, Default)]
pub(crate) struct StageCurated {
    pub early: Vec<Track>,
    pub middle: Vec<Track>,
    pub late: Vec<Track>,
}

impl StageCurated {
    pub(crate) fn tracks_for(&self, tier: StageTier) -> &[Track] {
        match tier {
            StageTier::Early => &self.early,
            StageTier::Middle => &self.middle,
            StageTier::Late => &self.late,
        }
    }

    pub(super) fn tracks_mut(&mut self, tier: StageTier) -> &mut Vec<Track> {
        match tier {
            StageTier::Early => &mut self.early,
            StageTier::Middle => &mut self.middle,
            StageTier::Late => &mut self.late,
        }
    }

    fn iter_all(&self) -> impl Iterator<Item = Track> + '_ {
        self.early
            .iter()
            .chain(self.middle.iter())
            .chain(self.late.iter())
            .copied()
    }
}

#[derive(Debug)]
pub(crate) struct MusicCatalog {
    pub revision: u64,
    pub meta: HashMap<VideoId, TrackInfo>,
    pub boss_aliases: HashMap<String, String>,
    pub timings: HashMap<String, BossTiming>,
    pub bosses: HashMap<String, Vec<Track>>,
    pub boss_order: Vec<String>,
    pub lobby: Track,
    pub bringer_desert: Track,
    pub jim_ending: Track,
    pub end_of_time: Track,
    pub gilgamesh_climax: Track,
    pub intermission: Vec<Track>,
    pub stage_early: Vec<Track>,
    pub stage_middle: Vec<Track>,
    pub stage_late: Vec<Track>,
    pub stage_aliases: HashMap<String, String>,
    pub stages: HashMap<String, StageCurated>,
    pub stage_order: Vec<String>,
}

pub(crate) fn normalize_key(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

impl MusicCatalog {
    fn resolve_boss_key<'key>(&'key self, candidate: &'key str) -> &'key str {
        self.boss_aliases
            .get(candidate)
            .map_or(candidate, String::as_str)
    }

    pub(crate) fn boss_phases(&self, base: &str) -> Option<&[Track]> {
        let display_key = normalize_key(&boss_name(base));
        let raw_key = normalize_key(base);
        let mapped_display = self.resolve_boss_key(&display_key);
        let mapped_raw = self.resolve_boss_key(&raw_key);
        self.bosses
            .get(mapped_display)
            .or_else(|| self.bosses.get(mapped_raw))
            .map(Vec::as_slice)
    }

    pub(crate) fn track_for(&self, base: &str, phase: u32) -> Option<Track> {
        let list = self.boss_phases(base)?;
        let index = usize::try_from(phase.saturating_sub(1)).unwrap_or(usize::MAX);
        list.get(index).or_else(|| list.last()).copied()
    }

    pub(crate) fn track_for_boss(&self, base: &str, phase: u32, subphase: u8) -> Option<Track> {
        let cleaned = base_name(base);
        if cleaned == "Gilgamesh" && phase >= 3 && subphase > 0 {
            return Some(self.gilgamesh_climax);
        }
        if subphase > 0 && phase <= 1 {
            return self.track_for(cleaned, 2);
        }
        self.track_for(cleaned, phase)
    }

    pub(crate) fn next_phase(&self, track: Track) -> Option<Track> {
        if track == self.jim_ending {
            return Some(self.end_of_time);
        }
        if self.track_for("JimBringer", 3) == Some(track) {
            return Some(self.jim_ending);
        }
        if self.track_for("Gilgamesh", 3) == Some(track) {
            return Some(self.gilgamesh_climax);
        }
        if track == self.gilgamesh_climax {
            return Some(self.end_of_time);
        }
        for key in &self.boss_order {
            if let Some(phases) = self.bosses.get(key)
                && let Some(position) = phases.iter().position(|have| *have == track)
                && let Some(next) = phases.get(position + 1).copied()
            {
                return Some(next);
            }
        }
        None
    }

    pub(crate) fn boss_timing(&self, raw_name: &str) -> Option<BossTiming> {
        let cleaned = clean_boss_name(raw_name);
        let raw_key = normalize_key(cleaned);
        if let Some(timing) = self.timings.get(&raw_key).copied() {
            return Some(timing);
        }
        let mapped = self.resolve_boss_key(&raw_key);
        self.timings.get(mapped).copied()
    }

    pub(crate) fn stage_key_for(&self, normalized: &str) -> Option<String> {
        let canonical = self
            .stage_aliases
            .get(normalized)
            .map_or(normalized, String::as_str);
        self.stages
            .contains_key(canonical)
            .then(|| canonical.to_string())
    }

    pub(crate) fn stage_tracks(&self, stage_key: &str, tier: StageTier) -> &[Track] {
        let canonical = self
            .stage_aliases
            .get(stage_key)
            .map_or(stage_key, String::as_str);
        self.stages
            .get(canonical)
            .map_or(&[], |curated| curated.tracks_for(tier))
    }

    pub(crate) fn track_info(&self, id: &str) -> Option<TrackInfo> {
        let parsed = VideoId::parse(id)?;
        self.meta.get(&parsed).cloned()
    }

    pub(crate) fn boss_tracks(&self) -> impl Iterator<Item = Track> + '_ {
        self.boss_order
            .iter()
            .filter_map(|key| self.bosses.get(key))
            .flat_map(|phases| phases.iter().copied())
            .chain(std::iter::once(self.gilgamesh_climax))
    }

    pub(crate) fn redone_stage_tracks(&self) -> Vec<Track> {
        let base_ids: HashSet<VideoId> = [
            self.lobby,
            self.bringer_desert,
            self.jim_ending,
            self.end_of_time,
        ]
        .into_iter()
        .chain(self.intermission.iter().copied())
        .chain(self.stage_early.iter().copied())
        .chain(self.stage_middle.iter().copied())
        .chain(self.stage_late.iter().copied())
        .map(|track| track.id)
        .collect();
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for tier in [StageTier::Early, StageTier::Middle, StageTier::Late] {
            for key in &self.stage_order {
                if let Some(curated) = self.stages.get(key) {
                    for &track in curated.tracks_for(tier) {
                        if !base_ids.contains(&track.id) && seen.insert(track.id) {
                            out.push(track);
                        }
                    }
                }
            }
        }
        out
    }

    pub(crate) fn non_boss_tracks(&self) -> Vec<Track> {
        let mut out = vec![
            self.lobby,
            self.bringer_desert,
            self.jim_ending,
            self.end_of_time,
        ];
        out.extend_from_slice(&self.intermission);
        out.extend_from_slice(&self.stage_early);
        out.extend_from_slice(&self.stage_middle);
        out.extend_from_slice(&self.stage_late);
        for key in &self.stage_order {
            if let Some(curated) = self.stages.get(key) {
                out.extend(curated.iter_all());
            }
        }
        out
    }

    pub(crate) fn named(&self, selector: &str) -> Option<Track> {
        match selector.to_ascii_lowercase().as_str() {
            "lobby" => Some(self.lobby),
            "intermission" => self.intermission.first().copied(),
            "bringer" => Some(self.bringer_desert),
            "jim-ending" => Some(self.jim_ending),
            "end-of-time" => Some(self.end_of_time),
            _ => None,
        }
    }

    pub(crate) fn track_by_id(&self, id: &str) -> Option<Track> {
        let parsed = VideoId::parse(id)?;
        self.boss_tracks()
            .chain(self.non_boss_tracks())
            .find(|track| track.id == parsed)
    }

    pub(crate) fn cache_window(&self, id: &str) -> CacheWindow {
        let Some(parsed) = VideoId::parse(id) else {
            return CacheWindow::FULL;
        };
        let mut min_start: Option<u32> = None;
        let mut max_end: Option<u32> = None;
        let mut needs_eof = false;
        for track in self
            .boss_tracks()
            .chain(self.non_boss_tracks())
            .filter(|candidate| candidate.id == parsed)
        {
            let needed = track.needed_window();
            min_start = Some(min_start.map_or(needed.start_ms, |have| have.min(needed.start_ms)));
            if needed.end_ms == 0 {
                needs_eof = true;
            } else {
                max_end = Some(max_end.map_or(needed.end_ms, |have| have.max(needed.end_ms)));
            }
        }
        let Some(start) = min_start else {
            return CacheWindow::FULL;
        };
        CacheWindow {
            start_ms: start.saturating_sub(TRIM_MARGIN_MS),
            end_ms: if needs_eof {
                0
            } else {
                max_end.map_or(0, |end| end.saturating_add(TRIM_MARGIN_MS))
            },
        }
    }

    pub(crate) fn all_ids(&self) -> Vec<VideoId> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for track in self.boss_tracks().chain(self.non_boss_tracks()) {
            if seen.insert(track.id) {
                out.push(track.id);
            }
        }
        out
    }

    pub(crate) fn prefetch_order(&self, include_redone_stage: bool) -> Vec<VideoId> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let mut push = |id: VideoId| {
            if seen.insert(id) {
                out.push(id);
            }
        };
        push(self.lobby.id);
        if include_redone_stage {
            for track in self.stage_tracks("hallofbeginnings", StageTier::Early) {
                push(track.id);
            }
        }
        for track in &self.stage_early {
            push(track.id);
        }
        for track in &self.intermission {
            push(track.id);
        }
        if include_redone_stage {
            for track in self.redone_stage_tracks() {
                push(track.id);
            }
        }
        for track in &self.stage_middle {
            push(track.id);
        }
        for track in &self.stage_late {
            push(track.id);
        }
        push(self.bringer_desert.id);
        for track in self.boss_tracks() {
            push(track.id);
        }
        push(self.jim_ending.id);
        push(self.end_of_time.id);
        out
    }

    #[cfg(test)]
    pub(crate) fn metadata_count(&self) -> usize {
        self.meta.len()
    }
}
