use crate::game::names::clean_boss_name;

const MIN_PRE_CUE_CUTSCENE_MS: u32 = 5_000;
pub(crate) const PHASE_ONE_MIN_HOLD_MS: u32 = 1_000;
pub(crate) const PHASE_NEXT_MIN_HOLD_MS: u32 = 1_800;
pub(crate) const MIDFIGHT_IMMOBILE_DEBOUNCE_MS: u32 = 2_000;

const INTRO_DURATIONS_MS: &[(&str, u32)] = &[
    ("Amaziah", 9_000),
    ("AntKing", 22_000),
    ("AntKingPhase2", 25_000),
    ("BlackLily", 12_000),
    ("Bravera", 24_000),
    ("BraveraPhase2", 13_000),
    ("BuffNoob", 27_000),
    ("ConeHead", 31_000),
    ("ConeHeadPhase2", 24_000),
    ("Corus", 18_000),
    ("CorusPhase2", 10_000),
    ("DarkMouth", 10_000),
    ("DoctorBeefcake", 23_000),
    ("ERNASlicer", 30_000),
    ("FlyLord", 17_000),
    ("Gilgamesh", 113_000),
    ("GilgameshPhase2", 51_000),
    ("GilgameshPhase3", 55_000),
    ("GoldenGrouch", 70_000),
    ("Gravetender", 15_000),
    ("Hakli", 21_000),
    ("JackedPumpkin", 30_000),
    ("JimBringer", 220_000),
    ("JimBringerPhase2", 170_000),
    ("JimBringerPhase3", 125_000),
    ("Kakarot", 22_000),
    ("Kodama", 19_000),
    ("M41D", 10_000),
    ("ManalyteAncient", 20_000),
    ("ManalyteAncientPhase2", 11_000),
    ("Maxipuss", 22_000),
    ("Mephiel", 21_000),
    ("MephielPhase2", 13_000),
    ("Middleman", 31_000),
    ("Nan", 13_000),
    ("NeoPilot", 19_000),
    ("OnyxPilot", 17_000),
    ("Oone", 37_000),
    ("Pandora", 8_000),
    ("Pride", 27_000),
    ("QueenBug", 11_000),
    ("QueenVolt", 15_000),
    ("Steven", 19_000),
    ("Yuki", 13_000),
    ("YukiPhase2", 7_000),
    ("Zaveah", 15_000),
];

pub(crate) fn intro_duration_ms(raw_name: &str) -> Option<u32> {
    let cleaned = clean_boss_name(raw_name);
    INTRO_DURATIONS_MS
        .iter()
        .find(|(boss, _)| *boss == cleaned)
        .map(|(_, duration_ms)| *duration_ms)
}

pub(crate) fn phase_transition_duration_ms(raw_name: &str) -> Option<u32> {
    match clean_boss_name(raw_name) {
        "GilgameshPhase3" => Some(18_000),
        "Oone" => Some(24_000),
        "M41D" => Some(6_000),
        _ => None,
    }
}

pub(crate) fn midfight_transition_min_hold_ms(raw_name: &str) -> Option<u32> {
    match clean_boss_name(raw_name) {
        "Oone" => Some(10_000),
        "M41D" => Some(2_500),
        _ => None,
    }
}

pub(crate) fn pre_cue_start_ms(
    cutscene_ms: Option<u32>,
    lead_in_ms: u32,
    min_hold_ms: u32,
) -> Option<u32> {
    let total_ms = cutscene_ms?;
    if lead_in_ms == 0 || total_ms < MIN_PRE_CUE_CUTSCENE_MS {
        return None;
    }
    let trigger_ms = total_ms.saturating_sub(lead_in_ms).max(min_hold_ms);
    (trigger_ms < total_ms).then_some(trigger_ms)
}

