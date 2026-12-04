use super::format::{compact, group_digits};
use super::frame::{DamageMode, PartyPane, PartyView};
use super::hit::PartyHit;
use super::layout::{
    MARGIN, PARTY_CARD1, PARTY_CARD2, PARTY_CLOSE_BUTTON, PARTY_COPY_HIT, PARTY_DAMAGE,
    PARTY_HEIGHT, PARTY_MODE_HIT, PARTY_NEWER, PARTY_OLDER, PARTY_PAGE, PARTY_ROWS, PARTY_TAKEN,
    PARTY_TOGGLE, PARTY_WIDTH,
};
use super::party_board::BoardLook;
use super::theme::{
    ACCENT, AMBER, BACKGROUND, CARD, CONTROL_HOVER, DANGER, DIM, EDGE, FONT_BIG, FONT_BODY,
    FONT_LABEL, FONT_TINY, GLYPH_CLOSE, GLYPH_NEXT, GLYPH_PREVIOUS, GOOD, TEXT, mix,
};
use super::{Renderer, wide};
use crate::game::event::{format_clock, format_date};
use crate::game::state::Life;
use crate::hud::summary::format_row_tooltip;
use crate::relay::Link;
use crate::relay::party::PartyRow;
use std::borrow::Cow;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{
    DT_CALCRECT, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_VCENTER, DT_WORDBREAK, DrawTextW,
    GdiFlush, SelectObject, SetTextColor,
};

const OFF_LINES: [&str; 3] = [
    "While a boss fight is on, the HUD sends the server how much damage you've dealt and taken, at most once a second.",
    "Players in this instance who turn sharing on see those numbers beside your VRChat name, and you see theirs. Late joiners also see your run's stages and bosses but don't keep them.",
    "The server keeps all of it in memory only and drops yours when your run ends or you disconnect.",
];

pub(super) fn dead_look(life: Life) -> Option<(u32, &'static str)> {
    match life {
        Life::Down => Some((AMBER, "DEAD \u{b7} CAN REVIVE")),
        Life::Out => Some((DANGER, "DEAD \u{b7} NO REVIVE")),
        Life::Alive | Life::OneLeft => None,
    }
}

