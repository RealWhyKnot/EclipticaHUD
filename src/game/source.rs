use std::fmt::Write as _;
pub(crate) fn split_source(source: &str) -> (&str, &str) {
    let trimmed = source.trim();
    if let Some(rest) = trimmed.strip_prefix('(')
        && let Some(close) = rest.rfind(')')
    {
        return (rest[..close].trim(), rest[close + 1..].trim());
    }
    ("", trimmed)
}

fn words(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 4);
    let mut previous: Option<char> = None;
    for character in text.chars() {
        if character == '_' {
            if !out.ends_with(' ') {
                out.push(' ');
            }
            previous = Some(' ');
            continue;
        }
        let boundary = match previous {
            Some(previous_character) => {
                (character.is_ascii_uppercase() && previous_character.is_ascii_lowercase())
                    || (character.is_ascii_digit()
                        && !previous_character.is_ascii_digit()
                        && previous_character != ' ')
                    || (character.is_ascii_alphabetic() && previous_character.is_ascii_digit())
            }
            None => false,
        };
        if boundary && !out.ends_with(' ') {
            out.push(' ');
        }
        if out.is_empty() || out.ends_with(' ') {
            out.extend(character.to_uppercase());
        } else {
            out.push(character);
        }
        previous = Some(character);
    }
    out.trim().to_string()
}

pub(crate) fn pretty_attack(attack: &str) -> String {
    let mut text = attack.trim();
    let mut suffix = "";
    if let Some(open) = text.rfind(" (")
        && text.ends_with(')')
    {
        let inner = &text[open + 2..text.len() - 1];
        if !inner.bytes().all(|byte| byte.is_ascii_digit()) {
            suffix = inner;
        }
        text = &text[..open];
    }
    let text = text
        .strip_prefix("attack_")
        .or_else(|| text.strip_prefix("atk_"))
        .or_else(|| text.strip_prefix("proj_"))
        .unwrap_or(text);
    let text = text.strip_suffix("_VFX").unwrap_or(text);
    let text = text.strip_suffix("Hitbox").unwrap_or(text);
    let text = text
        .strip_suffix("Damage")
        .filter(|part| !part.is_empty())
        .unwrap_or(text);
    if text.is_empty() {
        return "hit".to_string();
    }
    let mut out = words(text);
    if !suffix.is_empty() {
        let _ = write!(out, " ({})", suffix.to_lowercase());
    }
    out
}

fn attacker_name(who: &str) -> String {
    if let Some(key) = who
        .strip_prefix("[Missing Key \"")
        .and_then(|rest| rest.strip_suffix("\"]"))
    {
        let key = key.strip_prefix("e_").unwrap_or(key);
        return match key {
            "VirtueBeam" => "Black Virtue".to_string(),
            "GravetenderOrb" => "Gravetender Orb".to_string(),
            "M41DPillar" => "M-41-D Pillar".to_string(),
            other => words(other),
        };
    }
    who.to_string()
}

pub(crate) fn describe_source(source: &str) -> (String, String) {
    let (who, attack) = split_source(source);
    if !who.is_empty() {
        return (attacker_name(who), pretty_attack(attack));
    }
    if !attack.is_empty() {
        return ("enemy".to_string(), pretty_attack(attack));
    }
    ("unknown".to_string(), "no source".to_string())
}

