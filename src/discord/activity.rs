use super::art::{
    boss_fallback, boss_large, class_fallback, class_small, intermission_large, lobby_large,
    map_large,
};
use super::{GameState, Life, Mode, REPOSITORY, base_name, boss_name, phase_name, stage_name};
use crate::game::run::phase_number;
use std::fmt::Write as _;

const CYCLE_SECS: u64 = 15;

const TEXT_MAX: usize = 128;

const START_JITTER_SECS: u64 = 2;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Activity {
    pub(super) details: String,
    pub(super) state: Vec<String>,
    pub(super) since_key: Option<u64>,
    pub(super) start: Option<u64>,
    pub(super) large_image: String,
    pub(super) large_fallback: String,
    pub(super) large_text: String,
    pub(super) small_image: Option<String>,
    pub(super) small_fallback: Option<String>,
    pub(super) small_text: Option<String>,
    pub(super) location: Option<String>,
}

impl Activity {
    pub(super) fn stabilize_start(&mut self, anchor: &mut Option<(u64, u64)>) {
        let (Some(key), Some(start)) = (self.since_key, self.start) else {
            *anchor = None;
            return;
        };
        if let Some((saved_key, saved_start)) = *anchor
            && saved_key == key
            && saved_start.abs_diff(start) <= START_JITTER_SECS
        {
            self.start = Some(saved_start);
            return;
        }
        *anchor = Some((key, start));
    }

