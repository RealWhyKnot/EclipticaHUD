use crate::game::run::base_name;
use std::borrow::Cow;

pub(crate) fn phase_name(progress: f32) -> &'static str {
    if progress < 0.2 {
        "Primal"
    } else if progress < 0.4 {
        "Penumbral"
    } else if progress < 0.6 {
        "Antumbral"
    } else if progress < 0.8 {
        "Umbral"
    } else if progress < 1.0 {
        "Eclipse"
    } else {
        "Eye of the Eclipse"
    }
}

pub(crate) fn summon_number(name: &str) -> Option<u32> {
    name.strip_prefix("Neko")
        .filter(|suffix| suffix.bytes().all(|byte| byte.is_ascii_digit()))?
        .parse()
        .ok()
}

pub(crate) fn clean_boss_name(raw_name: &str) -> &str {
    let name = raw_name.trim();
    name.strip_suffix("(Clone)").unwrap_or(name).trim_end()
}

pub(crate) fn has_next_phase(raw_name: &str) -> bool {
    matches!(
        clean_boss_name(raw_name),
        "Yuki"
            | "Corus"
            | "ConeHead"
            | "AntKing"
            | "Mephiel"
            | "Bravera"
            | "ManalyteAncient"
            | "OnyxPilot"
            | "Despair"
            | "Obisidus"
            | "Melon"
            | "Gilgamesh"
            | "GilgameshPhase2"
            | "JimBringer"
            | "JimBringerPhase2"
    )
}

pub(crate) fn midfight_subphase_min_immobile_secs(raw_name: &str) -> Option<u64> {
    match clean_boss_name(raw_name) {
        "Oone" => Some(10),
        "M41D" | "Pandora" | "OnyxPilot" => Some(5),
        _ => None,
    }
}

pub(crate) fn has_subphase_track(raw_name: &str) -> bool {
    matches!(
        clean_boss_name(raw_name),
        "Oone" | "M41D" | "Pandora" | "OnyxPilot" | "GilgameshPhase3"
    )
}

pub(crate) fn class_id(class: &str) -> u8 {
    let trimmed = class.trim();
    if trimmed.eq_ignore_ascii_case("Thaumaturge") {
        1
    } else if trimmed.eq_ignore_ascii_case("Spellhammer") {
        2
    } else if trimmed.eq_ignore_ascii_case("Gunmancer") {
        3
    } else if trimmed.eq_ignore_ascii_case("Spellsword") {
        4
    } else if trimmed.eq_ignore_ascii_case("Twinmage") {
        5
    } else if trimmed.eq_ignore_ascii_case("Fistmage") {
        6
    } else if trimmed.eq_ignore_ascii_case("Shield Mage")
        || trimmed.eq_ignore_ascii_case("ShieldMage")
    {
        7
    } else if trimmed.eq_ignore_ascii_case("Nekomancer") {
        8
    } else {
        0
    }
}

pub(crate) fn class_name(id: u8) -> Option<&'static str> {
    match id {
        1 => Some("Thaumaturge"),
        2 => Some("Spellhammer"),
        3 => Some("Gunmancer"),
        4 => Some("Spellsword"),
        5 => Some("Twinmage"),
        6 => Some("Fistmage"),
        7 => Some("Shield Mage"),
        8 => Some("Nekomancer"),
        _ => None,
    }
}

pub(crate) fn class_short(id: u8) -> Option<&'static str> {
    match id {
        1 => Some("THAU"),
        2 => Some("HAMR"),
        3 => Some("GUNM"),
        4 => Some("SWRD"),
        5 => Some("TWIN"),
        6 => Some("FIST"),
        7 => Some("SHLD"),
        8 => Some("NEKO"),
        _ => None,
    }
}

