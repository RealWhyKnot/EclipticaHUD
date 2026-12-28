use super::super::id::VideoId;
use super::super::titles::{TrackInfo, TrackOrigin};
use super::super::tracks::{StageTier, Track};
use super::query::{BossTiming, MusicCatalog, StageCurated};
use std::collections::HashMap;

const SCHEMA_VERSION: u32 = 1;
const MAX_KEY_LEN: usize = 64;
const MAX_TEXT_LEN: usize = 160;
const MAX_ROWS: usize = 4_096;
const MAX_BOSS_PHASE: u32 = 8;

fn is_valid_key(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= MAX_KEY_LEN
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

fn is_valid_text(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX_TEXT_LEN && !text.chars().any(char::is_control)
}

fn parse_u32(text: &str) -> Option<u32> {
    text.parse::<u32>().ok()
}

fn parse_track_fields(fields: &[&str]) -> Option<Track> {
    if fields.len() != 10 {
        return None;
    }
    let id = VideoId::parse(fields[0])?;
    let start_ms = parse_u32(fields[1])?;
    let loop_start_ms = parse_u32(fields[2])?;
    let loop_end_ms = parse_u32(fields[3])?;
    let skip_start_ms = parse_u32(fields[4])?;
    let skip_end_ms = parse_u32(fields[5])?;
    let lead_in_ms = parse_u32(fields[6])?;
    let fade_in_ms = parse_u32(fields[7])?;
    let loop_fade_ms = parse_u32(fields[8])?;
    let is_looping = match fields[9] {
        "0" => false,
        "1" => true,
        _ => return None,
    };
    if loop_end_ms != 0 && (loop_end_ms <= start_ms || loop_end_ms <= loop_start_ms) {
        return None;
    }
    if skip_start_ms != 0 || skip_end_ms != 0 {
        if skip_end_ms <= skip_start_ms || skip_start_ms < start_ms {
            return None;
        }
        if loop_end_ms != 0 && skip_end_ms > loop_end_ms {
            return None;
        }
    }
    Some(Track {
        id,
        start_ms,
        loop_start_ms,
        loop_end_ms,
        skip_start_ms,
        skip_end_ms,
        lead_in_ms,
        fade_in_ms,
        loop_fade_ms,
        is_looping,
    })
}

fn parse_tier(text: &str) -> Option<StageTier> {
    match text {
        "early" => Some(StageTier::Early),
        "middle" => Some(StageTier::Middle),
        "late" => Some(StageTier::Late),
        _ => None,
    }
}

struct Builder {
    revision: u64,
    meta: HashMap<VideoId, TrackInfo>,
    boss_aliases: HashMap<String, String>,
    timings: HashMap<String, BossTiming>,
    boss_phases: HashMap<String, Vec<(u32, Track)>>,
    boss_order: Vec<String>,
    lobby: Option<Track>,
    bringer_desert: Option<Track>,
    jim_ending: Option<Track>,
    end_of_time: Option<Track>,
    gilgamesh_climax: Option<Track>,
    intermission: Vec<Track>,
    stage_early: Vec<Track>,
    stage_middle: Vec<Track>,
    stage_late: Vec<Track>,
    stage_aliases: HashMap<String, String>,
    stages: HashMap<String, StageCurated>,
    stage_order: Vec<String>,
}

impl Builder {
    fn new(revision: u64) -> Builder {
        Builder {
            revision,
            meta: HashMap::new(),
            boss_aliases: HashMap::new(),
            timings: HashMap::new(),
            boss_phases: HashMap::new(),
            boss_order: Vec::new(),
            lobby: None,
            bringer_desert: None,
            jim_ending: None,
            end_of_time: None,
            gilgamesh_climax: None,
            intermission: Vec::new(),
            stage_early: Vec::new(),
            stage_middle: Vec::new(),
            stage_late: Vec::new(),
            stage_aliases: HashMap::new(),
            stages: HashMap::new(),
            stage_order: Vec::new(),
        }
    }

    fn apply_row(&mut self, fields: &[&str]) -> Option<()> {
        match *fields.first()? {
            "meta" => self.apply_meta(&fields[1..]),
            "alias" => self.apply_alias(&fields[1..]),
            "timing" => self.apply_timing(&fields[1..]),
            "boss" => self.apply_boss(&fields[1..]),
            "slot" => self.apply_slot(&fields[1..]),
            "stage_alias" => self.apply_stage_alias(&fields[1..]),
            "stage" => self.apply_stage(&fields[1..]),
            _ => None,
        }
    }

    fn apply_meta(&mut self, fields: &[&str]) -> Option<()> {
        if fields.len() != 5 {
            return None;
        }
        let id = VideoId::parse(fields[0])?;
        let origin = match fields[1] {
            "orig" => TrackOrigin::Original,
            "added" => TrackOrigin::Added,
            _ => return None,
        };
        if !is_valid_text(fields[2]) || !is_valid_text(fields[3]) || !is_valid_text(fields[4]) {
            return None;
        }
        self.meta.insert(
            id,
            TrackInfo::from_parts(fields[2], fields[3], origin, fields[4]),
        );
        Some(())
    }

    fn apply_alias(&mut self, fields: &[&str]) -> Option<()> {
        if fields.len() != 2 || !is_valid_key(fields[0]) || !is_valid_key(fields[1]) {
            return None;
        }
        self.boss_aliases
            .insert(fields[0].to_string(), fields[1].to_string());
        Some(())
    }

    fn apply_timing(&mut self, fields: &[&str]) -> Option<()> {
        if fields.len() != 4 || !is_valid_key(fields[0]) {
            return None;
        }
        let intro_raw = parse_u32(fields[1])?;
        let phase_raw = parse_u32(fields[2])?;
        let hold_raw = parse_u32(fields[3])?;
        let timing = BossTiming {
            intro: (intro_raw > 0).then_some(intro_raw),
            phase_transition: (phase_raw > 0).then_some(phase_raw),
            midfight_min_hold: (hold_raw > 0).then_some(hold_raw),
        };
        self.timings.insert(fields[0].to_string(), timing);
        Some(())
    }

    fn apply_boss(&mut self, fields: &[&str]) -> Option<()> {
        if fields.len() != 12 || !is_valid_key(fields[0]) {
            return None;
        }
        let phase = parse_u32(fields[1])?;
        if phase == 0 || phase > MAX_BOSS_PHASE {
            return None;
        }
        let track = parse_track_fields(&fields[2..])?;
        let key = fields[0].to_string();
        if !self.boss_phases.contains_key(&key) {
            self.boss_order.push(key.clone());
        }
        self.boss_phases
            .entry(key)
            .or_default()
            .push((phase, track));
        Some(())
    }

    fn apply_slot(&mut self, fields: &[&str]) -> Option<()> {
        if fields.len() != 11 {
            return None;
        }
        let track = parse_track_fields(&fields[1..])?;
        match fields[0] {
            "lobby" => self.lobby = Some(track),
            "bringer_desert" => self.bringer_desert = Some(track),
            "jim_ending" => self.jim_ending = Some(track),
            "end_of_time" => self.end_of_time = Some(track),
            "gilgamesh_climax" => self.gilgamesh_climax = Some(track),
            "intermission" => self.intermission.push(track),
            "stage_early" => self.stage_early.push(track),
            "stage_middle" => self.stage_middle.push(track),
            "stage_late" => self.stage_late.push(track),
            _ => return None,
        }
        Some(())
    }

    fn apply_stage_alias(&mut self, fields: &[&str]) -> Option<()> {
        if fields.len() != 2 || !is_valid_key(fields[0]) || !is_valid_key(fields[1]) {
            return None;
        }
        self.stage_aliases
            .insert(fields[0].to_string(), fields[1].to_string());
        Some(())
    }

    fn apply_stage(&mut self, fields: &[&str]) -> Option<()> {
        if fields.len() != 12 || !is_valid_key(fields[0]) {
            return None;
        }
        let tier = parse_tier(fields[1])?;
        let track = parse_track_fields(&fields[2..])?;
        let key = fields[0].to_string();
        if !self.stages.contains_key(&key) {
            self.stage_order.push(key.clone());
        }
        self.stages
            .entry(key)
            .or_default()
            .tracks_mut(tier)
            .push(track);
        Some(())
    }

    fn build(self) -> Option<MusicCatalog> {
        let lobby = self.lobby?;
        let bringer_desert = self.bringer_desert?;
        let jim_ending = self.jim_ending?;
        let end_of_time = self.end_of_time?;
        let gilgamesh_climax = self.gilgamesh_climax?;
        if self.intermission.is_empty()
            || self.stage_early.is_empty()
            || self.stage_middle.is_empty()
            || self.stage_late.is_empty()
            || self.boss_phases.is_empty()
        {
            return None;
        }
        let mut bosses = HashMap::with_capacity(self.boss_phases.len());
        for (key, mut entries) in self.boss_phases {
            entries.sort_by_key(|(phase, _)| *phase);
            let tracks: Vec<Track> = entries.into_iter().map(|(_, track)| track).collect();
            if tracks.is_empty() {
                return None;
            }
            bosses.insert(key, tracks);
        }
        Some(MusicCatalog {
            revision: self.revision,
            meta: self.meta,
            boss_aliases: self.boss_aliases,
            timings: self.timings,
            bosses,
            boss_order: self.boss_order,
            lobby,
            bringer_desert,
            jim_ending,
            end_of_time,
            gilgamesh_climax,
            intermission: self.intermission,
            stage_early: self.stage_early,
            stage_middle: self.stage_middle,
            stage_late: self.stage_late,
            stage_aliases: self.stage_aliases,
            stages: self.stages,
            stage_order: self.stage_order,
        })
    }
}

pub(crate) fn parse_catalog_tsv(text: &str) -> Option<MusicCatalog> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.lines();
    let header = lines.next()?.trim_end_matches('\r');
    let header_parts: Vec<&str> = header.split('\t').collect();
    if header_parts.len() != 3 || header_parts[0] != "emusic" {
        return None;
    }
    let schema = parse_u32(header_parts[1])?;
    if schema != SCHEMA_VERSION {
        return None;
    }
    let revision = header_parts[2].parse::<u64>().ok()?;
    let mut builder = Builder::new(revision);
    let mut row_count = 0usize;
    for raw_line in lines {
        let line = raw_line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        row_count += 1;
        if row_count > MAX_ROWS {
            return None;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        builder.apply_row(&fields)?;
    }
    builder.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_default_catalog_parses_cleanly() {
        let catalog = parse_catalog_tsv(super::super::DEFAULT_CATALOG_TSV)
            .expect("built-in default catalog must parse");
        assert_eq!(catalog.all_ids().len(), 129);
        assert_eq!(catalog.prefetch_order(false).len(), 79);
        assert_eq!(catalog.prefetch_order(true).len(), 129);
        assert_eq!(catalog.boss_order.len(), 38);
        assert_eq!(catalog.stage_order.len(), 18);
        assert_eq!(catalog.metadata_count(), 129);
        assert_eq!(
            catalog
                .track_for("ERNASlicer", 1)
                .map(|track| track.id.as_str().to_string()),
            Some("aCu93MKq7ec".to_string())
        );
    }

    #[test]
    fn server_catalog_supports_new_bosses_timings_and_stages_without_client_changes() {
        let augmented = format!(
            "{}\nmeta\tcustomBoss1\tadded\tIron Requiem\tSynth Collective\tAdded boss theme\n\
             timing\tcyberwarden\t28000\t12000\t4000\n\
             boss\tcyberwarden\t1\tcustomBoss1\t5000\t20000\t140000\t0\t0\t6000\t1000\t0\t1\n\
             meta\tnewStage001\tadded\tNeon Spire\tPulse Grid\tAdded for Neon Spire\n\
             stage_alias\tspirev2\tneonspire\n\
             stage\tneonspire\tearly\tnewStage001\t0\t10000\t120000\t0\t0\t0\t0\t0\t1\n",
            super::super::DEFAULT_CATALOG_TSV.trim_end(),
        );
        let catalog = parse_catalog_tsv(&augmented).expect("augmented catalog parses");
        let boss_track = catalog
            .track_for("CyberWarden(Clone)", 1)
            .expect("new server boss resolves");
        assert_eq!(boss_track.id, "customBoss1");
        assert_eq!(boss_track.lead_in_ms, 6_000);
        let info = catalog.track_info("customBoss1").expect("new meta");
        assert_eq!(info.title.as_ref(), "Iron Requiem");
        assert_eq!(info.artist.as_ref(), "Synth Collective");
        assert_eq!(info.origin, TrackOrigin::Added);
        let timing = catalog
            .boss_timing("CyberWarden(Clone)")
            .expect("new timing");
        assert_eq!(timing.intro, Some(28_000));
        assert_eq!(timing.phase_transition, Some(12_000));
        assert_eq!(timing.midfight_min_hold, Some(4_000));

        assert_eq!(
            catalog.stage_key_for("spirev2").as_deref(),
            Some("neonspire")
        );
        let stage_tracks = catalog.stage_tracks("neonspire", StageTier::Early);
        assert_eq!(stage_tracks.len(), 1);
        assert_eq!(stage_tracks[0].id, "newStage001");
    }

    #[test]
    fn rejects_corrupted_truncated_or_unsafe_catalogs() {
        assert!(parse_catalog_tsv("").is_none());
        assert!(parse_catalog_tsv("emusic\t2\t1\n").is_none());
        assert!(parse_catalog_tsv("emusic\t1\t1\n").is_none());
        let with_bad_id = format!(
            "{}\nboss\tbad\t1\t../evil\t0\t1000\t2000\t0\t0\t0\t0\t0\t1\n",
            super::super::DEFAULT_CATALOG_TSV.trim_end(),
        );
        assert!(parse_catalog_tsv(&with_bad_id).is_none());
        let with_bad_loop = format!(
            "{}\nboss\tbad\t1\taCu93MKq7ec\t50000\t60000\t40000\t0\t0\t0\t0\t0\t1\n",
            super::super::DEFAULT_CATALOG_TSV.trim_end(),
        );
        assert!(parse_catalog_tsv(&with_bad_loop).is_none());
    }
}