    pub(super) fn render_json(&self, large: &str, small: Option<&str>) -> String {
        let location = self
            .location
            .as_deref()
            .filter(|candidate| is_valid_location(candidate));
        let join_url = location.and_then(web_join_url);
        let secret = location.filter(|candidate| candidate.len() <= TEXT_MAX);
        let github = format!("https://github.com/{REPOSITORY}/releases/latest");
        let mut fields = vec![
            "\"type\":5".to_string(),
            format!("\"details\":{}", escape_json(&clip(&self.details))),
        ];
        if let (Some(url), Some(_)) = (&join_url, secret) {
            fields.push(format!("\"details_url\":{}", escape_json(url)));
        }
        if !self.state.is_empty() {
            fields.push(format!(
                "\"state\":{}",
                escape_json(&clip(&self.state.join(" | ")))
            ));
        }
        if let Some(started) = self.start {
            fields.push(format!("\"timestamps\":{{\"start\":{started}}}"));
        }
        let mut assets = vec![
            format!("\"large_image\":{}", escape_json(large)),
            format!("\"large_text\":{}", escape_json(&clip(&self.large_text))),
            format!("\"large_url\":{}", escape_json(&github)),
        ];
        if let (Some(key), Some(text)) = (small, self.small_text.as_deref()) {
            assets.push(format!("\"small_image\":{}", escape_json(key)));
            assets.push(format!("\"small_text\":{}", escape_json(&clip(text))));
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

    #[cfg(test)]
    pub(super) fn to_default_json(&self) -> String {
        self.render_json(&self.large_image, self.small_image.as_deref())
    }
}

struct Card {
    details: String,
    state: Vec<String>,
    large: String,
    large_fallback: String,
    large_text: String,
    since: Option<u64>,
}

pub(crate) fn activity(game_state: &GameState, now: u64, unix_now: u64) -> Option<Activity> {
    let run = game_state
        .runs
        .last()
        .filter(|current| current.end_timestamp.is_none());
    let mut card = Card {
        details: String::new(),
        state: Vec::new(),
        large: "logo".to_string(),
        large_fallback: "logo".to_string(),
        large_text: "Ecliptica".to_string(),
        since: run.map(|current| current.start_timestamp),
    };
    card.details = match game_state.mode {
        Mode::Idle if !game_state.is_in_ecliptica() => return None,
        Mode::Idle if game_state.boss.is_some() => stage(game_state, run, now, unix_now, &mut card),
        Mode::Idle | Mode::Lobby => lobby(game_state, &mut card),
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
    let small_image = class_small(&game_state.class);
    let small_fallback = class_fallback(&game_state.class);
    let small_text = small_image.as_ref().map(|_| game_state.class.clone());
    Some(Activity {
        details: card.details,
        state: card.state,
        since_key: card.since,
        start,
        large_image: card.large,
        large_fallback: card.large_fallback,
        large_text: card.large_text,
        small_image,
        small_fallback,
        small_text,
        location: game_state.location.clone(),
    })
}

fn lobby(game_state: &GameState, card: &mut Card) -> String {
    card.since = None;
    card.large = lobby_large();
    card.large_fallback = "logo".to_string();
    card.large_text = "Beginning Lobby".to_string();
    if game_state.roster.len() > 1 {
        card.state
            .push(format!("Party of {}", game_state.roster.len()));
    } else if !game_state.class.is_empty() {
        card.state.push(format!("Ready as {}", game_state.class));
    }
    "In the lobby".to_string()
}

fn intermission(
    game_state: &GameState,
    run: Option<&crate::game::run::Run>,
    now: u64,
    unix_now: u64,
    card: &mut Card,
) -> String {
    card.large = intermission_large();
    card.large_fallback = "logo".to_string();
    card.large_text = "The Inbetween".to_string();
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
        let phase = phase_number(boss);
        card.large = boss_large(base, &name);
        card.large_fallback = boss_fallback(base);
        card.large_text = if phase > 1 {
            format!("{name} (Phase {phase})")
        } else {
            name.to_string()
        };
        card.since = Some(game_state.fight_start);
        card.state
            .push(format!("{} DPS", short(game_state.fight_dps(now))));
        card.state
            .push(format!("{} damage", short(game_state.fight_damage)));
        card.state
            .push(format!("{} taken", short(game_state.fight_taken)));
        format!("Fighting {name}")
    } else {
        card.large = map_large(&game_state.stage);
        card.large_fallback = "logo".to_string();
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

fn pick(facts: &[String], unix_now: u64) -> String {
    facts[crate::numeric::to_usize(unix_now / CYCLE_SECS) % facts.len()].clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(game_state: &mut GameState, time: &str, message: &str) -> u64 {
        game_state
            .feed(&format!("2026.09.14 {time} Debug      -  {message}"))
            .expect("line parses")
    }

    #[test]
    fn lobby_and_intermission_show_zone_art_instead_of_logo() {
        let mut game_state = GameState::default();
        feed(
            &mut game_state,
            "03:59:35",
            "[Behaviour] Entering Room: Ecliptica",
        );
        let now = feed(&mut game_state, "03:59:36", "ECLIPTICA - now in lobby");
        let lobby_card = activity(&game_state, now, 1_800_000_000).expect("lobby activity");
        assert_eq!(
            lobby_card.large_image,
            "https://ecliptica.whyknot.dev/wiki-data/media/beginning-lobby.webp"
        );
        assert_eq!(lobby_card.large_fallback, "logo");
        assert_eq!(lobby_card.large_text, "Beginning Lobby");

        feed(
            &mut game_state,
            "04:00:00",
            "ECLIPTICA - now in stage: Stage_BalboaRuins on phase: 0.1 as class: Thaumaturge",
        );
        let inter_now = feed(
            &mut game_state,
            "04:05:00",
            "ECLIPTICA - now in intermission",
        );
        let inter_card = activity(&game_state, inter_now, 1_800_000_300).expect("intermission");
        assert_eq!(
            inter_card.large_image,
            "https://ecliptica.whyknot.dev/wiki-data/media/the-inbetween.webp"
        );
        assert_eq!(inter_card.large_text, "The Inbetween");
        assert_eq!(inter_card.small_image.as_deref(), Some("class_thaumaturge"));
    }

    #[test]
    fn boss_phase_text_and_fallback_plus_stable_start_timestamps() {
        let mut game_state = GameState::default();
        feed(
            &mut game_state,
            "03:59:35",
            "[Behaviour] Entering Room: Ecliptica",
        );
        feed(
            &mut game_state,
            "04:00:00",
            "ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Nekomancer",
        );
        let now = feed(
            &mut game_state,
            "04:01:00",
            "ECLIPTICA - now fighting boss: CorusPhase2(Clone) on phase: 0.4",
        );
        let mut first = activity(&game_state, now, 1_800_000_100).expect("boss activity");
        let mut second = activity(&game_state, now + 1, 1_800_000_102).expect("boss activity");
        assert_eq!(first.large_text, "Corus (Phase 2)");
        assert_eq!(first.large_fallback, "boss_corus");
        assert_eq!(first.small_image.as_deref(), Some("class_nekomancer"));

        let mut anchor = None;
        first.stabilize_start(&mut anchor);
        second.stabilize_start(&mut anchor);
        assert_eq!(first.start, second.start);
    }
}
