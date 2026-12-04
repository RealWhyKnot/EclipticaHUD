use super::{GameState, Life, Mode, REPOSITORY, base_name, boss_name, phase_name, stage_name};
use std::fmt::Write as _;

const CYCLE_SECS: u64 = 15;

const TEXT_MAX: usize = 128;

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

pub(super) fn escape_json(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            character if u32::from(character) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(character));
            }
            character => out.push(character),
        }
    }
    out.push('"');
    out
}

pub(super) fn clip(text: &str) -> String {
    text.chars().take(TEXT_MAX).collect()
}

fn art_key(name: &str) -> String {
    name.chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect()
}

fn boss_art(base: &str) -> Option<String> {
    let key = art_key(base);
    BOSS_ART
        .contains(&key.as_str())
        .then(|| format!("boss_{key}"))
}

fn class_art(class: &str) -> Option<String> {
    let key: String = class
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_lowercase())
        .collect();
    CLASS_ART
        .contains(&key.as_str())
        .then(|| format!("class_{key}"))
}

fn count(amount: u64, one: &str, many: &str) -> String {
    format!("{amount} {}", if amount == 1 { one } else { many })
}

fn short(amount: u64) -> String {
    match amount {
        0..=9_999 => amount.to_string(),
        10_000..=999_999 => format!("{:.1}k", crate::numeric::to_f64(amount) / 1000.0),
        _ => format!("{:.2}M", crate::numeric::to_f64(amount) / 1_000_000.0),
    }
}

pub(super) fn is_valid_location(location: &str) -> bool {
    let Some((world, inst)) = location.split_once(':') else {
        return false;
    };
    let Some(id) = world.strip_prefix("wrld_") else {
        return false;
    };
    id.len() == 36
        && id
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
        && !inst.is_empty()
        && inst.len() <= 200
        && inst
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"~()_-.".contains(&byte))
}

pub(super) fn web_join_url(location: &str) -> Option<String> {
    let (world, inst) = location.split_once(':')?;
    is_valid_location(location)
        .then(|| format!("https://vrchat.com/home/launch?worldId={world}&instanceId={inst}"))
}

