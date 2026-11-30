use crate::game::names::boss_name;
use crate::game::run::base_name;

pub(crate) type VideoId = &'static str;

const TRACKS: &[(&str, &[VideoId])] = &[
    ("Amaziah", &["Sqhi0qWnftk"]),
    ("Beelzebub", &["Rx92RdELEDs"]),
    ("Bravera", &["2aDzI-5l7PQ", "cZy1jLgRE74"]),
    ("Buff Noob", &["fveWiCPKKxM"]),
    ("Cone Head", &["273SUYF4FYY"]),
    ("Corus", &["lhuJa0xypYc", "y-aXXWtoQYc"]),
    ("Darkmouth", &["m_gSRQ0ARHE"]),
    ("Despair", &["oLhpO7cxEyI", "tSSSxEuwvE4"]),
    ("Golden Grouch", &["gcOADT-8n4k"]),
    ("Irides", &["6EMGkxH2PcY", "qtqRVmMvgps"]),
    ("Jim C. Bringer", &["hYaCQLdCpmQ", "mPQ8pcZ3NT0"]),
    ("Khepri", &["8quZHaAWJ18"]),
    ("Kodama", &["vzSL4Ih8RTc"]),
    ("M-41-D", &["DQZ6N5p5-S0"]),
    ("Maxipuss", &["lfaNHhM5jnY"]),
    ("Melgor Johnson", &["KetDSVHQU7Y", "rOmD2CQGgt4"]),
    ("Mephiel", &["HzHDmzlxgyI"]),
    ("Middleman", &["-3rqQ2FshHE"]),
    ("NX-Obsidian", &["XlILSmGtT64"]),
    ("NaN", &["IeF36oCZguQ"]),
    ("Neo Pilot", &["uZOB17bAfVo"]),
    ("Pandora", &["F0v3FAkv2fU"]),
    ("Pride", &["8quZHaAWJ18"]),
    ("Steven", &["VW2Wl6qlP-8"]),
    ("The Black Lily", &["fG5gVaME1PQ"]),
    ("The Gravetender", &["yhc4zoHY0i8"]),
    ("Vesra", &["RJea0Wf4UFY"]),
    ("Yuki", &["RiPMUQ0oNqM", "HPoQuGBxlJU"]),
];

fn key(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn phases(base: &str) -> Option<&'static [VideoId]> {
    let wanted = key(&boss_name(base));
    let raw = key(base);
    TRACKS
        .iter()
        .find(|(name, _)| {
            let have = key(name);
            have == wanted || have == raw
        })
        .map(|(_, ids)| *ids)
}

pub(crate) fn track_for(boss: &str, phase: u32) -> Option<VideoId> {
    let ids = phases(base_name(boss))?;
    let last = crate::num::to_usize(phase.max(1)).min(ids.len());
    ids.get(last.checked_sub(1)?).copied()
}

pub(crate) fn next_phase(id: &str) -> Option<VideoId> {
    TRACKS.iter().find_map(|(_, ids)| {
        let at = ids.iter().position(|have| *have == id)?;
        ids.get(at + 1).copied()
    })
}

pub(crate) fn all() -> Vec<VideoId> {
    let mut out: Vec<VideoId> = Vec::new();
    for id in TRACKS.iter().flat_map(|(_, ids)| ids.iter()) {
        if !out.contains(id) {
            out.push(id);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::run::phase_num;

    fn boss_track(boss: &str) -> Option<VideoId> {
        track_for(boss, phase_num(boss))
    }

    fn valid_id(id: &str) -> bool {
        id.len() == 11
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    }

    #[test]
    fn the_next_phase_track_is_warmed_only_where_one_exists() {
        assert_eq!(next_phase("lhuJa0xypYc"), Some("y-aXXWtoQYc"));
        assert_eq!(next_phase("y-aXXWtoQYc"), None);
        assert_eq!(next_phase("Sqhi0qWnftk"), None);
        assert_eq!(next_phase("not-a-track"), None);
    }

    #[test]
    fn phase_one_and_two_pick_their_own_tracks() {
        assert_eq!(boss_track("Corus"), Some("lhuJa0xypYc"));
        assert_eq!(boss_track("CorusPhase2"), Some("y-aXXWtoQYc"));
        assert_eq!(boss_track("Yuki"), Some("RiPMUQ0oNqM"));
        assert_eq!(boss_track("YukiPhase2"), Some("HPoQuGBxlJU"));
    }

    #[test]
    fn internal_ids_map_through_display_names() {
        assert_eq!(boss_track("FlyLord"), Some("Rx92RdELEDs"));
        assert_eq!(boss_track("QueenBug"), Some("RJea0Wf4UFY"));
        assert_eq!(boss_track("Melon"), Some("KetDSVHQU7Y"));
        assert_eq!(boss_track("ObisidusPhase2"), Some("qtqRVmMvgps"));
        assert_eq!(boss_track("AntKing"), Some("8quZHaAWJ18"));
        assert_eq!(boss_track("M41D"), Some("DQZ6N5p5-S0"));
        assert_eq!(boss_track("Nan"), Some("IeF36oCZguQ"));
        assert_eq!(boss_track("DarkMouth"), Some("m_gSRQ0ARHE"));
        assert_eq!(boss_track("BlackLily"), Some("fG5gVaME1PQ"));
        assert_eq!(boss_track("NXObsidian"), Some("XlILSmGtT64"));
    }

    #[test]
    fn a_missing_phase_falls_back_to_the_last_known_track() {
        assert_eq!(boss_track("ConeHeadPhase2"), Some("273SUYF4FYY"));
        assert_eq!(boss_track("AntKingPhase2"), Some("8quZHaAWJ18"));
        assert_eq!(boss_track("JimBringerPhase3"), Some("mPQ8pcZ3NT0"));
        assert_eq!(track_for("Corus", 0), Some("lhuJa0xypYc"));
    }

    #[test]
    fn bosses_without_a_linked_track_stay_silent() {
        assert_eq!(boss_track("Kakarot"), None);
        assert_eq!(boss_track("Hakli"), None);
        assert_eq!(boss_track("QueenVolt"), None);
        assert_eq!(boss_track("ManalyteAncient"), None);
        assert_eq!(boss_track("SomeNewBoss"), None);
    }

    #[test]
    fn every_id_is_a_youtube_id_and_safe_as_a_file_name() {
        let ids = all();
        assert_eq!(ids.len(), 34);
        assert!(ids.iter().all(|id| valid_id(id)));
        let mut folded: Vec<String> = ids.iter().map(|id| id.to_ascii_lowercase()).collect();
        folded.sort();
        folded.dedup();
        assert_eq!(folded.len(), ids.len());
    }
}
