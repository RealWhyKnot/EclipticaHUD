use super::catalog;

const MIN_PRE_CUE_CUTSCENE_MS: u32 = 5_000;
pub(crate) const PHASE_ONE_MIN_HOLD_MS: u32 = 1_000;
pub(crate) const PHASE_NEXT_MIN_HOLD_MS: u32 = 1_800;
pub(crate) const MIDFIGHT_IMMOBILE_DEBOUNCE_MS: u32 = 1_000;

pub(crate) fn intro_duration_ms(raw_name: &str) -> Option<u32> {
    catalog::snapshot()
        .boss_timing(raw_name)
        .and_then(|timing| timing.intro)
}

pub(crate) fn phase_transition_duration_ms(raw_name: &str) -> Option<u32> {
    catalog::snapshot()
        .boss_timing(raw_name)
        .and_then(|timing| timing.phase_transition)
}

pub(crate) fn midfight_transition_min_hold_ms(raw_name: &str) -> Option<u32> {
    catalog::snapshot()
        .boss_timing(raw_name)
        .and_then(|timing| timing.midfight_min_hold)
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
    fn intro_duration_table_resolves_known_bosses_and_strips_clone_suffix() {
        assert_eq!(catalog::snapshot().timings.len(), 46);
        assert_eq!(intro_duration_ms("Amaziah"), Some(9_000));
        assert_eq!(intro_duration_ms("DoctorBeefcake(Clone)"), Some(24_000));
        assert_eq!(intro_duration_ms("ERNASlicer(Clone)"), Some(34_000));
        assert_eq!(intro_duration_ms("  Gilgamesh(Clone)  "), Some(114_000));
        assert_eq!(intro_duration_ms("GilgameshPhase3(Clone)"), Some(55_000));
        assert_eq!(intro_duration_ms("JimBringer(Clone)"), Some(220_000));
        assert_eq!(intro_duration_ms("JimBringerPhase2(Clone)"), Some(170_000));
        assert_eq!(intro_duration_ms("JimBringerPhase3(Clone)"), Some(125_000));
        assert_eq!(intro_duration_ms("NeoPilot(Clone)"), Some(19_000));
        assert_eq!(intro_duration_ms("OnyxPilot(Clone)"), Some(17_000));
        assert_eq!(intro_duration_ms("Pandora(Clone)"), Some(8_000));
        assert_eq!(intro_duration_ms("Yuki(Clone)"), Some(13_000));
        assert_eq!(intro_duration_ms("YukiPhase2(Clone)"), Some(8_000));
        assert_eq!(intro_duration_ms("QueenVolt(Clone)"), Some(15_000));
        assert_eq!(intro_duration_ms("Zaveah"), Some(15_000));
        assert_eq!(intro_duration_ms("M41D (Clone)"), Some(11_000));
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
        assert_eq!(midfight_transition_min_hold_ms("Oone(Clone)"), Some(10_000));
        assert_eq!(midfight_transition_min_hold_ms("M41D(Clone)"), Some(2_500));
        assert_eq!(midfight_transition_min_hold_ms("Corus"), None);
        assert_eq!(phase_transition_duration_ms("Corus"), None);
    }

    #[test]
    fn pre_cue_waits_for_cutscene_lead_in_and_clamps_to_min_hold() {
        assert_eq!(pre_cue_start_ms(Some(114_000), 16_400, 1_000), Some(97_600));
        assert_eq!(pre_cue_start_ms(Some(10_000), 12_000, 1_800), Some(1_800));
        assert_eq!(pre_cue_start_ms(Some(4_999), 1_000, 1_000), None);
        assert_eq!(pre_cue_start_ms(Some(6_000), 6_000, 6_000), None);
        assert_eq!(pre_cue_start_ms(Some(20_000), 0, 1_000), None);
        assert_eq!(pre_cue_start_ms(None, 5_000, 1_000), None);
        assert!(!should_pre_cue(Some(34_000), 24_599, 9_400, 1_000));
        assert!(should_pre_cue(Some(34_000), 24_600, 9_400, 1_000));
    }
}
