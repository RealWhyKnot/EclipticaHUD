use crate::game::names::{class_name, class_short, stage_name};
use crate::hud::render::{PartyPane, group_digits};
use crate::relay::party::PartyRow;
use crate::relay::proto::FLAG_SPECTATING;
use std::fmt::Write as _;

pub(crate) fn format_party_summary(pane: &PartyPane) -> Option<String> {
    if pane.rows.is_empty() {
        return None;
    }
    let is_boss = pane.is_boss_mode();
    let ordered = pane.ordered_rows();
    let total: u64 = ordered
        .iter()
        .map(|row| {
            if is_boss {
                row.boss_strike.saturating_add(row.boss_non_strike)
            } else {
                row.damage
            }
        })
        .sum();
    let mut out = String::new();
    match &pane.fight {
        Some(fight) => {
            let _ = write!(out, "{}", fight.name);
            if !fight.stage.is_empty() {
                let _ = write!(out, " ({})", stage_name(&fight.stage));
            }
            let outcome = if fight.is_live {
                "In Progress"
            } else if fight.is_down {
                "Kill"
            } else if fight.is_lost {
                "Wipe"
            } else {
                "Ended"
            };
            let _ = write!(
                out,
                " - {}:{:02} - {outcome}",
                fight.secs / 60,
                fight.secs % 60
            );
        }
        None => {
            let _ = write!(out, "Shared Damage");
        }
    }
    if is_boss {
        let _ = write!(out, " [Boss Damage]");
    }
    for (index, row) in ordered.iter().enumerate() {
        let _ = write!(out, "\n{}. {}", index + 1, row.name);
        if row.flags & FLAG_SPECTATING != 0 {
            let _ = write!(out, " [SPEC]");
        } else if let Some(short) = class_short(row.class_id) {
            let _ = write!(out, " [{short}]");
        }
        let value = if is_boss {
            row.boss_strike.saturating_add(row.boss_non_strike)
        } else {
            row.damage
        };
        if is_boss && value == 0 {
            let _ = write!(out, " - --");
        } else if total > 0 {
            let share = (u128::from(value) * 100 + u128::from(total) / 2) / u128::from(total);
            let _ = write!(out, " - {} ({share}%)", group_digits(value));
        } else {
            let _ = write!(out, " - {}", group_digits(value));
        }
        let _ = write!(out, " | Taken: {}", group_digits(row.taken));
    }
    Some(out)
}

pub(crate) fn format_row_tooltip(row: &PartyRow, total_damage: u64, is_boss_mode: bool) -> String {
    let mut out = String::new();
    let _ = write!(out, "{}", row.name);
    if let Some(full) = class_name(row.class_id) {
        let _ = write!(out, " \u{b7} Class: {full}");
    }
    if row.flags & FLAG_SPECTATING != 0 {
        let _ = write!(out, " \u{b7} Spectating");
    }
    let share = row.share.or_else(|| {
        (total_damage > 0).then(|| {
            crate::numeric::to_u32(
                (u128::from(row.damage) * 100 + u128::from(total_damage) / 2)
                    / u128::from(total_damage),
            )
        })
    });
    let _ = write!(out, "\nDealt: {}", group_digits(row.damage));
    if let Some(percent) = share {
        let _ = write!(out, " ({percent}%)");
    }
    let _ = write!(out, " \u{b7} Taken: {}", group_digits(row.taken));
    let boss_total = row.boss_strike.saturating_add(row.boss_non_strike);
    if boss_total > 0 {
        let _ = write!(
            out,
            "\nBoss: {} (Strike {} \u{b7} Non-Strike {})",
            group_digits(boss_total),
            group_digits(row.boss_strike),
            group_digits(row.boss_non_strike)
        );
    } else if is_boss_mode && row.damage > 0 {
        let _ = write!(out, "\nBoss-only damage unavailable (older HUD)");
    }
    if row.max_dealt > 0 {
        let _ = write!(out, "\nMax hit: {}", group_digits(u64::from(row.max_dealt)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::render::{DamageMode, PartyFight};

    fn sample_pane() -> PartyPane {
        PartyPane {
            is_enabled: true,
            is_ready: true,
            fight: Some(PartyFight {
                name: "Ha'kli".to_string(),
                stage: "OuterHeven".to_string(),
                secs: 83,
                is_live: false,
                is_down: true,
                is_lost: false,
            }),
            rows: vec![
                PartyRow {
                    name: "Alice".to_string(),
                    damage: 100_000,
                    taken: 4_200,
                    boss_strike: 50_000,
                    boss_non_strike: 10_000,
                    max_dealt: 12_500,
                    class_id: 1,
                    ..Default::default()
                },
                PartyRow {
                    name: "Bob".to_string(),
                    is_local_player: true,
                    damage: 80_000,
                    taken: 1_000,
                    boss_strike: 70_000,
                    boss_non_strike: 5_000,
                    max_dealt: 9_800,
                    class_id: 4,
                    ..Default::default()
                },
                PartyRow {
                    name: "SpecPeer".to_string(),
                    damage: 0,
                    taken: 0,
                    flags: FLAG_SPECTATING,
                    ..Default::default()
                },
            ],
            ..PartyPane::default()
        }
    }

    #[test]
    fn formats_discord_summary_in_total_and_boss_modes() {
        assert_eq!(format_party_summary(&PartyPane::default()), None);

        let mut pane = sample_pane();
        let total = format_party_summary(&pane).expect("summary");
        assert!(total.starts_with("Ha'kli (Outer Heven) - 1:23 - Kill\n"));
        assert!(total.contains("1. Alice [THAU] - 100,000 (56%) | Taken: 4,200"));
        assert!(total.contains("2. Bob [SWRD] - 80,000 (44%) | Taken: 1,000"));
        assert!(total.contains("3. SpecPeer [SPEC] - 0 (0%) | Taken: 0"));

        pane.mode = DamageMode::Boss;
        let boss = format_party_summary(&pane).expect("boss summary");
        assert!(boss.starts_with("Ha'kli (Outer Heven) - 1:23 - Kill [Boss Damage]\n"));
        let lines: Vec<&str> = boss.lines().collect();
        assert!(lines[1].starts_with("1. Bob [SWRD] - 75,000 (56%)"));
        assert!(lines[2].starts_with("2. Alice [THAU] - 60,000 (44%)"));
        assert!(lines[3].starts_with("3. SpecPeer [SPEC] - --"));
    }

    #[test]
    fn row_tooltip_includes_class_boss_max_hit_and_v2_note() {
        let pane = sample_pane();
        let tip = format_row_tooltip(&pane.rows[0], 180_000, true);
        assert!(tip.contains("Alice \u{b7} Class: Thaumaturge"));
        assert!(tip.contains("Dealt: 100,000 (56%) \u{b7} Taken: 4,200"));
        assert!(tip.contains("Boss: 60,000 (Strike 50,000 \u{b7} Non-Strike 10,000)"));
        assert!(tip.contains("Max hit: 12,500"));
        assert!(!tip.contains(['\u{2014}', '\u{2013}']));

        let v2_peer = PartyRow {
            name: "Legacy".to_string(),
            damage: 50_000,
            taken: 500,
            flags: FLAG_SPECTATING,
            ..Default::default()
        };
        let v2_tip = format_row_tooltip(&v2_peer, 50_000, true);
        assert!(v2_tip.contains("Spectating"));
        assert!(v2_tip.contains("Boss-only damage unavailable (older HUD)"));
        assert!(!v2_tip.contains("Max hit:"));
    }
}
