#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Event {
    BossFight {
        name: String,
        phase: String,
    },
    BossDead {
        name: String,
    },
    StrikeTotal(u64),
    NonStrikeTotal(u64),
    Dealt {
        amount: u64,
        is_strike: bool,
    },
    DamageTaken {
        amount: u64,
        source: String,
    },
    Ownership {
        object: String,
        player: String,
    },
    Stage {
        name: String,
        progress: f32,
        class: String,
    },
    EnemySpawn {
        slot: u32,
        kind: u32,
    },
    EnemyRetire(u32),
    EnemyName(String),
    Intermission,
    Lobby,
    RoomLeft,
    PlayerDead,
    TokenSpawn {
        is_rune: bool,
        chance: u32,
    },
    SessionSave(String),
    RoomJoin(String),
    RoomEnter(String),
    SelfName {
        name: String,
        user_id: String,
    },
    PlayerJoined {
        name: String,
        user_id: String,
    },
    PlayerLeft {
        name: String,
        user_id: String,
    },
    Spectator,
    WorldMeta {
        version: u32,
        updated_at: String,
        label: String,
    },
    MusicFade(u8),
    Immobile(bool),
    WorldLine(String),
}

const WORLD_PREFIXES: &[&str] = &[
    "ECLIPTICA",
    "ENEMY ",
    "Enemy ",
    "Boss ",
    "Tracking boss",
    "Backup Active",
    "No backup active",
    "Advancing Stage",
    "fading out music",
    "Local controller",
    "STRIKE DMG",
    "NON-STRIKE DMG",
    "Dealing ",
    "damage has been taken",
    "spawn token",
    "Initializing Enemy",
    "Retiring Enemy",
    "Removed player",
    "ownership of ",
    "homing ",
    "[Behaviour] Restored player",
    "[Behaviour] I am MASTER",
    "[Behaviour] No targets to encode on ",
];

impl Event {
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Event::BossFight { .. } => "boss_fight",
            Event::BossDead { .. } => "boss_dead",
            Event::StrikeTotal(_) => "strike_total",
            Event::NonStrikeTotal(_) => "non_strike_total",
            Event::Dealt { .. } => "dealt",
            Event::DamageTaken { .. } => "damage_taken",
            Event::Ownership { .. } => "ownership",
            Event::Stage { .. } => "stage",
            Event::EnemySpawn { .. } => "enemy_spawn",
            Event::EnemyRetire(_) => "enemy_retire",
            Event::EnemyName(_) => "enemy_name",
            Event::Intermission => "intermission",
            Event::Lobby => "lobby",
            Event::RoomLeft => "room_left",
            Event::PlayerDead => "player_dead",
            Event::TokenSpawn { .. } => "token_spawn",
            Event::SessionSave(_) => "session_save",
            Event::RoomJoin(_) => "room_join",
            Event::RoomEnter(_) => "room_enter",
            Event::SelfName { .. } => "self_name",
            Event::PlayerJoined { .. } => "player_joined",
            Event::PlayerLeft { .. } => "player_left",
            Event::Spectator => "spectator",
            Event::WorldMeta { .. } => "world_meta",
            Event::MusicFade(_) => "music_fade",
            Event::Immobile(_) => "immobile",
            Event::WorldLine(_) => "world_line",
        }
    }
}

pub(crate) struct Line<'raw> {
    pub timestamp: u64,
    pub message: &'raw str,
}

pub(crate) fn split_line(raw: &str) -> Option<Line<'_>> {
    let bytes = raw.as_bytes();
    if bytes.len() < 34 || bytes[4] != b'.' || bytes[7] != b'.' || bytes[10] != b' ' {
        return None;
    }
    let timestamp = parse_timestamp(raw.get(..19)?)?;
    let rest = raw.get(19..)?;
    let separator = rest.find("-  ")?;
    Some(Line {
        timestamp,
        message: &rest[separator + 3..],
    })
}

