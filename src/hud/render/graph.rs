use std::fmt::Write as _;

use super::engine::escape_html;
use crate::game::run::Graph;

pub(super) const GRAPH_COLUMNS: usize = 77;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum GraphTone {
    Amber,
    Danger,
}

impl GraphTone {
    const fn class_name(self) -> &'static str {
        match self {
            Self::Amber => "tone-amber",
            Self::Danger => "tone-danger",
        }
    }
}

pub(super) fn write_empty_graph_html(
    out: &mut String,
    hit_name: &str,
    message: Option<&str>,
    is_grow: bool,
) {
    let grow_class = if is_grow { " graph-well-grow" } else { "" };
    let _ = write!(
        out,
        "<div id=\"hit-{hit_name}\" data-hit=\"{hit_name}\" class=\"graph-well{grow_class}\">"
    );
    if let Some(text) = message {
        out.push_str("<div class=\"graph-empty\">");
        escape_html(text, out);
        out.push_str("</div>");
    }
    out.push_str("</div>");
}

pub(super) fn write_graph_html(
    out: &mut String,
    hit_name: &str,
    graph: &Graph,
    tone: GraphTone,
    is_grow: bool,
) {
    let grow_class = if is_grow { " graph-well-grow" } else { "" };
    let _ = write!(
        out,
        "<div id=\"hit-{hit_name}\" data-hit=\"{hit_name}\" class=\"graph-well{grow_class}\">"
    );
    let count = graph.columns.len();
    let peak = graph.columns.iter().copied().max().unwrap_or(0);
    if count > 0 && peak > 0 {
        let tone_class = tone.class_name();
        let peak_f32 = crate::numeric::to_f32(peak);
        for &value in &graph.columns {
            out.push_str("<div class=\"graph-col\">");
            if value > 0 {
                let pct = (crate::numeric::to_f32(value) / peak_f32 * 100.0).clamp(2.5, 100.0);
                let _ = write!(
                    out,
                    "<div class=\"graph-bar {tone_class}\" style=\"height:{pct:.1}%;\"></div>"
                );
            }
            out.push_str("</div>");
        }
        let count_f32 = crate::numeric::to_f32(count);
        for &mark in &graph.marks {
            let left_pct = (crate::numeric::to_f32(mark) / count_f32 * 100.0).clamp(0.0, 100.0);
            let _ = write!(
                out,
                "<div class=\"graph-phase\" style=\"left:{left_pct:.2}%;\"></div>"
            );
        }
    }
    out.push_str("</div>");
}
