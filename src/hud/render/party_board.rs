use super::Renderer;
use super::format::{compact, group_digits};
use super::layout::{
    PARTY_BAR, PARTY_CARD2, PARTY_DAMAGE, PARTY_NAME, PARTY_RANK, PARTY_ROW_HEIGHT, PARTY_ROW_TOP,
    PARTY_TAKEN,
};
use super::party_panel::dead_look;
use super::theme::{
    ACCENT, AMBER, BACKGROUND, CARD, CARD_HIGHLIGHT, DANGER, DIM, EDGE, FONT_BODY, FONT_LABEL,
    FONT_TINY, TEXT, mix,
};
use crate::game::state::Life;
use crate::relay::party::PartyRow;
use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_LEFT, DT_RIGHT, DT_VCENTER};

#[derive(Clone, Copy)]
pub(super) struct BoardLook {
    pub(super) leader: u64,
    pub(super) is_full: bool,
    pub(super) is_full_taken: bool,
    pub(super) is_stale: bool,
}

impl Renderer {
    pub(super) fn party_board_row(
        &self,
        row: &PartyRow,
        slot: usize,
        index: usize,
        look: &BoardLook,
    ) {
        let (card_x, _, card_width, _) = PARTY_CARD2;
        let vertical_center = DT_VCENTER;
        let (damage_x, damage_width) = PARTY_DAMAGE;
        let (taken_x, taken_width) = PARTY_TAKEN;
        let height = PARTY_ROW_HEIGHT;
        let BoardLook {
            leader,
            is_full,
            is_full_taken,
            is_stale,
        } = *look;
        let row_y = PARTY_ROW_TOP + crate::numeric::to_i32(slot) * height;
        let base = if row.is_local_player {
            CARD_HIGHLIGHT
        } else {
            CARD
        };
        let dead = dead_look(Life::from_wire(row.life));
        if let Some((tone, _)) = dead {
            self.fill_rounded(
                card_x + 6,
                row_y,
                card_width - 12,
                height,
                5,
                mix(base, tone, 0.22),
            );
        } else if row.is_local_player {
            self.fill_rounded(
                card_x + 6,
                row_y,
                card_width - 12,
                height,
                5,
                CARD_HIGHLIGHT,
            );
        }
        let ink = if is_stale && !row.is_local_player {
            DIM
        } else {
            TEXT
        };
        let name_ink = if row.is_local_player { ACCENT } else { ink };
        let rank = (index + 1).to_string();
        let (rank_x, rank_width) = PARTY_RANK;
        self.text_in_bounds(
            (rank_x, row_y, rank_width, height),
            FONT_TINY,
            DIM,
            DT_RIGHT | vertical_center,
            &rank,
        );
        self.party_row_name(row, dead, base, name_ink, row_y);
        let fraction = crate::numeric::to_f32(row.damage) / crate::numeric::to_f32(leader);
        let bar = match (row.is_local_player, is_stale) {
            (true, _) => ACCENT,
            (false, false) => EDGE,
            (false, true) => mix(EDGE, CARD, 0.5),
        };
        let (bar_x, bar_width) = PARTY_BAR;
        self.bar_on(
            (bar_x, row_y + height / 2 - 2, bar_width, 4),
            fraction,
            bar,
            BACKGROUND,
        );
        let number = if is_full {
            group_digits(row.damage)
        } else {
            compact(row.damage)
        };
        self.text_in_bounds(
            (damage_x, row_y, damage_width, height),
            FONT_BODY,
            ink,
            DT_RIGHT | vertical_center,
            &number,
        );
        let taken = if is_full_taken {
            group_digits(row.taken)
        } else {
            compact(row.taken)
        };
        let taken_ink = if is_stale && !row.is_local_player {
            DIM
        } else {
            mix(TEXT, DANGER, 0.6)
        };
        self.text_in_bounds(
            (taken_x, row_y, taken_width, height),
            FONT_BODY,
            taken_ink,
            DT_RIGHT | vertical_center,
            &taken,
        );
    }

    fn party_row_name(
        &self,
        row: &PartyRow,
        dead: Option<(u32, &str)>,
        base: u32,
        name_ink: u32,
        row_y: i32,
    ) {
        let height = PARTY_ROW_HEIGHT;
        let vertical_center = DT_VCENTER;
        let (name_x, name_width) = PARTY_NAME;
        match dead {
            Some((tone, _)) => {
                let tag_width = self.unscale(self.text_width(FONT_LABEL, "DEAD")) + 12;
                if tone == DANGER {
                    self.fill_rounded(
                        name_x,
                        row_y + 4,
                        tag_width,
                        height - 8,
                        4,
                        mix(base, DANGER, 0.7),
                    );
                    self.text_in_bounds(
                        (name_x, row_y, tag_width, height),
                        FONT_LABEL,
                        TEXT,
                        DT_CENTER | vertical_center,
                        "DEAD",
                    );
                } else {
                    self.outline(name_x, row_y + 4, tag_width, height - 8, 4, AMBER);
                    self.text_in_bounds(
                        (name_x, row_y, tag_width, height),
                        FONT_LABEL,
                        AMBER,
                        DT_CENTER | vertical_center,
                        "DEAD",
                    );
                }
                let label_x = name_x + tag_width + 6;
                self.text_in_bounds(
                    (label_x, row_y, name_width - tag_width - 6, height),
                    FONT_BODY,
                    name_ink,
                    DT_LEFT | vertical_center,
                    &row.name,
                );
            }
            None => {
                self.text_in_bounds(
                    (name_x, row_y, name_width, height),
                    FONT_BODY,
                    name_ink,
                    DT_LEFT | vertical_center,
                    &row.name,
                );
            }
        }
    }
}
