use super::catalog;

pub(super) const IMAGE_MAX: usize = 256;

const LOGO: &str = "logo";

const BOSS_ART: &[&str] = &[
    "amaziah",
    "antking",
    "blacklily",
    "bravera",
    "buffnoob",
    "conehead",
    "corus",
    "darkmouth",
    "despair",
    "flylord",
    "goldengrouch",
    "gravetender",
    "jackedpumpkin",
    "jimbringer",
    "kakarot",
    "kodama",
    "m41d",
    "manalyteancient",
    "maxipuss",
    "melon",
    "mephiel",
    "middleman",
    "nan",
    "neopilot",
    "nx_obsidian",
    "obisidus",
    "oone",
    "pandora",
    "pride",
    "queenbug",
    "steven",
    "yuki",
];

const CLASS_ART: &[&str] = &[
    "spellsword",
    "twinmage",
    "gunmancer",
    "fistmage",
    "spellhammer",
    "shieldmage",
    "thaumaturge",
    "nekomancer",
];

fn fits(url: String) -> Option<String> {
    (url.len() <= IMAGE_MAX).then_some(url)
}

fn legacy(names: &[&str], key: &str, prefix: &str) -> Option<String> {
    names
        .iter()
        .find(|asset| asset.replace('_', "") == key)
        .map(|asset| format!("{prefix}{asset}"))
}

fn boss_art(base: &str) -> Option<String> {
    let key = catalog::key(base);
    (!key.is_empty())
        .then(|| legacy(BOSS_ART, &key, "boss_"))
        .flatten()
}

fn class_art(class: &str) -> Option<String> {
    let key = catalog::key(class);
    (!key.is_empty())
        .then(|| legacy(CLASS_ART, &key, "class_"))
        .flatten()
}

pub(super) fn boss_large(base: &str, display: &str) -> String {
    catalog::boss_image(base, display)
        .and_then(fits)
        .or_else(|| boss_art(base))
        .unwrap_or_else(|| LOGO.to_string())
}

pub(super) fn boss_fallback(base: &str) -> String {
    boss_art(base).unwrap_or_else(|| LOGO.to_string())
}

pub(super) fn class_small(class: &str) -> Option<String> {
    class_art(class).or_else(|| catalog::class_image(class).and_then(fits))
}

pub(super) fn class_fallback(class: &str) -> Option<String> {
    class_art(class)
}

pub(super) fn lobby_large() -> String {
    catalog::map_image("Beginning Lobby", "Beginning Lobby")
        .and_then(fits)
        .unwrap_or_else(|| LOGO.to_string())
}

pub(super) fn intermission_large() -> String {
    catalog::map_image("The Inbetween", "TheInbetween")
        .and_then(fits)
        .unwrap_or_else(|| LOGO.to_string())
}

pub(super) fn map_large(stage: &str) -> String {
    let display = crate::game::names::stage_name(stage);
    catalog::map_image(stage, display)
        .and_then(fits)
        .unwrap_or_else(|| LOGO.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn art_keys_match_uploaded_assets() {
        assert_eq!(boss_art("NX-Obsidian").as_deref(), Some("boss_nx_obsidian"));
        assert_eq!(boss_art("NXObsidian").as_deref(), Some("boss_nx_obsidian"));
        assert_eq!(boss_art("FlyLord").as_deref(), Some("boss_flylord"));
        assert_eq!(boss_art("SomeNewBoss"), None);
        assert_eq!(boss_art(""), None);
        assert_eq!(
            class_art("Spellhammer").as_deref(),
            Some("class_spellhammer")
        );
        assert_eq!(
            class_art("Shield Mage").as_deref(),
            Some("class_shieldmage")
        );
        assert_eq!(class_art(""), None);
        assert_eq!(BOSS_ART.len() + CLASS_ART.len() + 1, 41);
    }

    #[test]
    fn wiki_art_wins_and_legacy_keys_fill_in() {
        assert_eq!(
            boss_large("JimBringer", "Jim C. Bringer"),
            "https://ecliptica.whyknot.dev/wiki-data/media/jim-c.-bringer-icon.webp"
        );
        assert_eq!(
            boss_large("QueenVolt", "Zaveah"),
            "https://ecliptica.whyknot.dev/wiki-data/media/voltqueenrender.webp"
        );
        assert_eq!(boss_large("NXObsidian", "NX-Obsidian"), "boss_nx_obsidian");
        assert_eq!(boss_large("Corus", "Corus"), "boss_corus");
        assert_eq!(boss_large("SomeNewBoss", "Some New Boss"), "logo");
        assert_eq!(
            class_small("Nekomancer").as_deref(),
            Some("class_nekomancer")
        );
        assert_eq!(class_small("Bard"), None);
        assert_eq!(
            map_large("CalamityPalaceV2"),
            "https://ecliptica.whyknot.dev/wiki-data/media/calpalace.webp"
        );
        assert_eq!(
            lobby_large(),
            "https://ecliptica.whyknot.dev/wiki-data/media/beginning-lobby.webp"
        );
        assert_eq!(
            intermission_large(),
            "https://ecliptica.whyknot.dev/wiki-data/media/the-inbetween.webp"
        );
        assert_eq!(boss_fallback("Corus"), "boss_corus");
        assert_eq!(boss_fallback("SomeNewBoss"), "logo");
        assert_eq!(
            class_fallback("Thaumaturge").as_deref(),
            Some("class_thaumaturge")
        );
        assert_eq!(map_large("SomeNewMap"), "logo");
        assert_eq!(
            fits("a".repeat(IMAGE_MAX)).map(|url| url.len()),
            Some(IMAGE_MAX)
        );
        assert_eq!(fits("a".repeat(IMAGE_MAX + 1)), None);
    }
}