fn days_in_month(year: u64, month: u64) -> u64 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 => {
            if year.is_multiple_of(400) || (year.is_multiple_of(4) && !year.is_multiple_of(100)) {
                29
            } else {
                28
            }
        }
        _ => 31,
    }
}

fn parse_timestamp(text: &str) -> Option<u64> {
    let bytes = text.as_bytes();
    if bytes.len() < 19 || bytes[13] != b':' || bytes[16] != b':' {
        return None;
    }
    let number = |digits: &str| digits.parse::<u64>().ok();
    let year = number(text.get(0..4)?)?;
    let month = number(text.get(5..7)?)?;
    let day = number(text.get(8..10)?)?;
    let hour = number(text.get(11..13)?)?;
    let minute = number(text.get(14..16)?)?;
    let second = number(text.get(17..19)?)?;
    if year == 0
        || !(1..=12).contains(&month)
        || !(1..=days_in_month(year, month)).contains(&day)
        || hour >= 24
        || minute >= 60
        || second >= 60
    {
        return None;
    }
    let (year, month) = if month <= 2 {
        (year - 1, month + 12)
    } else {
        (year, month)
    };
    let era_days =
        365 * year + year / 4 - year / 100 + year / 400 + (153 * (month + 1)) / 5 + day - 1;
    Some(era_days * 86400 + hour * 3600 + minute * 60 + second)
}

pub(crate) fn parse_message(message: &str) -> Option<Event> {
    parse_known(message).or_else(|| {
        let message = message.trim_end();
        WORLD_PREFIXES
            .iter()
            .any(|prefix| message.starts_with(prefix))
            .then(|| Event::WorldLine(message.to_string()))
    })
}

fn parse_known(message: &str) -> Option<Event> {
    parse_damage(message)
        .or_else(|| parse_mode(message))
        .or_else(|| parse_room(message))
        .or_else(|| parse_spawn(message))
}

fn parse_damage(message: &str) -> Option<Event> {
    if let Some(rest) = message.strip_prefix("ownership of ") {
        let (object, player) = rest.split_once(" transferred to ")?;
        let player = player.trim_end();
        if player.is_empty() {
            return None;
        }
        return Some(Event::Ownership {
            object: object.to_string(),
            player: player.to_string(),
        });
    }
    if let Some(rest) = message.strip_prefix("Dealing ") {
        let (amount, kind) = rest.split_once(' ')?;
        let is_strike = match kind.trim_end() {
            "STRIKE damage" => true,
            "NON-STRIKE damage" => false,
            _ => return None,
        };
        return Some(Event::Dealt {
            amount: amount.parse().ok()?,
            is_strike,
        });
    }
    if let Some(rest) = message.strip_prefix("damage has been taken: ") {
        let (amount, source) = rest.split_once(", from source:")?;
        return Some(Event::DamageTaken {
            amount: amount.parse().ok()?,
            source: source.trim().to_string(),
        });
    }
    None
}