pub(super) fn ordinal(number: usize) -> String {
    let suffix = match (number % 10, number % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{number}{suffix}")
}

fn clock(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

impl PartyPane {
    pub(crate) fn board_head(&self) -> &'static str {
        if self.saved.is_some() {
            return "SAVED FIGHT";
        }
        match &self.fight {
            Some(fight) if fight.is_live => "THIS FIGHT",
            Some(_) => "LAST FIGHT",
            None => "BOSS DAMAGE",
        }
    }

    pub(crate) fn board_empty(&self) -> Option<&'static str> {
        if !self.rows.is_empty() {
            return None;
        }
        Some(match (self.is_ready, self.link) {
            (false, _) => "Nothing to show outside Ecliptica",
            (true, Link::Retrying) => "Can't reach the server. The HUD keeps trying.",
            (true, Link::Full) => "Sharing is full here. The HUD keeps trying.",
            (true, Link::Taken) => "Another HUD is sharing as you. Trying again soon.",
            (true, Link::Off | Link::Connecting) => "Connecting to the server",
            (true, Link::Connected) => "Damage shows up here once a boss fight starts",
        })
    }

    pub(crate) fn saved_when(&self) -> Option<String> {
        self.saved
            .map(|at| format!("{}, {}", format_date(at), &format_clock(at)[..5]))
    }

    pub(crate) fn page_label(&self) -> String {
        let total = self.pages + 1;
        format!("{}/{}", total - self.page.min(self.pages), total)
    }

    pub(crate) fn tip(&self, hit: PartyHit) -> Cow<'static, str> {
        match (hit, self.is_enabled, self.is_ready, self.link) {
            (PartyHit::Status, true, true, Link::Full) => {
                Cow::Borrowed("Too many players are sharing in this instance right now")
            }
            (PartyHit::Status, true, true, Link::Taken) => Cow::Borrowed(
                "Your VRChat account is sharing here from another HUD; close that one",
            ),
            (PartyHit::Mode, _, _, _) if self.is_boss_mode() => {
                Cow::Borrowed("Showing boss-only damage; click for total fight damage")
            }
            (PartyHit::Mode, _, _, _) => {
                Cow::Borrowed("Showing total fight damage; click for boss-only damage")
            }
            (PartyHit::Row(slot), _, _, _) => {
                let total_damage: u64 = self.rows.iter().map(|row| row.damage).sum();
                match self.board().into_iter().nth(slot) {
                    Some((_, row)) => {
                        Cow::Owned(format_row_tooltip(row, total_damage, self.is_boss_mode()))
                    }
                    None => Cow::Borrowed(PartyHit::Board.tip(self.is_enabled)),
                }
            }
            _ => Cow::Borrowed(hit.tip(self.is_enabled)),
        }
    }

    pub(crate) fn status(&self) -> (&'static str, u32) {
        match (self.is_enabled, self.is_ready, self.link) {
            (false, _, _) => ("off", DIM),
            (true, false, _) => ("waiting for Ecliptica", DIM),
            (true, true, Link::Connected) => ("connected", GOOD),
            (true, true, Link::Off | Link::Connecting) => ("connecting", AMBER),
            (true, true, Link::Retrying) => ("can't reach the server", DANGER),
            (true, true, Link::Full) => ("sharing is full", DANGER),
            (true, true, Link::Taken) => ("already sharing", DANGER),
        }
    }

    pub(crate) fn board(&self) -> Vec<(usize, &PartyRow)> {
        let ordered = self.ordered_rows();
        let mut out: Vec<_> = ordered
            .iter()
            .copied()
            .enumerate()
            .take(PARTY_ROWS)
            .collect();
        if let Some(index) = ordered
            .iter()
            .position(|row| row.is_local_player)
            .filter(|&index| index >= PARTY_ROWS)
        {
            out.truncate(PARTY_ROWS - 1);
            out.push((index, ordered[index]));
        }
        out
    }

    pub(super) fn gap_line(&self) -> Option<String> {
        let ordered = self.ordered_rows();
        let index = ordered.iter().position(|row| row.is_local_player)?;
        let me = ordered[index];
        let (other, ahead) = match index {
            0 => (ordered.get(1).copied()?, true),
            _ => (ordered[index - 1], false),
        };
        let metric = |row: &PartyRow| {
            if self.is_boss_mode() {
                row.boss_strike.saturating_add(row.boss_non_strike)
            } else {
                row.damage
            }
        };
        let gap = metric(me).abs_diff(metric(other));
        Some(match (gap, ahead) {
            (0, _) => format!("tied with {}", other.name),
            (_, true) => format!("{} ahead of {}", compact(gap), other.name),
            (_, false) => format!("{} behind {}", compact(gap), other.name),
        })
    }

    fn fight_title(&self) -> String {
        match &self.fight {
            Some(fight) if fight.is_live => {
                format!("{}   {}", fight.name.to_uppercase(), clock(fight.secs))
            }
            Some(fight) if fight.is_down => {
                format!("{} DOWN   {}", fight.name.to_uppercase(), clock(fight.secs))
            }
            Some(fight) => format!("{}   {}", fight.name.to_uppercase(), clock(fight.secs)),
            None => String::new(),
        }
    }
}