fn known_boss(id: &str) -> Option<&'static str> {
    Some(match id {
        "DarkMouth" => "Darkmouth",
        "FlyLord" => "Beelzebub",
        "Nan" => "NaN",
        "BuffNoob" => "Buff Noob",
        "QueenBug" => "Vesra",
        "QueenVolt" => "Zaveah",
        "Gravetender" => "The Gravetender",
        "BlackLily" => "The Black Lily",
        "Melon" => "Melgor Johnson",
        "JackedPumpkin" => "Jacked O' Lantern",
        "M41D" => "M-41-D",
        "ConeHead" => "Cone Head",
        "GoldenGrouch" => "Golden Grouch",
        "AntKing" => "Khepri",
        "Oone" => "O-One",
        "NeoPilot" => "Neo Pilot",
        "JimBringer" | "JimCBringer" => "Jim C. Bringer",
        "Obisidus" => "Irides",
        "ManalyteAncient" => "Abaddon",
        "Hakli" => "Ha'Kli",
        "NXObsidian" => "NX-Obsidian",
        "DoctorBeefcake" => "Doctor Beefcake",
        "ERNASlicer" => "ERNA Slicer",
        _ => return None,
    })
}

fn boss_id(internal: &str) -> &str {
    base_name(clean_boss_name(internal))
}