fn parse_mode(message: &str) -> Option<Event> {
    if let Some(rest) = message.strip_prefix("ECLIPTICA_META version=") {
        let (version, rest) = rest.split_once(" updated=")?;
        let (updated_at, label) = rest.split_once(" label=")?;
        let updated_at = updated_at.trim();
        let label = label.trim();
        if updated_at.len() > 32
            || label.len() > 32
            || !updated_at.chars().all(|character| {
                character.is_ascii_digit() || matches!(character, 'T' | 'Z' | ':' | '.' | '+' | '-')
            })
            || label
                .chars()
                .any(|character| character.is_control() || character.is_whitespace())
        {
            return None;
        }
        return Some(Event::WorldMeta {
            version: version.trim().parse().ok()?,
            updated_at: updated_at.to_string(),
            label: label.to_string(),
        });
    }
    let trimmed = message.trim();
    if trimmed.starts_with("specytaty imput") || trimmed.starts_with("new specatator") {
        return Some(Event::Spectator);
    }
    if let Some(rest) = message.strip_prefix("ECLIPTICA - now ") {
        if let Some(rest) = rest.strip_prefix("fighting boss: ") {
            let (name, rest) = rest.split_once("(Clone)")?;
            let phase = rest
                .split_once(" on phase: ")
                .map_or("", |(_, phase)| phase.trim());
            return Some(Event::BossFight {
                name: name.to_string(),
                phase: phase.to_string(),
            });
        }
        if let Some(rest) = rest.strip_prefix("in stage: ") {
            let (name, rest) = rest.split_once(" on phase: ")?;
            let (progress, class) = rest.split_once(" as class: ")?;
            let progress = progress
                .parse::<f32>()
                .ok()
                .filter(|value| value.is_finite() && *value >= 0.0)?;
            let name = name.strip_prefix("Stage_").unwrap_or(name);
            return Some(Event::Stage {
                name: name.to_string(),
                progress,
                class: class.trim().to_string(),
            });
        }
        if rest.starts_with("in intermission") {
            return Some(Event::Intermission);
        }
        if rest.starts_with("in lobby") {
            return Some(Event::Lobby);
        }
        return None;
    }
    if let Some(rest) = message.strip_prefix("Boss ") {
        let name = rest
            .strip_suffix("dead, personal damage dealt: ")?
            .trim_end();
        return Some(Event::BossDead {
            name: name.to_string(),
        });
    }
    if let Some(rest) = message.strip_prefix("fading out music ") {
        let trimmed = rest.trim();
        let channel = trimmed.strip_prefix('#').unwrap_or(trimmed);
        return Some(Event::MusicFade(channel.parse().ok()?));
    }
    None
}

fn parse_room(message: &str) -> Option<Event> {
    if let Some(rest) = message.strip_prefix("[Behaviour] Entering Room: ") {
        return Some(Event::RoomEnter(rest.trim_end().to_string()));
    }
    if let Some(rest) = message.strip_prefix("[Behaviour] Joining wrld_") {
        return Some(Event::RoomJoin(format!("wrld_{}", rest.trim_end())));
    }
    if let Some(rest) = message.strip_prefix("User Authenticated: ") {
        let (name, user_id) = name_and_user_id(rest)?;
        return Some(Event::SelfName { name, user_id });
    }
    if let Some(rest) = message.strip_prefix("[Behaviour] OnPlayerJoined ") {
        let (name, user_id) = name_and_user_id(rest)?;
        return Some(Event::PlayerJoined { name, user_id });
    }
    if let Some(rest) = message.strip_prefix("[Behaviour] OnPlayerLeft ") {
        let (name, user_id) = name_and_user_id(rest)?;
        return Some(Event::PlayerLeft { name, user_id });
    }
    if let Some(rest) = message.strip_prefix("ECLIPTICA saving SESSION ID ") {
        return Some(Event::SessionSave(rest.trim().to_string()));
    }
    if message.trim_end() == "[Behaviour] OnLeftRoom"
        || message.starts_with("VRCApplication: HandleApplicationQuit")
    {
        return Some(Event::RoomLeft);
    }
    if message.trim_end() == "Local controller dead, switching off." {
        return Some(Event::PlayerDead);
    }
    if let Some(rest) =
        message.strip_prefix("[VRCVrIkController] [IK Debug Log] Immobile status changed to: ")
    {
        let is_immobile = match rest.trim_end() {
            "True" => true,
            "False" => false,
            _ => return None,
        };
        return Some(Event::Immobile(is_immobile));
    }
    None
}