impl Renderer {
    pub(crate) fn draw_party(&mut self, view: &PartyView) {
        let pane = view.pane;
        self.fill(0, 0, PARTY_WIDTH, PARTY_HEIGHT, BACKGROUND);
        let middle = DT_VCENTER;
        self.text_in_bounds(
            (MARGIN, 8, 160, 24),
            FONT_LABEL,
            ACCENT,
            DT_LEFT | middle,
            "SHARED DAMAGE",
        );
        if !view.is_vr {
            let (toggle_x, toggle_y, _, toggle_height) = PARTY_TOGGLE;
            self.text_in_bounds(
                (toggle_x - 88, toggle_y, 80, toggle_height),
                FONT_TINY,
                DIM,
                DT_RIGHT | middle,
                "sharing",
            );
            let word = if pane.is_enabled { "On" } else { "Off" };
            self.text_button(
                PARTY_TOGGLE,
                view.control(PartyHit::Toggle, pane.is_enabled),
                word,
            );
            self.glyph_button(
                PARTY_CLOSE_BUTTON,
                view.control(PartyHit::Close, false),
                GLYPH_CLOSE,
            );
        }
        self.draw_party_status(pane);
        self.draw_party_board(pane);
        if !view.is_vr && pane.has_boss_totals() {
            self.draw_party_mode_toggle(view);
        }
        if pane.pages > 0 {
            self.draw_party_pager(view);
        }
        if !view.is_vr && !pane.rows.is_empty() {
            self.draw_party_copy(view);
        }
        if let Some(hit) = view.tip.filter(|_| !view.is_vr) {
            let tip = pane.tip(hit);
            self.tooltip(hit.bounds(), &tip, PARTY_WIDTH, PARTY_HEIGHT);
        }
        // SAFETY: GdiFlush takes no arguments and only waits for pending drawing.
        unsafe { GdiFlush() };
    }

    fn draw_party_status(&self, pane: &PartyPane) {
        let (card_x, card_y, card_width, card_height) = PARTY_CARD1;
        self.fill_rounded(card_x, card_y, card_width, card_height, 8, CARD);
        let (left, width) = (card_x + 12, card_width - 24);
        let middle = DT_VCENTER;
        let (word, color) = pane.status();
        let when = pane.saved_when();
        let shown = when.as_deref().unwrap_or(word);
        let shown_width = self.unscale(self.text_width(FONT_TINY, shown));
        self.text_in_bounds(
            (left, card_y + 6, width, 18),
            FONT_TINY,
            DIM,
            DT_RIGHT | middle,
            shown,
        );
        let lead = if when.is_none() {
            self.dot(left + width - shown_width - 14, card_y + 11, 8, color);
            26
        } else {
            12
        };
        let title = pane.fight_title();
        let right = left + width;
        self.text_in_bounds(
            (left, card_y + 6, width - shown_width - lead, 18),
            FONT_LABEL,
            DIM,
            DT_LEFT | middle,
            &title,
        );
        let (head, sub) = match (
            pane.is_enabled || pane.saved.is_some(),
            pane.local_player_index(),
        ) {
            (false, _) => (
                "Sharing is off".to_string(),
                "Turn it on above to compare boss damage with others here".to_string(),
            ),
            (true, None) if !pane.is_ready => (
                "Not in Ecliptica".to_string(),
                "Sharing starts when you join the world".to_string(),
            ),
            (true, None) => (
                "Waiting for a boss fight".to_string(),
                "Your place shows here once you deal boss damage".to_string(),
            ),
            (true, Some(place)) => {
                let rank = ordinal(place + 1);
                let rank_width = self.unscale(self.text_width(FONT_BIG, &rank));
                self.text_in_bounds(
                    (left, card_y + 28, rank_width + 2, 36),
                    FONT_BIG,
                    TEXT,
                    DT_LEFT | middle,
                    &rank,
                );
                let sharing_x = left + rank_width + 10;
                let of = format!("of {} sharing", pane.rows.len());
                self.text_in_bounds(
                    (sharing_x, card_y + 29, right - sharing_x, 18),
                    FONT_BODY,
                    TEXT,
                    DT_LEFT | middle,
                    &of,
                );
                let gap = pane
                    .gap_line()
                    .unwrap_or_else(|| "no one else here has sent damage yet".to_string());
                self.text_in_bounds(
                    (sharing_x, card_y + 47, right - sharing_x, 16),
                    FONT_TINY,
                    DIM,
                    DT_LEFT | middle,
                    &gap,
                );
                return;
            }
        };
        self.text_in_bounds(
            (left, card_y + 28, right - left, 18),
            FONT_BODY,
            TEXT,
            DT_LEFT | middle,
            &head,
        );
        self.text_in_bounds(
            (left, card_y + 47, right - left, 16),
            FONT_TINY,
            DIM,
            DT_LEFT | middle,
            &sub,
        );
    }