pub(crate) fn is_generic_attacker(who: &str) -> bool {
    matches!(who, "enemy" | "unknown")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_shapes() {
        assert_eq!(
            split_source("(Khepri) attack_Claws2"),
            ("Khepri", "attack_Claws2")
        );
        assert_eq!(split_source("attack_Spit (2)"), ("", "attack_Spit (2)"));
        assert_eq!(
            split_source("machinegunShooter2"),
            ("", "machinegunShooter2")
        );
        assert_eq!(split_source(""), ("", ""));
        assert_eq!(
            split_source("([Missing Key \"e_VirtueBeam\"]) damageTick"),
            ("[Missing Key \"e_VirtueBeam\"]", "damageTick")
        );
        assert_eq!(pretty_attack("attack_Spit (2)"), "Spit");
        assert_eq!(pretty_attack("attack_Claws2"), "Claws 2");
        assert_eq!(pretty_attack("machinegunShooter2"), "Machinegun Shooter 2");
        assert_eq!(pretty_attack("Frost Shots (1)"), "Frost Shots");
        assert_eq!(pretty_attack("attack_BasicSlam"), "Basic Slam");
        assert_eq!(pretty_attack("FrostAuraDamage"), "Frost Aura");
        assert_eq!(pretty_attack("NukeHitbox (BIG)"), "Nuke (big)");
        assert_eq!(pretty_attack("LightningHitbox (13)"), "Lightning");
        assert_eq!(pretty_attack("GunSwing_VFX"), "Gun Swing");
        assert_eq!(pretty_attack("satellite_4"), "Satellite 4");
        assert_eq!(pretty_attack("projectile1Aimed"), "Projectile 1 Aimed");
        assert_eq!(pretty_attack("attack_DespairNuke"), "Despair Nuke");
        assert_eq!(pretty_attack("damageTick"), "Damage Tick");
        assert_eq!(pretty_attack("NX-Obsidian"), "NX-Obsidian");
        assert_eq!(pretty_attack(""), "hit");
        let describe = |source: &str| {
            let (who, attack) = describe_source(source);
            format!("{who}|{attack}")
        };
        assert_eq!(describe("(Yuki) frostBeam"), "Yuki|Frost Beam");
        assert_eq!(describe("(Khepri) attack_Claws2"), "Khepri|Claws 2");
        assert_eq!(
            describe("(Doctor Beefcake) attack_GigaSlam"),
            "Doctor Beefcake|Giga Slam"
        );
        assert_eq!(
            describe("(Doctor Beefcake) attack_grappleSlash"),
            "Doctor Beefcake|Grapple Slash"
        );
        assert_eq!(
            describe("(ERNA Slicer) attack_bigSliceLeft"),
            "ERNA Slicer|Big Slice Left"
        );
        assert_eq!(
            describe("(ERNA Slicer) attack_hexSlice7"),
            "ERNA Slicer|Hex Slice 7"
        );
        assert_eq!(describe("(Goblador) attack_slash"), "Goblador|Slash");
        assert_eq!(describe("(O-One) atk_dashSlash"), "O-One|Dash Slash");
        assert_eq!(describe("(Gilgamesh) airNuke"), "Gilgamesh|Air Nuke");
        assert_eq!(describe("(Gilgamesh) LegDrop2"), "Gilgamesh|Leg Drop 2");
        assert_eq!(describe("proj_fireball"), "enemy|Fireball");
        assert_eq!(
            describe("([Missing Key \"e_M41DPillar\"]) damage2"),
            "M-41-D Pillar|Damage 2"
        );
        assert_eq!(describe("(Pandora) JetPierce"), "Pandora|Jet Pierce");
        assert_eq!(describe("(Zaveah) atk_PileRange"), "Zaveah|Pile Range");
        assert_eq!(describe("(Zaveah) atk_Crush"), "Zaveah|Crush");
        assert_eq!(describe("(Kodama) atk"), "Kodama|Atk");
        assert_eq!(
            describe("(The Gravetender) attack_roar"),
            "The Gravetender|Roar"
        );
        assert_eq!(describe("attack_Spit (2)"), "enemy|Spit");
        assert_eq!(describe("machinegunShooter2"), "enemy|Machinegun Shooter 2");
        assert_eq!(
            describe("([Missing Key \"e_VirtueBeam\"]) damageTick"),
            "Black Virtue|Damage Tick"
        );
        assert_eq!(
            describe("([Missing Key \"e_GravetenderOrb\"]) damageAura"),
            "Gravetender Orb|Damage Aura"
        );
        assert_eq!(
            describe("([Missing Key \"e_NewThing\"]) zap"),
            "New Thing|Zap"
        );
        assert_eq!(describe("(dmg)"), "dmg|hit");
        assert_eq!(describe(""), "unknown|no source");
        assert!(is_generic_attacker("enemy"));
        assert!(!is_generic_attacker("Yuki"));
    }
}