fn parse_spawn(message: &str) -> Option<Event> {
    if let Some(rest) = message.strip_prefix("spawn token, ") {
        let (rune_flag, chance) = rest.split_once(", ")?;
        let is_rune = match rune_flag {
            "True" => true,
            "False" => false,
            _ => return None,
        };
        return Some(Event::TokenSpawn {
            is_rune,
            chance: chance.trim().parse().ok()?,
        });
    }
    if let Some(rest) = message.strip_prefix("STRIKE DMG: ") {
        return Some(Event::StrikeTotal(rest.trim().parse().ok()?));
    }
    if let Some(rest) = message.strip_prefix("NON-STRIKE DMG: ") {
        return Some(Event::NonStrikeTotal(rest.trim().parse().ok()?));
    }
    if let Some(rest) = message.strip_prefix("Initializing Enemy POOL ID") {
        let (slot, kind) = rest.split_once(" as ENEMY ID ")?;
        return Some(Event::EnemySpawn {
            slot: slot.parse().ok()?,
            kind: kind.trim().parse().ok()?,
        });
    }
    if let Some(rest) = message.strip_prefix("Retiring Enemy POOL ID") {
        return Some(Event::EnemyRetire(rest.trim().parse().ok()?));
    }
    if let Some(rest) = message.strip_prefix("[Behaviour] No targets to encode on ") {
        let name = rest.trim_end().strip_suffix("(Clone)")?;
        return Some(Event::EnemyName(name.to_string()));
    }
    None
}

fn name_and_user_id(rest: &str) -> Option<(String, String)> {
    let (name, id) = rest.trim_end().rsplit_once(" (usr_")?;
    let id = id.strip_suffix(')')?;
    let name = name.trim();
    if name.is_empty()
        || id.is_empty()
        || id.len() > 64
        || !id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
    {
        return None;
    }
    Some((name.to_string(), format!("usr_{id}")))
}

pub(crate) fn format_clock(timestamp: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        timestamp / 3600 % 24,
        timestamp / 60 % 60,
        timestamp % 60
    )
}

fn month_start(year: u64, month: u64) -> u64 {
    365 * year + year / 4 - year / 100 + year / 400 + (153 * (month + 1)) / 5
}

pub(crate) fn civil(timestamp: u64) -> (u64, u64, u64) {
    let days = timestamp / 86400;
    let mut year = days * 400 / 146_097;
    while month_start(year + 1, 3) <= days {
        year += 1;
    }
    while year > 0 && month_start(year, 3) > days {
        year -= 1;
    }
    let month = (3..=14)
        .rev()
        .find(|&candidate| month_start(year, candidate) <= days)
        .unwrap_or(3);
    let day = days - month_start(year, month) + 1;
    if month > 12 {
        (year + 1, month - 12, day)
    } else {
        (year, month, day)
    }
}