    fn draw_party_pager(&self, view: &PartyView) {
        let pane = view.pane;
        self.glyph_button(
            PARTY_OLDER,
            view.control_if(PartyHit::Older, pane.page < pane.pages),
            GLYPH_PREVIOUS,
        );
        self.glyph_button(
            PARTY_NEWER,
            view.control_if(PartyHit::Newer, pane.page > 0),
            GLYPH_NEXT,
        );
        let label = pane.page_label();
        self.text_in_bounds(PARTY_PAGE, FONT_TINY, DIM, DT_CENTER | DT_VCENTER, &label);
    }

    fn draw_party_mode_toggle(&self, view: &PartyView) {
        let (left, top, width, height) = PARTY_MODE_HIT;
        let half = width / 2;
        let is_boss = view.pane.is_boss_mode();
        let is_hovered = view.hover == Some(PartyHit::Mode);
        let is_pressed = view.pressed == Some(PartyHit::Mode);
        if is_hovered {
            self.fill_rounded(left, top, width, height, 6, CONTROL_HOVER);
        }
        self.outline(left, top, width, height, 6, EDGE);
        let active_x = if is_boss { left } else { left + half };
        let active_fill = if is_hovered && !is_pressed {
            mix(ACCENT, TEXT, 0.2)
        } else {
            ACCENT
        };
        self.fill_rounded(active_x, top, half, height, 6, active_fill);
        let inactive_ink = if is_hovered { TEXT } else { DIM };
        let (boss_ink, total_ink) = if is_boss {
            (BACKGROUND, inactive_ink)
        } else {
            (inactive_ink, BACKGROUND)
        };
        self.text_in_bounds(
            (left, top, half, height),
            FONT_TINY,
            boss_ink,
            DT_CENTER | DT_VCENTER,
            "Boss",
        );
        self.text_in_bounds(
            (left + half, top, width - half, height),
            FONT_TINY,
            total_ink,
            DT_CENTER | DT_VCENTER,
            "Total",
        );
    }

    fn draw_party_copy(&self, view: &PartyView) {
        if view.is_copied {
            let (left, top, width, height) = PARTY_COPY_HIT;
            self.fill_rounded(left, top, width, height, 6, mix(BACKGROUND, GOOD, 0.18));
            self.outline(left, top, width, height, 6, GOOD);
            self.text_in_bounds(
                PARTY_COPY_HIT,
                FONT_LABEL,
                GOOD,
                DT_CENTER | DT_VCENTER,
                "Copied",
            );
            return;
        }
        self.text_button(PARTY_COPY_HIT, view.control(PartyHit::Copy, false), "Copy");
    }