pub(crate) fn should_pre_cue(
    cutscene_ms: Option<u32>,
    elapsed_ms: u32,
    lead_in_ms: u32,
    min_hold_ms: u32,
) -> bool {
    pre_cue_start_ms(cutscene_ms, lead_in_ms, min_hold_ms)
        .is_some_and(|trigger_ms| elapsed_ms >= trigger_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intro_duration_table_is_sorted_and_strips_clone_suffix() {
        assert_eq!(INTRO_DURATIONS_MS.len(), 46);
        assert!(
            INTRO_DURATIONS_MS
                .windows(2)
                .all(|pair| pair[0].0 < pair[1].0)
        );
        assert_eq!(intro_duration_ms("Amaziah"), Some(9_000));
        assert_eq!(intro_duration_ms("DoctorBeefcake(Clone)"), Some(23_000));
        assert_eq!(intro_duration_ms("ERNASlicer(Clone)"), Some(30_000));
        assert_eq!(intro_duration_ms("  Gilgamesh(Clone)  "), Some(113_000));
        assert_eq!(intro_duration_ms("GilgameshPhase3(Clone)"), Some(55_000));
        assert_eq!(intro_duration_ms("JimBringer(Clone)"), Some(220_000));
        assert_eq!(intro_duration_ms("JimBringerPhase2(Clone)"), Some(170_000));
        assert_eq!(intro_duration_ms("JimBringerPhase3(Clone)"), Some(125_000));
        assert_eq!(intro_duration_ms("NeoPilot(Clone)"), Some(19_000));
        assert_eq!(intro_duration_ms("OnyxPilot(Clone)"), Some(17_000));
        assert_eq!(intro_duration_ms("Pandora(Clone)"), Some(8_000));
        assert_eq!(intro_duration_ms("Yuki(Clone)"), Some(13_000));
        assert_eq!(intro_duration_ms("YukiPhase2(Clone)"), Some(7_000));
        assert_eq!(intro_duration_ms("QueenVolt(Clone)"), Some(15_000));
        assert_eq!(intro_duration_ms("Zaveah"), Some(15_000));
        assert_eq!(intro_duration_ms("M41D (Clone)"), Some(10_000));
        assert_eq!(intro_duration_ms("UnknownBoss"), None);
        assert_eq!(intro_duration_ms(""), None);
    }

    #[test]
    fn phase_transition_durations_resolve_known_midfight_cutscenes() {
        assert_eq!(
            phase_transition_duration_ms("GilgameshPhase3(Clone)"),
            Some(18_000)
        );
        assert_eq!(phase_transition_duration_ms("  Oone  "), Some(24_000));
        assert_eq!(phase_transition_duration_ms("M41D(Clone)"), Some(6_000));
        assert_eq!(phase_transition_duration_ms("Pandora"), None);
        assert_eq!(phase_transition_duration_ms("Gilgamesh"), None);
        assert_eq!(midfight_transition_min_hold_ms("Oone(Clone)"), Some(10_000));
        assert_eq!(midfight_transition_min_hold_ms("M41D(Clone)"), Some(2_500));
        assert_eq!(midfight_transition_min_hold_ms("GilgameshPhase3"), None);
    }

    #[test]
    fn should_pre_cue_enforces_cutscene_boundaries_and_clamps_long_buildups() {
        assert!(!should_pre_cue(None, 20_000, 3_000, PHASE_ONE_MIN_HOLD_MS));
        assert!(!should_pre_cue(
            Some(20_000),
            20_000,
            0,
            PHASE_ONE_MIN_HOLD_MS
        ));
        assert!(!should_pre_cue(
            Some(4_999),
            4_999,
            1_000,
            PHASE_ONE_MIN_HOLD_MS
        ));
        assert_eq!(
            pre_cue_start_ms(Some(8_000), 12_000, PHASE_ONE_MIN_HOLD_MS),
            Some(1_000)
        );
        assert!(!should_pre_cue(
            Some(8_000),
            999,
            12_000,
            PHASE_ONE_MIN_HOLD_MS
        ));
        assert!(should_pre_cue(
            Some(8_000),
            1_000,
            12_000,
            PHASE_ONE_MIN_HOLD_MS
        ));
        assert_eq!(pre_cue_start_ms(Some(6_000), 6_000, 6_000), None);
        assert!(!should_pre_cue(
            Some(6_000),
            4_999,
            1_000,
            PHASE_ONE_MIN_HOLD_MS
        ));
        assert!(should_pre_cue(
            Some(6_000),
            5_000,
            1_000,
            PHASE_ONE_MIN_HOLD_MS
        ));
        assert!(!should_pre_cue(
            Some(18_000),
            14_999,
            3_000,
            PHASE_NEXT_MIN_HOLD_MS
        ));
        assert!(should_pre_cue(
            Some(18_000),
            15_000,
            3_000,
            PHASE_NEXT_MIN_HOLD_MS
        ));
        assert!(should_pre_cue(
            Some(18_000),
            25_000,
            3_000,
            PHASE_NEXT_MIN_HOLD_MS
        ));
    }
}
