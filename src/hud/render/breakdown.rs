use super::Renderer;
use super::format::{compact, group_digits};
use super::layout::{ATTACK_BAR, ATTACK_DAMAGE, CONTENT_WIDTH, MARGIN};
use super::theme::{
    ACCENT, AMBER, BACKGROUND, CARD, DANGER, DIM, FONT_BODY, FONT_LABEL, FONT_TINY, TEXT, mix,
};
use crate::game::run::Tally;
use crate::game::source::is_generic_attacker;
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT, DT_VCENTER};

const ROW_HEIGHT: i32 = 22;

pub(super) fn format_strike_line(
    prefix: &str,
    strike: u64,
    non_strike: u64,
    is_compact: bool,
) -> String {
    let format_number = |value: u64| {
        if is_compact {
            compact(value)
        } else {
            group_digits(value)
        }
    };
    let total = strike.saturating_add(non_strike);
    if total > 0 {
        let percent = (u128::from(strike) * 100 + u128::from(total) / 2) / u128::from(total);
        format!(
            "{prefix}  {} strike ({percent}%) + {} other",
            format_number(strike),
            format_number(non_strike)
        )
    } else {
        format!(
            "{prefix}  {} strike + {} other",
            format_number(strike),
            format_number(non_strike)
        )
    }
}

impl Renderer {
    pub(super) fn draw_strike_breakdown(
        &self,
        top: i32,
        prefix: &str,
        strike: u64,
        non_strike: u64,
    ) {
        let width = CONTENT_WIDTH - 24;
        let full = format_strike_line(prefix, strike, non_strike, false);
        let line = if self.text_width(FONT_BODY, &full) <= self.device_pixels(width) {
            full
        } else {
            format_strike_line(prefix, strike, non_strike, true)
        };
        self.text((MARGIN + 12, top, width), FONT_BODY, TEXT, DT_LEFT, &line);
        let total = strike.saturating_add(non_strike);
        if total > 0 {
            let fraction = crate::numeric::to_f32(strike) / crate::numeric::to_f32(total);
            self.bar_on(
                (MARGIN + 12, top + 20, width, 3),
                fraction,
                AMBER,
                mix(CARD, ACCENT, 0.55),
            );
        }
    }
    pub(super) fn breakdown(&self, top: i32, tallies: &[Tally], note: Option<&str>, empty: &str) {
        self.text(
            (MARGIN + 12, top, CONTENT_WIDTH - 24),
            FONT_LABEL,
            DIM,
            DT_LEFT,
            "TOP ATTACKS",
        );
        if let Some(note) = note {
            self.text(
                (MARGIN + 12, top, CONTENT_WIDTH - 24),
                FONT_TINY,
                DIM,
                DT_RIGHT,
                note,
            );
        }
        if tallies.is_empty() {
            self.text_in_bounds(
                (MARGIN + 12, top + 18, CONTENT_WIDTH - 24, ROW_HEIGHT * 3),
                FONT_BODY,
                DIM,
                DT_CENTER | DT_VCENTER,
                empty,
            );
            return;
        }
        let mut attacks: Vec<&Tally> = tallies.iter().collect();
        attacks.sort_by_key(|tally| std::cmp::Reverse(tally.total));
        attacks.truncate(3);
        let peak = crate::numeric::to_f32(attacks[0].total.max(1));
        let (damage_x, damage_width) = ATTACK_DAMAGE;
        let is_full = attacks.iter().all(|tally| {
            self.text_width(FONT_BODY, &group_digits(tally.total))
                <= self.device_pixels(damage_width)
        });
        let middle = DT_VCENTER;
        for (index, tally) in attacks.iter().enumerate() {
            let row_y = top + 18 + crate::numeric::to_i32(index) * ROW_HEIGHT;
            let label = if is_generic_attacker(&tally.who) {
                tally.attack.clone()
            } else {
                format!("{}  {}", tally.who, tally.attack)
            };
            let count = format!("x{}", tally.hits);
            let (bar_x, bar_width) = ATTACK_BAR;
            let name_width = bar_x - 8 - (MARGIN + 12);
            let count_width = self.unscale(self.text_width(FONT_TINY, &count)) + 6;
            self.text_in_bounds(
                (MARGIN + 12, row_y, name_width - count_width, ROW_HEIGHT),
                FONT_BODY,
                TEXT,
                DT_LEFT | middle,
                &label,
            );
            self.text_in_bounds(
                (MARGIN + 12, row_y, name_width, ROW_HEIGHT),
                FONT_TINY,
                DIM,
                DT_RIGHT | middle,
                &count,
            );
            let fraction = crate::numeric::to_f32(tally.total) / peak;
            self.bar_on(
                (bar_x, row_y + ROW_HEIGHT / 2 - 2, bar_width, 4),
                fraction,
                mix(CARD, DANGER, 0.7),
                BACKGROUND,
            );
            let number = if is_full {
                group_digits(tally.total)
            } else {
                compact(tally.total)
            };
            self.text_in_bounds(
                (damage_x, row_y, damage_width, ROW_HEIGHT),
                FONT_BODY,
                TEXT,
                DT_RIGHT | middle,
                &number,
            );
        }
    }
}