fn readable(id: &str) -> String {
    let chars: Vec<char> = id
        .chars()
        .map(|character| {
            if character == '_' || character.is_whitespace() {
                ' '
            } else {
                character
            }
        })
        .collect();
    let mut out = String::with_capacity(chars.len() + chars.len() / 4);
    for (index, &character) in chars.iter().enumerate() {
        let previous = index
            .checked_sub(1)
            .map(|previous_index| chars[previous_index]);
        let is_next_lower = chars.get(index + 1).is_some_and(|next| next.is_lowercase());
        let should_split = previous.is_some_and(|before| {
            (character.is_uppercase() && before.is_lowercase())
                || (character.is_uppercase() && before.is_uppercase() && is_next_lower)
                || (character.is_ascii_digit() && before.is_lowercase())
                || (character.is_uppercase() && before.is_ascii_digit() && is_next_lower)
        });
        if should_split {
            out.push(' ');
        }
        out.push(character);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn boss_name(internal: &str) -> Cow<'_, str> {
    let id = boss_id(internal);
    if let Some(name) = known_boss(id) {
        return Cow::Borrowed(name);
    }
    let shown = readable(id);
    if shown.is_empty() || shown == internal {
        Cow::Borrowed(internal)
    } else {
        Cow::Owned(shown)
    }
}

pub(crate) fn stage_name(internal: &str) -> &str {
    match internal {
        "AltarOfDestruction" => "Altar of Destruction",
        "BalboaRuins" => "Balboa Ruins",
        "Bringer" => "Bringer's Desert",
        "BringerMothership" => "Bringer Mothership",
        "CalamityPalaceV2" => "Calamity Palace 2",
        "CopiedCity" => "Copied City",
        "EndOfTime" => "End of Time",
        "CrystalMines" => "Crystal Mines",
        "GMBigcity" => "GM_BigCity",
        "GMCarcon" | "GMCarCon" => "GM_CarCon",
        "GMFuncFlat" => "GM_Func_Flat",
        "GMFuncFlat3" => "GM_Func_Flat_3",
        "GeometricCitadel" => "Geometric Citadel",
        "GroundZero" => "Ground Zero",
        "HalramMines" => "Halram Mines",
        "LostElysia" => "Lost Elysia",
        "OuterHeven" => "Outer Heven",
        "ProtoColony" => "Proto Colony",
        "TheInbetween" => "The Inbetween",
        "VRCHub" => "VRChat Hub",
        _ => internal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_boundaries() {
        assert_eq!(phase_name(0.0), "Primal");
        assert_eq!(phase_name(0.2), "Penumbral");
        assert_eq!(phase_name(0.432_488_7), "Antumbral");
        assert_eq!(phase_name(0.815_867_2), "Eclipse");
        assert_eq!(phase_name(1.0), "Eye of the Eclipse");
    }

    #[test]
    fn mapping_and_passthrough() {
        assert_eq!(boss_name("FlyLord"), "Beelzebub");
        assert_eq!(boss_name("Oone"), "O-One");
        assert_eq!(boss_name("Obisidus"), "Irides");
        assert_eq!(boss_name("ManalyteAncient"), "Abaddon");
        assert_eq!(boss_name("Kodama"), "Kodama");
        assert_eq!(boss_name("Hakli"), "Ha'Kli");
        assert_eq!(boss_name("NXObsidian"), "NX-Obsidian");
        assert_eq!(boss_name("QueenVolt"), "Zaveah");
        assert_eq!(boss_name("QueenVolt(Clone)"), "Zaveah");
        assert_eq!(boss_name("Gilgamesh"), "Gilgamesh");
        assert_eq!(stage_name("OuterHeven"), "Outer Heven");
        assert_eq!(stage_name("Hallow"), "Hallow");
        assert_eq!(stage_name("GMBigcity"), "GM_BigCity");
        assert_eq!(stage_name("GMCarcon"), "GM_CarCon");
        assert_eq!(stage_name("GMCarCon"), "GM_CarCon");
        assert_eq!(stage_name("GeometricCitadel"), "Geometric Citadel");
        assert_eq!(stage_name("BringerMothership"), "Bringer Mothership");
        assert_eq!(stage_name("CalamityPalaceV2"), "Calamity Palace 2");
        assert_eq!(stage_name("CrystalMines"), "Crystal Mines");
        assert_eq!(stage_name("GMFuncFlat3"), "GM_Func_Flat_3");
        assert_eq!(stage_name("Hall of Beginnings"), "Hall of Beginnings");
        assert_eq!(stage_name("HalramMines"), "Halram Mines");
        assert_eq!(stage_name("GroundZero"), "Ground Zero");
        assert_eq!(stage_name("AltarOfDestruction"), "Altar of Destruction");
        assert_eq!(stage_name("EndOfTime"), "End of Time");
        assert_eq!(stage_name("TheInbetween"), "The Inbetween");
        assert_eq!(boss_name("JimCBringer"), "Jim C. Bringer");
        assert_eq!(boss_name("JimCBringerPhase2(Clone)"), "Jim C. Bringer");
        assert_eq!(boss_name("DoctorBeefcake"), "Doctor Beefcake");
        assert_eq!(boss_name("DoctorBeefcake(Clone)"), "Doctor Beefcake");
        assert_eq!(boss_name("ERNASlicer"), "ERNA Slicer");
        assert_eq!(boss_name("ERNASlicer(Clone)"), "ERNA Slicer");
    }

    #[test]
    fn unknown_bosses_get_readable_names() {
        assert_eq!(boss_name("OnyxPilot"), "Onyx Pilot");
        assert_eq!(boss_name("Zaveah"), "Zaveah");
        assert_eq!(boss_name("Bravera"), "Bravera");
        assert_eq!(boss_name("Corus"), "Corus");
        assert_eq!(boss_name("Steven"), "Steven");
        assert_eq!(boss_name("OnyxPilotPhase2"), "Onyx Pilot");
        assert_eq!(boss_name("OnyxPilot(Clone)"), "Onyx Pilot");
        assert_eq!(boss_name("  OnyxPilotPhase3(Clone) "), "Onyx Pilot");
        assert_eq!(boss_name("FlyLordPhase2"), "Beelzebub");
        assert_eq!(boss_name("Hakli(Clone)"), "Ha'Kli");
        assert_eq!(boss_name("Phase2"), "Phase 2");
        assert_eq!(boss_name("Big__Boss_"), "Big Boss");
        assert_eq!(boss_name("VRCHub"), "VRC Hub");
        assert_eq!(boss_name("Boss10"), "Boss 10");
        assert_eq!(boss_name("Mk2Golem"), "Mk 2 Golem");
        assert_eq!(boss_name("R2D2"), "R2D2");
        assert_eq!(boss_name("ABCDEFGH"), "ABCDEFGH");
        assert_eq!(boss_name("BOSS_KING"), "BOSS KING");
    }

    #[test]
    fn odd_boss_ids_never_break() {
        assert_eq!(boss_name(""), "");
        assert_eq!(boss_name("x"), "x");
        assert_eq!(boss_name("___"), "___");
        assert_eq!(boss_name("(Clone)"), "(Clone)");
        assert_eq!(boss_name("ÉclairBête"), "Éclair Bête");
        assert_eq!(boss_name("東京Boss"), "東京Boss");
        assert_eq!(
            boss_name("Ωmega\u{301}Lord").replace(' ', ""),
            "Ωmega\u{301}Lord"
        );
        assert!(matches!(boss_name("Kodama"), Cow::Borrowed("Kodama")));
        let huge = "AbCd".repeat(5000);
        let shown = boss_name(&huge);
        assert_eq!(shown.chars().count(), 5000 * 4 + 9999);
        assert!(shown.starts_with("Ab Cd Ab"));
        assert_eq!(shown.trim(), shown);
        let caps = "Q".repeat(10_000);
        assert_eq!(boss_name(&caps), caps);
        let wide = "界".repeat(3000);
        assert_eq!(boss_name(&wide), wide);
    }

    #[test]
    fn readable_is_stable() {
        for id in [
            "OnyxPilot",
            "VRCHub",
            "Mk2Golem",
            "Big__Boss_",
            "ÉclairBête",
            "",
        ] {
            let once = readable(id);
            assert_eq!(readable(&once), once, "{id}");
        }
    }

    #[test]
    fn class_id_mapping() {
        assert_eq!(class_id("Thaumaturge"), 1);
        assert_eq!(class_id("  spellhammer "), 2);
        assert_eq!(class_id("GUNMANCER"), 3);
        assert_eq!(class_id("Spellsword"), 4);
        assert_eq!(class_id("twinmage"), 5);
        assert_eq!(class_id("Fistmage"), 6);
        assert_eq!(class_id("Shield Mage"), 7);
        assert_eq!(class_id("shieldmage"), 7);
        assert_eq!(class_id("Nekomancer"), 8);
        assert_eq!(class_id("Unknown"), 0);
        assert_eq!(class_id(""), 0);

        let expected = [
            (1, "Thaumaturge", "THAU"),
            (2, "Spellhammer", "HAMR"),
            (3, "Gunmancer", "GUNM"),
            (4, "Spellsword", "SWRD"),
            (5, "Twinmage", "TWIN"),
            (6, "Fistmage", "FIST"),
            (7, "Shield Mage", "SHLD"),
            (8, "Nekomancer", "NEKO"),
        ];
        for (id, full, short) in expected {
            assert_eq!(class_name(id), Some(full));
            assert_eq!(class_short(id), Some(short));
            assert_eq!(class_id(full), id);
        }
        assert_eq!(class_name(0), None);
        assert_eq!(class_name(9), None);
        assert_eq!(class_short(0), None);
        assert_eq!(class_short(9), None);
    }

    #[test]
    fn multi_phase_non_final_detection() {
        for boss in [
            "Yuki",
            "Corus",
            "ConeHead",
            "AntKing",
            "Mephiel",
            "Bravera",
            "ManalyteAncient",
            "OnyxPilot",
            "OnyxPilot(Clone)",
            "Despair",
            "Obisidus",
            "Melon",
            "Gilgamesh",
            "GilgameshPhase2",
            "JimBringer",
            "JimBringerPhase2",
            "Yuki(Clone)",
        ] {
            assert!(has_next_phase(boss), "{boss}");
        }
        for boss in [
            "YukiPhase2",
            "OnyxPilotPhase2",
            "GilgameshPhase3",
            "JimBringerPhase3",
            "Kakarot",
            "Nan",
            "Hakli",
            "",
        ] {
            assert!(!has_next_phase(boss), "{boss}");
        }
    }

    #[test]
    fn subphase_boss_helpers() {
        assert_eq!(midfight_subphase_min_immobile_secs("Oone"), Some(10));
        assert_eq!(midfight_subphase_min_immobile_secs("Oone(Clone)"), Some(10));
        assert_eq!(midfight_subphase_min_immobile_secs("M41D"), Some(5));
        assert_eq!(midfight_subphase_min_immobile_secs("Pandora"), Some(5));
        assert_eq!(midfight_subphase_min_immobile_secs("OnyxPilot"), Some(5));
        assert_eq!(
            midfight_subphase_min_immobile_secs("OnyxPilot(Clone)"),
            Some(5)
        );
        assert_eq!(midfight_subphase_min_immobile_secs("ConeHead"), None);
        assert_eq!(midfight_subphase_min_immobile_secs("GilgameshPhase3"), None);

        for boss in [
            "Oone",
            "Oone(Clone)",
            "M41D",
            "Pandora",
            "OnyxPilot",
            "OnyxPilot(Clone)",
            "GilgameshPhase3",
            "GilgameshPhase3(Clone)",
        ] {
            assert!(has_subphase_track(boss), "{boss}");
        }
        for boss in ["Gilgamesh", "GilgameshPhase2", "Corus", "QueenVolt", ""] {
            assert!(!has_subphase_track(boss), "{boss}");
        }
    }
}
