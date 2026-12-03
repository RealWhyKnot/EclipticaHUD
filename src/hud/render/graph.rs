use super::Renderer;
use super::theme::{BACKGROUND, CARD, DIM, mix};
use crate::game::run::Graph;

pub(super) const GRAPH_COLUMNS: usize = 77;

impl Renderer {
    pub(super) fn graph_well(&self, left: i32, top: i32, width: i32, height: i32) {
        self.fill_rounded(
            left - 2,
            top - 2,
            width + 4,
            height + 4,
            4,
            mix(CARD, BACKGROUND, 0.55),
        );
    }

    pub(super) fn graph(
        &self,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        graph: &Graph,
        color: u32,
    ) {
        self.graph_well(left, top, width, height);
        let count = graph.columns.len();
        let peak = graph.columns.iter().copied().max().unwrap_or(0);
        if count == 0 || peak == 0 {
            return;
        }
        let body = mix(CARD, color, 0.45);
        for (index, &value) in graph.columns.iter().enumerate() {
            let column_left =
                left + crate::numeric::to_i32(index) * width / crate::numeric::to_i32(count);
            let column_right =
                left + (crate::numeric::to_i32(index) + 1) * width / crate::numeric::to_i32(count);
            let column_width = if column_right - column_left >= 3 {
                column_right - column_left - 1
            } else {
                column_right - column_left
            };
            let column_height =
                crate::numeric::to_i32((value * crate::numeric::to_u64(height)).div_ceil(peak))
                    .min(height);
            if column_height > 0 {
                self.fill(
                    column_left,
                    top + height - column_height,
                    column_width,
                    column_height,
                    body,
                );
                self.fill(
                    column_left,
                    top + height - column_height,
                    column_width,
                    1,
                    color,
                );
            }
        }
        for &mark in &graph.marks {
            let mark_x =
                left + crate::numeric::to_i32(mark) * width / crate::numeric::to_i32(count);
            self.fill(mark_x, top, 1, height, mix(CARD, DIM, 0.6));
        }
    }
}