pub(crate) fn format_date(timestamp: u64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (year, month, day) = civil(timestamp);
    format!(
        "{} {day} {year}",
        MONTHS[(crate::numeric::to_usize(month) - 1).min(11)]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_round_trips_parse_timestamp() {
        for year in [1999u64, 2000, 2024, 2026, 2100] {
            for month in 1..=12u64 {
                for day in [1u64, 15, 28] {
                    let text = format!("{year:04}.{month:02}.{day:02} 23:59:58");
                    let timestamp = parse_timestamp(&text).unwrap();
                    assert_eq!(civil(timestamp), (year, month, day), "{text}");
                }
            }
        }
        let leap_day = parse_timestamp("2024.02.29 00:00:00").unwrap();
        assert_eq!(civil(leap_day), (2024, 2, 29));
        assert_eq!(civil(leap_day + 86400), (2024, 3, 1));
        let new_years_eve = parse_timestamp("2026.12.31 12:00:00").unwrap();
        assert_eq!(civil(new_years_eve + 86400), (2027, 1, 1));
        assert_eq!(
            format_date(parse_timestamp("2026.10.22 14:05:00").unwrap()),
            "Oct 22 2026"
        );
    }

    #[test]
    fn ownership_unicode() {
        let event =
            parse_message("ownership of ManalyteBig transferred to Be\u{430}rHands").unwrap();
        assert_eq!(
            event,
            Event::Ownership {
                object: "ManalyteBig".into(),
                player: "Be\u{430}rHands".into()
            }
        );
        let event = parse_message("ownership of BigWolf transferred to \u{1d04}\u{29c}\u{1d07}\u{1d05}\u{1d1c}\u{493} \u{6c17}\u{307e}\u{3050}\u{308c}").unwrap();
        match event {
            Event::Ownership { player, .. } => assert_eq!(player.chars().count(), 11),
            _ => panic!(),
        }
    }

    #[test]
    fn boss_lines() {
        assert_eq!(
            parse_message(
                "ECLIPTICA - now fighting boss: ObisidusPhase2(Clone) on phase: 0.7223684"
            ),
            Some(Event::BossFight {
                name: "ObisidusPhase2".into(),
                phase: "0.7223684".into()
            })
        );
        assert_eq!(
            parse_message("ECLIPTICA - now fighting boss: Hakli(Clone) (UnityEngine.GameObject)"),
            Some(Event::BossFight {
                name: "Hakli".into(),
                phase: String::new()
            })
        );
        assert_eq!(
            parse_message("Boss Kakarot dead, personal damage dealt: "),
            Some(Event::BossDead {
                name: "Kakarot".into()
            })
        );
        assert_eq!(
            parse_message("STRIKE DMG: 4793"),
            Some(Event::StrikeTotal(4793))
        );
        assert_eq!(
            parse_message("NON-STRIKE DMG: 0"),
            Some(Event::NonStrikeTotal(0))
        );
    }

    #[test]
    fn damage_lines() {
        assert_eq!(
            parse_message("Dealing 140 STRIKE damage"),
            Some(Event::Dealt {
                amount: 140,
                is_strike: true
            })
        );
        assert_eq!(
            parse_message("Dealing 5 NON-STRIKE damage"),
            Some(Event::Dealt {
                amount: 5,
                is_strike: false
            })
        );
        assert_eq!(parse_known("Dealing 5 MAGIC damage"), None);
        assert_eq!(
            parse_message("damage has been taken: 12, from source: (Khepri) attack_Claws2"),
            Some(Event::DamageTaken {
                amount: 12,
                source: "(Khepri) attack_Claws2".into()
            })
        );
        assert_eq!(
            parse_message("damage has been taken: 2, from source: "),
            Some(Event::DamageTaken {
                amount: 2,
                source: String::new()
            })
        );
        assert_eq!(
            parse_message("damage has been taken: 2, from source:"),
            Some(Event::DamageTaken {
                amount: 2,
                source: String::new()
            })
        );
    }

    #[test]
    fn stage_line() {
        let event = parse_message(
            "ECLIPTICA - now in stage: Stage_Hall of Beginnings on phase: 0 as class: Spellhammer",
        )
        .unwrap();
        assert_eq!(
            event,
            Event::Stage {
                name: "Hall of Beginnings".into(),
                progress: 0.0,
                class: "Spellhammer".into()
            }
        );
        assert_eq!(
            parse_message("ECLIPTICA - now in intermission"),
            Some(Event::Intermission)
        );
        assert_eq!(
            parse_message("ECLIPTICA - now in lobby"),
            Some(Event::Lobby)
        );
    }

    #[test]
    fn room_left() {
        let line = split_line("2026.09.06 21:44:44 Debug      -  [Behaviour] OnLeftRoom").unwrap();
        assert_eq!(parse_message(line.message), Some(Event::RoomLeft));
        assert_eq!(
            parse_message("VRCApplication: HandleApplicationQuit at 8111.613"),
            Some(Event::RoomLeft)
        );
        assert!(
            split_line("  at \u{cc}\u{ce}\u{ce}\u{cc}.OnLeftRoom () [0x00000] in <0>:0 ").is_none()
        );
    }

    #[test]
    fn player_dead() {
        let line =
            split_line("2026.09.08 08:20:42 Debug      -  Local controller dead, switching off.")
                .unwrap();
        assert_eq!(parse_message(line.message), Some(Event::PlayerDead));
        assert_eq!(parse_known("Tracking boss as defeated in-run."), None);
    }

    #[test]
    fn token_spawn() {
        assert_eq!(
            parse_message("spawn token, False, 0"),
            Some(Event::TokenSpawn {
                is_rune: false,
                chance: 0
            })
        );
        assert_eq!(
            parse_message("spawn token, True, 55"),
            Some(Event::TokenSpawn {
                is_rune: true,
                chance: 55
            })
        );
        assert_eq!(parse_known("spawn token, Maybe, 5"), None);
    }

    #[test]
    fn session_save_and_room_join() {
        assert_eq!(
            parse_message("ECLIPTICA saving SESSION ID 19854"),
            Some(Event::SessionSave("19854".into()))
        );
        assert_eq!(
            parse_known("ECLIPTICA MASTER Setting SESSION ID to 2505"),
            None
        );
        assert_eq!(
            parse_message("[Behaviour] Joining wrld_0fb88df3-2057-4c2f-8e06-e948864378fd:87887~hidden(usr_4e64b21b-fbd0-4c12-8b55-c8c500b517b1)~region(use)\r"),
            Some(Event::RoomJoin(
                "wrld_0fb88df3-2057-4c2f-8e06-e948864378fd:87887~hidden(usr_4e64b21b-fbd0-4c12-8b55-c8c500b517b1)~region(use)".into()
            ))
        );
        assert_eq!(
            parse_known("[Behaviour] Joining or Creating Room: Ecliptica - Demo Playtest"),
            None
        );
        assert_eq!(
            parse_message("[Behaviour] Entering Room: Ecliptica - Demo Playtest\r"),
            Some(Event::RoomEnter("Ecliptica - Demo Playtest".into()))
        );
        assert_eq!(
            parse_message("[Behaviour] Entering Room: Sky Dream"),
            Some(Event::RoomEnter("Sky Dream".into()))
        );
    }

    #[test]
    fn self_name() {
        let line = split_line(
            "2026.10.22 13:44:35 Debug      -  User Authenticated: WhyKnot (usr_4e64b21b-fbd0-4c12-8b55-c8c500b517b1)\r",
        )
        .unwrap();
        assert_eq!(
            parse_message(line.message),
            Some(Event::SelfName {
                name: "WhyKnot".into(),
                user_id: "usr_4e64b21b-fbd0-4c12-8b55-c8c500b517b1".into()
            })
        );
        assert_eq!(
            parse_message("User Authenticated: Be\u{430}r (Hands) (usr_1)"),
            Some(Event::SelfName {
                name: "Be\u{430}r (Hands)".into(),
                user_id: "usr_1".into()
            })
        );
        assert_eq!(parse_known("User Authenticated:  (usr_1)"), None);
        assert_eq!(parse_known("User Authenticated: WhyKnot"), None);
        assert_eq!(parse_known("User Authenticated: WhyKnot (usr_)"), None);
        assert_eq!(parse_known("User Authenticated: WhyKnot (usr_1"), None);
        assert_eq!(parse_known("User Authenticated: WhyKnot (usr_a b)"), None);
    }

    fn joined(name: &str, user_id: &str) -> Event {
        Event::PlayerJoined {
            name: name.into(),
            user_id: user_id.into(),
        }
    }

    fn left(name: &str, user_id: &str) -> Event {
        Event::PlayerLeft {
            name: name.into(),
            user_id: user_id.into(),
        }
    }

    #[test]
    fn player_joined_and_left() {
        let line = split_line(
            "2026.10.22 13:44:49 Debug      -  [Behaviour] OnPlayerJoined WhyKnot (usr_4e64b21b-fbd0-4c12-8b55-c8c500b517b1)\r",
        )
        .unwrap();
        assert_eq!(
            parse_message(line.message),
            Some(joined(
                "WhyKnot",
                "usr_4e64b21b-fbd0-4c12-8b55-c8c500b517b1"
            ))
        );
        let line = split_line(
            "2026.10.22 13:48:37 Debug      -  [Behaviour] OnPlayerLeft WhyKnot (usr_4e64b21b-fbd0-4c12-8b55-c8c500b517b1)",
        )
        .unwrap();
        assert_eq!(
            parse_message(line.message),
            Some(left("WhyKnot", "usr_4e64b21b-fbd0-4c12-8b55-c8c500b517b1"))
        );
        assert_eq!(
            parse_message("[Behaviour] OnPlayerJoined Be\u{430}r (Hands) (usr_97dd)"),
            Some(joined("Be\u{430}r (Hands)", "usr_97dd"))
        );
        assert_eq!(
            parse_message("[Behaviour] OnPlayerJoined  two  spaces  (x) (usr_1)"),
            Some(joined("two  spaces  (x)", "usr_1"))
        );
        assert_eq!(
            parse_message("[Behaviour] OnPlayerLeft (usr_fake) (usr_2)"),
            Some(left("(usr_fake)", "usr_2"))
        );
        assert_eq!(
            parse_message("[Behaviour] OnPlayerJoined \u{6c17}\u{307e}\u{3050}\u{308c} (usr_3)"),
            Some(joined("\u{6c17}\u{307e}\u{3050}\u{308c}", "usr_3"))
        );
    }

    #[test]
    fn player_lines_that_are_not_join_or_leave() {
        assert_eq!(parse_known("[Behaviour] OnPlayerLeftRoom"), None);
        assert_eq!(parse_known("[Behaviour] OnPlayerLeftRoom\r"), None);
        assert_eq!(
            parse_known("[Behaviour] OnPlayerLeftRoom WhyKnot (usr_1)"),
            None
        );
        assert_eq!(
            parse_known("[Behaviour] OnPlayerJoinComplete WhyKnot"),
            None
        );
        assert_eq!(
            parse_known("[Behaviour] OnPlayerEnteredRoom WhyKnot (usr_1)"),
            None
        );
        assert_eq!(parse_known("[Behaviour] OnPlayerJoined WhyKnot"), None);
        assert_eq!(parse_known("[Behaviour] OnPlayerLeft WhyKnot"), None);
        assert_eq!(parse_known("[Behaviour] OnPlayerJoined (usr_1)"), None);
        assert_eq!(parse_known("[Behaviour] OnPlayerJoined  (usr_1)"), None);
        assert_eq!(
            parse_known("[Behaviour] OnPlayerJoined WhyKnot (usr_)"),
            None
        );
        assert_eq!(
            parse_known("[Behaviour] OnPlayerJoined WhyKnot (usr_1) trailing"),
            None
        );
        assert_eq!(parse_known("OnPlayerJoined WhyKnot (usr_1)"), None);
        assert_eq!(
            parse_message(&format!(
                "[Behaviour] OnPlayerJoined A (usr_{})",
                "a".repeat(65)
            )),
            None
        );
        assert_eq!(
            parse_message("[Behaviour] OnLeftRoom"),
            Some(Event::RoomLeft)
        );
    }

    #[test]
    fn empty_class_parses() {
        assert_eq!(
            parse_message(
                "ECLIPTICA - now in stage: Stage_ProtoColony on phase: 0.1220348 as class: "
            ),
            Some(Event::Stage {
                name: "ProtoColony".into(),
                progress: 0.122_034_8,
                class: String::new(),
            })
        );
    }

    #[test]
    fn enemy_pool() {
        assert_eq!(
            parse_message("Retiring Enemy POOL ID19"),
            Some(Event::EnemyRetire(19))
        );
        assert_eq!(
            parse_message("Initializing Enemy POOL ID17 as ENEMY ID 87"),
            Some(Event::EnemySpawn { slot: 17, kind: 87 })
        );
        assert_eq!(
            parse_message("[Behaviour] No targets to encode on Neko1(Clone)"),
            Some(Event::EnemyName("Neko1".into()))
        );
        assert_eq!(
            parse_message("[Behaviour] No targets to encode on Ice Squid(Clone)"),
            Some(Event::EnemyName("Ice Squid".into()))
        );
        assert_eq!(
            parse_known("Initializing Enemy POOL IDx as ENEMY ID 45"),
            None
        );
        assert_eq!(parse_known("Backup Active, swapping..."), None);
        assert_eq!(parse_known("No backup active, creating new."), None);
    }

    #[test]
    fn unparsed_world_lines_are_kept_whole() {
        for message in [
            "Tracking boss as defeated in-run.",
            "Backup Active, swapping...",
            "No backup active, creating new.",
            "Advancing Stage Progress to: 5",
            "ENEMY Kakarot INTRO SLAP.",
            "ECLIPTICA MASTER Setting SESSION ID to 2505",
            "spawn token, Maybe, 5",
            "Removed player Lena",
            "homing M41D",
            "[Behaviour] I am MASTER",
        ] {
            assert_eq!(
                parse_message(message),
                Some(Event::WorldLine(message.into())),
                "{message}"
            );
        }
        for message in [
            "2.5",
            "[Behaviour] OnPlayerLeftRoom",
            "OnPlayerJoined WhyKnot (usr_1)",
            "[Behaviour] OnPlayerJoined WhyKnot",
            "Microphone device changed",
        ] {
            assert_eq!(parse_message(message), None, "{message}");
        }
    }

    #[test]
    fn non_events() {
        assert_eq!(parse_known("Advancing Stage Progress to: 5"), None);
        assert_eq!(parse_known("2.5"), None);
        assert_eq!(parse_known("Tracking boss as defeated in-run."), None);
    }

    #[test]
    fn line_split() {
        let line =
            split_line("2026.09.07 09:03:54 Debug      -  Dealing 90 STRIKE damage").unwrap();
        assert_eq!(line.message, "Dealing 90 STRIKE damage");
        let next_line =
            split_line("2026.09.07 09:03:55 Warning    -  ENEMY Kakarot INTRO SLAP.").unwrap();
        assert_eq!(next_line.timestamp, line.timestamp + 1);
        assert!(split_line("  at UnityEngine.EventSystems.ExecuteEvents.Execute").is_none());
        assert!(split_line("").is_none());
    }

    #[test]
    fn world_meta_spectator_and_localization_keys() {
        assert_eq!(
            parse_message("ECLIPTICA_META version=54 updated=2026-11-02T22:26:02.207Z label=v0.61"),
            Some(Event::WorldMeta {
                version: 54,
                updated_at: "2026-11-02T22:26:02.207Z".into(),
                label: "v0.61".into(),
            })
        );
        assert_eq!(
            parse_message("ECLIPTICA_META version=54 updated= label="),
            Some(Event::WorldMeta {
                version: 54,
                updated_at: String::new(),
                label: String::new(),
            })
        );
        assert_eq!(parse_message("specytaty imput"), Some(Event::Spectator));
        assert_eq!(parse_message("new specatator\r"), Some(Event::Spectator));
        assert_eq!(
            parse_message("[LocalizationHandler] Key \"e_boss_foo\""),
            None
        );
        assert_eq!(
            parse_message("[LocalizationHandler] Key \"upg_slash\""),
            None
        );
    }

    #[test]
    fn music_fade_and_immobile() {
        let hashed = parse_message("fading out music #3").expect("hashed fade");
        assert_eq!(hashed, Event::MusicFade(3));
        assert_eq!(hashed.label(), "music_fade");
        for (line, channel) in [
            ("fading out music 1", 1),
            ("fading out music 2", 2),
            ("fading out music 3", 3),
            ("fading out music 6\r", 6),
            ("fading out music 7", 7),
        ] {
            assert_eq!(
                parse_message(line),
                Some(Event::MusicFade(channel)),
                "{line}"
            );
        }
        assert_eq!(
            parse_message("fading out music soon"),
            Some(Event::WorldLine("fading out music soon".into()))
        );
        let locked =
            parse_message("[VRCVrIkController] [IK Debug Log] Immobile status changed to: True\r")
                .expect("immobile true");
        assert_eq!(locked, Event::Immobile(true));
        assert_eq!(locked.label(), "immobile");
        assert_eq!(
            parse_message("[VRCVrIkController] [IK Debug Log] Immobile status changed to: False"),
            Some(Event::Immobile(false))
        );
        assert_eq!(
            parse_message("[VRCVrIkController] [IK Debug Log] Immobile status changed to: Maybe"),
            None
        );
    }
}