    fn draw_party_board(&self, pane: &PartyPane) {
        let (card_x, card_y, card_width, card_height) = PARTY_CARD2;
        self.fill_rounded(card_x, card_y, card_width, card_height, 8, CARD);
        let (left, width) = (card_x + 12, card_width - 24);
        let middle = DT_VCENTER;
        if !pane.is_enabled && pane.saved.is_none() {
            self.draw_party_off_explainer(card_y, left, width);
            return;
        }
        self.text_in_bounds(
            (left, card_y + 6, width, 18),
            FONT_LABEL,
            DIM,
            DT_LEFT | middle,
            pane.board_head(),
        );
        if let Some(message) = pane.board_empty() {
            let (body_y, body_height) = (card_y + 24, card_height - 24);
            self.text_in_bounds(
                (left, body_y, width, body_height),
                FONT_BODY,
                DIM,
                DT_CENTER | middle,
                message,
            );
            return;
        }
        let total = pane.rows.len();
        let count = if pane.present_count >= total {
            format!("{total} of {} here sharing", pane.present_count)
        } else {
            format!("{total} sharing")
        };
        let (damage_x, damage_width) = PARTY_DAMAGE;
        let (taken_x, taken_width) = PARTY_TAKEN;
        let is_boss = pane.is_boss_mode();
        let damage_head = if is_boss { "BOSS" } else { "DEALT" };
        let head_width = self.unscale(self.text_width(FONT_LABEL, pane.board_head()));
        let dealt_width = self.unscale(self.text_width(FONT_LABEL, damage_head));
        let count_x = left + head_width + 10;
        let count_width = damage_x + damage_width - dealt_width - 6 - count_x;
        self.text_in_bounds(
            (count_x, card_y + 6, count_width, 18),
            FONT_TINY,
            DIM,
            DT_LEFT | middle,
            &count,
        );
        self.text_in_bounds(
            (damage_x, card_y + 6, damage_width, 18),
            FONT_LABEL,
            DIM,
            DT_RIGHT | middle,
            damage_head,
        );
        self.text_in_bounds(
            (taken_x, card_y + 6, taken_width, 18),
            FONT_LABEL,
            mix(DIM, DANGER, 0.5),
            DT_RIGHT | middle,
            "TAKEN",
        );
        let board = pane.board();
        let metric = |row: &PartyRow| {
            if is_boss {
                row.boss_strike.saturating_add(row.boss_non_strike)
            } else {
                row.damage
            }
        };
        let leader = board.first().map_or(1, |(_, row)| metric(row).max(1));
        let is_full = board.iter().all(|(_, row)| {
            self.text_width(FONT_BODY, &group_digits(metric(row)))
                <= self.device_pixels(damage_width)
        });
        let is_full_taken = board.iter().all(|(_, row)| {
            self.text_width(FONT_BODY, &group_digits(row.taken)) <= self.device_pixels(taken_width)
        });
        let is_stale = pane.link != Link::Connected && pane.saved.is_none();
        let look = BoardLook {
            leader,
            is_full,
            is_full_taken,
            is_stale,
            mode: if is_boss {
                DamageMode::Boss
            } else {
                DamageMode::Total
            },
        };
        for (slot, (index, row)) in board.into_iter().enumerate() {
            self.party_board_row(row, slot, index, &look);
        }
    }

    fn draw_party_off_explainer(&self, card_y: i32, left: i32, width: i32) {
        self.text_in_bounds(
            (left, card_y + 6, width, 18),
            FONT_LABEL,
            DIM,
            DT_LEFT | DT_VCENTER,
            "WHAT GETS SHARED",
        );
        let mut row_y = card_y + 34;
        for line in OFF_LINES {
            row_y += self.paragraph(left, row_y, width, FONT_BODY, DIM, line) + 12;
        }
    }

    pub(super) fn paragraph(
        &self,
        left: i32,
        top: i32,
        width: i32,
        font: usize,
        color: u32,
        text: &str,
    ) -> i32 {
        // SAFETY: `self.device_context` and the font are owned by this renderer, and the text buffer outlives the call.
        unsafe {
            SelectObject(self.device_context, self.fonts[font].cast());
            SetTextColor(self.device_context, color);
            let mut buf = wide(text);
            let flags = DT_LEFT | DT_WORDBREAK | DT_NOPREFIX;
            let mut bounds = RECT {
                left: self.device_pixels(left),
                top: self.device_pixels(top),
                right: self.device_pixels(left + width),
                bottom: self.device_pixels(top),
            };
            DrawTextW(
                self.device_context,
                buf.as_mut_ptr(),
                crate::numeric::to_i32(buf.len()),
                &raw mut bounds,
                flags | DT_CALCRECT,
            );
            let height = bounds.bottom - bounds.top;
            bounds.right = self.device_pixels(left + width);
            DrawTextW(
                self.device_context,
                buf.as_mut_ptr(),
                crate::numeric::to_i32(buf.len()),
                &raw mut bounds,
                flags,
            );
            self.unscale(height)
        }
    }
}