fn party_id(location: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in location.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

struct Card {
    details: String,
    state: Vec<String>,
    large: String,
    large_text: String,
    since: Option<u64>,
}

pub(crate) fn activity(game_state: &GameState, now: u64, unix_now: u64) -> Option<String> {
    let run = game_state
        .runs
        .last()
        .filter(|current| current.end_timestamp.is_none());
    let mut card = Card {
        details: String::new(),
        state: Vec::new(),
        large: "logo".to_string(),
        large_text: "Ecliptica".to_string(),
        since: run.map(|current| current.start_timestamp),
    };
    card.details = match game_state.mode {
        Mode::Idle if !game_state.is_in_ecliptica() => return None,
        Mode::Idle if game_state.boss.is_some() => stage(game_state, run, now, unix_now, &mut card),
        Mode::Idle | Mode::Lobby => {
            card.since = None;
            "In the lobby".to_string()
        }
        Mode::Intermission => intermission(game_state, run, now, unix_now, &mut card),
        Mode::Stage => stage(game_state, run, now, unix_now, &mut card),
    };
    if game_state.boss.is_some()
        && let Some(deaths) = run
            .map(|current| current.deaths)
            .filter(|deaths| *deaths > 0)
    {
        card.state.push(count(deaths.into(), "death", "deaths"));
    }
    let life = match game_state.life(now) {
        Life::Down => Some("Dead, can be revived"),
        Life::Out => Some("Dead for good"),
        Life::OneLeft if game_state.boss.is_some() => Some("On last life"),
        _ => None,
    };
    if let Some(life) = life {
        card.state.insert(0, life.to_string());
    }
    let start = card
        .since
        .map(|timestamp| unix_now.saturating_sub(now.saturating_sub(timestamp)));
    Some(payload(game_state, &card, start))
}

fn intermission(
    game_state: &GameState,
    run: Option<&crate::game::run::Run>,
    now: u64,
    unix_now: u64,
    card: &mut Card,
) -> String {
    if let Some(open_run) = run {
        let mut facts = vec![
            format!(
                "{} down",
                count(crate::numeric::to_u64(open_run.kills()), "boss", "bosses")
            ),
            format!("{} damage dealt", short(open_run.damage())),
            format!("{} damage taken", short(open_run.taken())),
        ];
        if open_run.deaths > 0 {
            facts.push(count(open_run.deaths.into(), "death", "deaths"));
        }
        facts.push(format!(
            "{}m in the run",
            now.saturating_sub(open_run.start_timestamp) / 60
        ));
        card.state.push(pick(&facts, unix_now));
    }
    match game_state.stage_number {
        Some(stage) => format!("Intermission after stage {stage}"),
        None => "Intermission".to_string(),
    }
}

fn stage(
    game_state: &GameState,
    run: Option<&crate::game::run::Run>,
    now: u64,
    unix_now: u64,
    card: &mut Card,
) -> String {
    if let Some(boss) = game_state.boss.as_deref() {
        let base = base_name(boss);
        let name = boss_name(base);
        if let Some(key) = boss_art(base) {
            card.large = key;
        }
        card.large_text = name.to_string();
        card.since = Some(game_state.fight_start);
        card.state
            .push(format!("{} DPS", short(game_state.fight_dps(now))));
        card.state
            .push(format!("{} damage", short(game_state.fight_damage)));
        card.state
            .push(format!("{} taken", short(game_state.fight_taken)));
        format!("Fighting {name}")
    } else {
        card.large_text = stage_name(&game_state.stage).to_string();
        let stats = &game_state.stage_stats;
        let mut facts = Vec::new();
        if let Some((got, total)) = game_state.tokens_shown() {
            facts.push(format!(
                "{got}/{}",
                count(u64::from(total), "token", "tokens")
            ));
        }
        if let Some(number) = game_state.stage_number {
            facts.push(format!("Stage {number}"));
        }
        facts.push(format!(
            "{} DPS while clearing",
            short(game_state.stage_dps(now))
        ));
        facts.push(format!("{} damage dealt", short(stats.damage)));
        facts.push(format!("{} damage taken", short(stats.taken)));
        facts.push(format!("{} taken", count(stats.hits.into(), "hit", "hits")));
        if let Some(deaths) = run
            .map(|current| current.deaths)
            .filter(|deaths| *deaths > 0)
        {
            facts.push(count(deaths.into(), "death", "deaths"));
        }
        if stats.start_timestamp > 0 {
            facts.push(format!("Clearing for {}m", game_state.stage_secs(now) / 60));
        }
        card.state.push(pick(&facts, unix_now));
        format!(
            "{} | {}",
            stage_name(&game_state.stage),
            phase_name(game_state.progress)
        )
    }
}

fn payload(game_state: &GameState, card: &Card, start: Option<u64>) -> String {
    let location = game_state
        .location
        .as_deref()
        .filter(|candidate| is_valid_location(candidate));
    let join_url = location.and_then(web_join_url);
    let secret = location.filter(|candidate| candidate.len() <= TEXT_MAX);
    let github = format!("https://github.com/{REPOSITORY}/releases/latest");
    let mut fields = vec![
        "\"type\":5".to_string(),
        format!("\"details\":{}", escape_json(&clip(&card.details))),
    ];
    if let (Some(url), Some(_)) = (&join_url, secret) {
        fields.push(format!("\"details_url\":{}", escape_json(url)));
    }
    if !card.state.is_empty() {
        fields.push(format!(
            "\"state\":{}",
            escape_json(&clip(&card.state.join(" | ")))
        ));
    }
    if let Some(started) = start {
        fields.push(format!("\"timestamps\":{{\"start\":{started}}}"));
    }
    let mut assets = vec![
        format!("\"large_image\":{}", escape_json(&card.large)),
        format!("\"large_text\":{}", escape_json(&clip(&card.large_text))),
        format!("\"large_url\":{}", escape_json(&github)),
    ];
    if let Some(key) = class_art(&game_state.class) {
        assets.push(format!("\"small_image\":{}", escape_json(&key)));
        assets.push(format!(
            "\"small_text\":{}",
            escape_json(&clip(&game_state.class))
        ));
    }
    fields.push(format!("\"assets\":{{{}}}", assets.join(",")));
    if let Some(join_secret) = secret {
        fields.push(format!(
            "\"party\":{{\"id\":{}}},\"secrets\":{{\"join\":{}}}",
            escape_json(&party_id(join_secret)),
            escape_json(join_secret)
        ));
    } else {
        let mut buttons = Vec::new();
        if let Some(url) = &join_url {
            buttons.push(format!(
                "{{\"label\":\"Join in VRChat\",\"url\":{}}}",
                escape_json(url)
            ));
        }
        buttons.push(format!(
            "{{\"label\":\"Get EclipticaHUD\",\"url\":{}}}",
            escape_json(&github)
        ));
        fields.push(format!("\"buttons\":[{}]", buttons.join(",")));
    }
    format!("{{{}}}", fields.join(","))
}

fn pick(facts: &[String], unix_now: u64) -> String {
    facts[crate::numeric::to_usize(unix_now / CYCLE_SECS) % facts.len()].clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::update::json_str;

    const LOCATION: &str = "wrld_0fb88df3-2057-4c2f-8e06-e948864378fd:87887~hidden(usr_4e64b21b-fbd0-4c12-8b55-c8c500b517b1)~region(use)";

    fn feed(game_state: &mut GameState, time: &str, message: &str) -> u64 {
        game_state
            .feed(&format!("2026.09.14 {time} Debug      -  {message}"))
            .unwrap()
    }

    #[test]
    fn escapes_json_strings() {
        assert_eq!(escape_json("a\"b\\c\nd"), "\"a\\\"b\\\\c\\u000ad\"");
        assert_eq!(escape_json("Be\u{430}rHands"), "\"Be\u{430}rHands\"");
    }

    #[test]
    fn short_numbers() {
        assert_eq!(short(950), "950");
        assert_eq!(short(21059), "21.1k");
        assert_eq!(short(1_250_000), "1.25M");
    }

    #[test]
    fn art_keys_match_uploaded_assets() {
        assert_eq!(boss_art("NX-Obsidian").as_deref(), Some("boss_nx_obsidian"));
        assert_eq!(boss_art("FlyLord").as_deref(), Some("boss_flylord"));
        assert_eq!(boss_art("SomeNewBoss"), None);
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
    fn locations_are_validated() {
        assert!(is_valid_location(LOCATION));
        assert!(is_valid_location(
            "wrld_cf971c96-e449-4e31-aeee-2c6d89e94915:56097~group(grp_c8503b1e-e7a7-46d7-8ebd-47eeb425251d)~groupAccessType(plus)~region(use)"
        ));
        assert!(!is_valid_location("wrld_0fb88df3:1"));
        assert!(!is_valid_location(
            "wrld_0fb88df3-2057-4c2f-8e06-e948864378fd:1&calc.exe"
        ));
        assert!(!is_valid_location(
            "wrld_0fb88df3-2057-4c2f-8e06-e948864378fd:1 \"x\""
        ));
        assert!(!is_valid_location(
            "wrld_0fb88df3-2057-4c2f-8e06-e948864378fd:"
        ));
        assert_eq!(
            web_join_url(LOCATION).as_deref(),
            Some(
                "https://vrchat.com/home/launch?worldId=wrld_0fb88df3-2057-4c2f-8e06-e948864378fd&instanceId=87887~hidden(usr_4e64b21b-fbd0-4c12-8b55-c8c500b517b1)~region(use)"
            )
        );
    }

    #[test]
    fn idle_clears_presence() {
        let game_state = GameState::default();
        assert_eq!(activity(&game_state, 0, 1_000), None);
    }

    #[test]
    fn stage_and_intermission_cycle_facts() {
        let mut game_state = GameState::default();
        for _ in 0..3 {
            feed(&mut game_state, "04:02:02", "spawn token, False, 0");
        }
        feed(
            &mut game_state,
            "04:02:02",
            "ECLIPTICA - now in stage: Stage_BalboaRuins on phase: 0.19 as class: Nekomancer",
        );
        feed(&mut game_state, "04:02:10", "Dealing 300 STRIKE damage");
        let now = feed(
            &mut game_state,
            "04:02:12",
            "damage has been taken: 8, from source: machinegunShooter1",
        );
        let states: Vec<String> = (0..8)
            .map(|cycle| {
                json_str(
                    &activity(&game_state, now, cycle * CYCLE_SECS).unwrap(),
                    "state",
                )
                .unwrap()
            })
            .collect();
        assert!(states.contains(&"0/3 tokens".to_string()), "{states:?}");
        assert!(
            states.contains(&"300 damage dealt".to_string()),
            "{states:?}"
        );
        assert!(states.contains(&"8 damage taken".to_string()), "{states:?}");
        assert!(states.contains(&"1 hit taken".to_string()), "{states:?}");
        assert!(
            states
                .iter()
                .any(|state| state.ends_with(" DPS while clearing")),
            "{states:?}"
        );
        assert_ne!(states[0], states[1]);
        feed(
            &mut game_state,
            "04:03:00",
            "ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.19",
        );
        feed(
            &mut game_state,
            "04:03:01",
            "Boss Kakarot dead, personal damage dealt: ",
        );
        feed(&mut game_state, "04:03:01", "STRIKE DMG: 900");
        feed(&mut game_state, "04:03:01", "NON-STRIKE DMG: 0");
        let now = feed(
            &mut game_state,
            "04:03:05",
            "ECLIPTICA - now in intermission",
        );
        let states: Vec<String> = (0..5)
            .map(|cycle| {
                json_str(
                    &activity(&game_state, now, cycle * CYCLE_SECS).unwrap(),
                    "state",
                )
                .unwrap()
            })
            .collect();
        assert!(states.contains(&"1 boss down".to_string()), "{states:?}");
        assert!(
            states.contains(&"300 damage dealt".to_string()),
            "{states:?}"
        );
        assert!(states.contains(&"1m in the run".to_string()), "{states:?}");
    }

    #[test]
    fn joining_the_world_shows_the_lobby() {
        let mut game_state = GameState::default();
        feed(
            &mut game_state,
            "03:59:35",
            "[Behaviour] Entering Room: Sky Dream",
        );
        assert_eq!(activity(&game_state, 0, 1_000), None);
        let now = feed(
            &mut game_state,
            "04:00:00",
            "[Behaviour] Entering Room: Ecliptica - Demo Playtest",
        );
        let payload = activity(&game_state, now, 1_000).unwrap();
        assert!(
            payload.contains("\"details\":\"In the lobby\""),
            "{payload}"
        );
        assert!(!payload.contains("timestamps"), "{payload}");
    }

    #[test]
    fn stage_presence_shows_tokens_and_join() {
        let mut game_state = GameState::default();
        feed(
            &mut game_state,
            "03:59:35",
            &format!("[Behaviour] Joining {LOCATION}"),
        );
        for _ in 0..3 {
            feed(&mut game_state, "04:02:02", "spawn token, False, 0");
        }
        let start = feed(
            &mut game_state,
            "04:02:02",
            "ECLIPTICA - now in stage: Stage_BalboaRuins on phase: 0 as class: Nekomancer",
        );
        let now = feed(
            &mut game_state,
            "04:02:26",
            "ECLIPTICA saving SESSION ID 2505",
        );
        let payload = activity(&game_state, now, 1_800_000_000).unwrap();
        assert!(payload.starts_with("{\"type\":5,"), "{payload}");
        assert!(
            payload.contains("\"details\":\"Balboa Ruins | Primal\""),
            "{payload}"
        );
        assert!(payload.contains("\"state\":\"Stage 1\""), "{payload}");
        let earlier_payload = activity(&game_state, now, 1_799_999_985).unwrap();
        assert!(
            earlier_payload.contains("\"state\":\"1/3 tokens\""),
            "{earlier_payload}"
        );
        assert!(payload.contains(&format!(
            "\"timestamps\":{{\"start\":{}}}",
            1_800_000_000 - (now - start)
        )));
        assert!(payload.contains("\"large_image\":\"logo\""));
        assert!(payload.contains("\"small_image\":\"class_nekomancer\""));
        assert!(!payload.contains("buttons"), "{payload}");
        assert!(
            payload
                .contains("\"details_url\":\"https://vrchat.com/home/launch?worldId=wrld_0fb88df3")
        );
        assert!(payload.contains(
            "\"large_url\":\"https://github.com/RealWhyKnot/EclipticaHUD/releases/latest\""
        ));
        assert!(payload.contains(&format!("\"secrets\":{{\"join\":\"{LOCATION}\"}}")));
        assert!(payload.contains("\"party\":{\"id\":\""));
    }

    #[test]
    fn boss_presence_uses_boss_art_and_no_player_names() {
        let mut game_state = GameState::default();
        feed(
            &mut game_state,
            "04:10:00",
            "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Spellhammer",
        );
        feed(
            &mut game_state,
            "04:10:51",
            "ECLIPTICA - now fighting boss: JimBringerPhase2(Clone) on phase: 0",
        );
        feed(
            &mut game_state,
            "04:10:52",
            "ownership of JimBringerPhase2 transferred to Alice",
        );
        feed(&mut game_state, "04:10:53", "Dealing 21059 STRIKE damage");
        let now = feed(
            &mut game_state,
            "04:10:53",
            "Local controller dead, switching off.",
        );
        let payload = activity(&game_state, now, 1_800_000_000).unwrap();
        assert!(
            payload.contains("\"details\":\"Fighting Jim C. Bringer\""),
            "{payload}"
        );
        assert!(
            payload.contains("\"state\":\"10.5k DPS | 21.1k damage | 0 taken\""),
            "{payload}"
        );
        assert!(payload.contains("\"large_image\":\"boss_jimbringer\""));
        assert!(!payload.contains("Alice"));
        assert!(!payload.contains("Join in VRChat"));
        assert!(!payload.contains("secrets"));
        assert!(payload.contains(
            "\"buttons\":[{\"label\":\"Get EclipticaHUD\",\"url\":\"https://github.com/RealWhyKnot/EclipticaHUD/releases/latest\"}]"
        ));
    }

    #[test]
    #[ignore = "death logging is gone"]
    fn boss_presence_shows_taken_and_whether_a_revive_is_left() {
        let mut game_state = GameState::default();
        feed(
            &mut game_state,
            "04:10:00",
            "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Spellhammer",
        );
        feed(
            &mut game_state,
            "04:10:51",
            "ECLIPTICA - now fighting boss: JimBringerPhase2(Clone) on phase: 0",
        );
        feed(&mut game_state, "04:10:52", "Dealing 21059 STRIKE damage");
        feed(
            &mut game_state,
            "04:10:53",
            "Local controller dead, switching off.",
        );
        let now = feed(&mut game_state, "04:11:00", "Dealing 100 STRIKE damage");
        let payload = activity(&game_state, now, 1_800_000_000).unwrap();
        assert!(payload.contains("\"state\":\"On last life | "), "{payload}");
        let now = feed(
            &mut game_state,
            "04:11:05",
            "Local controller dead, switching off.",
        );
        let payload = activity(&game_state, now, 1_800_000_000).unwrap();
        assert!(
            payload.contains("\"state\":\"Dead for good | "),
            "{payload}"
        );
        assert!(payload.contains(" taken | 2 deaths\""), "{payload}");
    }

    #[test]
    fn presence_never_shows_roster_names() {
        let mut game_state = GameState::default();
        feed(
            &mut game_state,
            "04:00:00",
            "User Authenticated: Owner Name (usr_me)",
        );
        feed(
            &mut game_state,
            "04:00:01",
            "[Behaviour] Entering Room: Ecliptica - Demo Playtest",
        );
        feed(
            &mut game_state,
            "04:00:01",
            &format!("[Behaviour] Joining {LOCATION}"),
        );
        feed(
            &mut game_state,
            "04:00:02",
            "[Behaviour] OnPlayerJoined Rosterbuddy (usr_a)",
        );
        feed(
            &mut game_state,
            "04:00:02",
            "[Behaviour] OnPlayerJoined Zed Q (usr_b)",
        );
        assert_eq!(game_state.roster.len(), 2);
        let mut seen = Vec::new();
        for (time, line) in [
            ("04:00:03", "ECLIPTICA - now in lobby"),
            (
                "04:01:00",
                "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Spellhammer",
            ),
            (
                "04:02:00",
                "ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.1",
            ),
            ("04:02:01", "Dealing 500 STRIKE damage"),
            ("04:02:30", "Boss Kakarot dead, personal damage dealt: "),
        ] {
            let now = feed(&mut game_state, time, line);
            for unix in [1_800_000_000, 1_800_000_015, 1_800_000_030] {
                seen.extend(activity(&game_state, now, unix));
            }
        }
        assert!(seen.len() >= 10);
        for payload in &seen {
            for name in ["Rosterbuddy", "Zed Q", "usr_a", "usr_b", "Owner Name"] {
                assert!(!payload.contains(name), "{name} in {payload}");
            }
        }
        let source = include_str!("activity.rs");
        let body = &source[..source.find("\nmod tests").unwrap()];
        assert!(body.contains("pub(crate) fn activity("));
        let idents: Vec<&str> = body
            .split(|character: char| !(character.is_alphanumeric() || character == '_'))
            .collect();
        assert!(idents.contains(&"game_state"));
        for word in ["roster", "relay", "party_on", "me_user_id"] {
            assert!(!idents.contains(&word), "{word}");
        }
    }

    #[test]
    fn lobby_presence_has_no_timer() {
        let mut game_state = GameState::default();
        let now = feed(&mut game_state, "04:12:08", "ECLIPTICA - now in lobby");
        let payload = activity(&game_state, now, 1_800_000_000).unwrap();
        assert_eq!(
            payload,
            "{\"type\":5,\"details\":\"In the lobby\",\"assets\":{\"large_image\":\"logo\",\"large_text\":\"Ecliptica\",\"large_url\":\"https://github.com/RealWhyKnot/EclipticaHUD/releases/latest\"},\"buttons\":[{\"label\":\"Get EclipticaHUD\",\"url\":\"https://github.com/RealWhyKnot/EclipticaHUD/releases/latest\"}]}"
        );
    }

    #[test]
    fn mid_run_boss_join_shows_boss_fight_instead_of_lobby() {
        let mut game_state = GameState::default();
        feed(
            &mut game_state,
            "04:10:00",
            "[Behaviour] Entering Room: Ecliptica - Demo Playtest",
        );
        let now = feed(
            &mut game_state,
            "04:10:05",
            "ECLIPTICA - now fighting boss: Corus(Clone) on phase: 0.4",
        );
        assert_eq!(game_state.mode, Mode::Idle);
        let payload = activity(&game_state, now, 1_800_000_000).unwrap();
        assert!(
            payload.contains("\"details\":\"Fighting Corus\""),
            "{payload}"
        );
        assert!(
            payload.contains("\"large_image\":\"boss_corus\""),
            "{payload}"
        );
        assert!(!payload.contains("In the lobby"), "{payload}");
    }
}
