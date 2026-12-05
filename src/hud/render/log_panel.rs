use super::Control;
use super::css_hex;
use super::engine::escape_html;
use super::frame::LogView;
use super::hit::LogHit;
use super::icons::ICON_CLOSE;
use super::theme::{DIM, EDGE, mix};
use crate::game::event::format_clock;
use crate::game::names::boss_name;
use crate::game::run::base_name;
use crate::game::source::{describe_source, is_generic_attacker};
use crate::hud::timeline::{self, Filter, Row};
use std::fmt::Write as _;

struct EventRow<'text> {
    mark_var: &'static str,
    timestamp: u64,
    tag_class: &'static str,
    tag_text: &'text str,
    who_class: &'static str,
    who_text: &'text str,
    what_text: Option<&'text str>,
}

const LOG_FILTER_TABS: [(Filter, &str); 3] = [
    (Filter::All, "All"),
    (Filter::Damage, "Damage"),
    (Filter::Targets, "Targets"),
];

pub(super) fn render_log_html(
    source: Option<timeline::Source<'_>>,
    view: &LogView,
    _logical_width: i32,
    logical_height: i32,
) -> String {
    let rows = timeline::timeline(source, view.filter);
    let event_count = rows
        .iter()
        .filter(|row| !matches!(row, Row::Fight(_)))
        .count();
    let count_label = match event_count {
        0 => "nothing yet".to_string(),
        1 => "1 event".to_string(),
        events => format!("{events} events"),
    };

    let mut out = String::with_capacity(4096);
    out.push_str("<div class=\"hud-shell\">");
    append_log_titlebar(&mut out, view, &count_label);

    let body_height = (logical_height - 56).max(120);
    if rows.is_empty() {
        out.push_str(
            "<div class=\"log-main\" style=\"padding-top:8px;\"><div class=\"log-viewport\" style=\"display:flex;align-items:center;justify-content:center;\"><div class=\"t-body ink-dim\">nothing logged yet</div></div></div>",
        );
    } else {
        append_log_body(&mut out, &rows, view, body_height);
    }
    out.push_str(
        "<div class=\"resize-grip desktop-only\" aria-hidden=\"true\"><svg viewBox=\"0 0 10 10\" width=\"10\" height=\"10\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.2\" stroke-linecap=\"round\"><path d=\"M9 4L4 9M9 7.5L7.5 9\"/></svg></div></div>",
    );
    out
}

fn append_log_titlebar(out: &mut String, view: &LogView, count_label: &str) {
    out.push_str("<div class=\"log-titlebar\"><div class=\"log-title-group\">");
    out.push_str(
        "<div id=\"hit-log-title\" data-hit=\"log-title\" class=\"titlebar-title\">EVENT LOG</div>",
    );
    let _ = write!(
        out,
        "<div id=\"hit-log-count\" data-hit=\"log-count\" class=\"t-tiny ink-dim ellipsis num\">{count_label}</div></div><div class=\"log-tabs\">"
    );
    for (filter, label) in LOG_FILTER_TABS {
        let hit = LogHit::Tab(filter);
        let attr = hit.attr_name();
        let control_class = Control::rest(view.hover == Some(hit))
            .lit(view.filter == filter)
            .class_name();
        let _ = write!(
            out,
            "<div id=\"hit-{attr}\" data-hit=\"{attr}\" class=\"btn btn-md {control_class}\">{label}</div>"
        );
    }
    let close_class = Control::rest(view.hover == Some(LogHit::Close)).class_name();
    let _ = write!(
        out,
        "<div id=\"hit-log-close\" data-hit=\"log-close\" class=\"btn btn-icon {close_class}\" style=\"margin-left:4px;\" aria-label=\"Close event log\">{ICON_CLOSE}</div></div></div>"
    );
}

fn append_log_body(out: &mut String, rows: &[Row<'_>], view: &LogView, body_height: i32) {
    let row_height = timeline::ROW_HEIGHT;
    let first_visible = crate::numeric::to_usize(
        (view.scroll / crate::numeric::to_f32(row_height))
            .floor()
            .max(0.0),
    );
    let start = first_visible.saturating_sub(2).min(rows.len());
    let visible_count = crate::numeric::to_usize((body_height / row_height).max(1)) + 2;
    let end = (first_visible + visible_count + 2).min(rows.len());
    let offset_y = crate::numeric::to_f32(crate::numeric::to_i32(start) * row_height) - view.scroll
        + view.slide;

    let _ = write!(
        out,
        "<div class=\"log-main\" style=\"padding-top:8px;\"><div class=\"log-viewport\"><div class=\"log-rows\" style=\"position:absolute;left:0;right:0;top:{offset_y:.1}px;\">"
    );
    for row in rows.get(start..end).unwrap_or_default() {
        append_log_row(out, row);
    }
    out.push_str("</div></div>");

    let thumb = view
        .thumb
        .or_else(|| timeline::thumb(rows.len(), body_height, view.scroll));
    if let Some((thumb_y, thumb_height)) = thumb {
        let is_lit = view.is_dragging || view.hover == Some(LogHit::Thumb);
        out.push_str("<div id=\"hit-log-track\" data-hit=\"log-track\" class=\"log-scrollbar\">");
        if is_lit {
            let _ = write!(
                out,
                "<div id=\"hit-log-thumb\" data-hit=\"log-thumb\" class=\"log-thumb active\" style=\"top:{thumb_y}px;height:{thumb_height}px;\"></div>"
            );
        } else {
            let thumb_color = css_hex(mix(EDGE, DIM, view.thumb_progress));
            let _ = write!(
                out,
                "<div id=\"hit-log-thumb\" data-hit=\"log-thumb\" class=\"log-thumb\" style=\"top:{thumb_y}px;height:{thumb_height}px;background:{thumb_color};\"></div>"
            );
        }
        out.push_str("</div>");
    }
    out.push_str("</div>");
}

fn append_log_row(out: &mut String, row: &Row<'_>) {
    match row {
        Row::Fight(fight) => {
            let name = boss_name(base_name(&fight.name));
            let clock = format_clock(fight.start_timestamp);
            let short_clock = clock.get(..5).unwrap_or(&clock);
            out.push_str("<div class=\"log-fight-sep\"><span class=\"log-fight-sep-label\">");
            escape_html(&name, out);
            let _ = write!(
                out,
                "  {short_clock}</span><span class=\"log-fight-sep-line\"></span></div>"
            );
        }
        Row::Hit(hit) => {
            let (who, attack) = describe_source(&hit.source);
            let who_class = if is_generic_attacker(&who) {
                "ink-dim"
            } else {
                "ink-text"
            };
            let amount = hit.amount.to_string();
            append_event_row(
                out,
                &EventRow {
                    mark_var: "--danger",
                    timestamp: hit.timestamp,
                    tag_class: "t-body ink-danger",
                    tag_text: &amount,
                    who_class,
                    who_text: &who,
                    what_text: Some(&attack),
                },
            );
        }
        Row::Target(target) => {
            let boss = boss_name(base_name(&target.boss));
            append_event_row(
                out,
                &EventRow {
                    mark_var: "--accent",
                    timestamp: target.timestamp,
                    tag_class: "t-tiny ink-accent",
                    tag_text: "aggro",
                    who_class: "ink-text",
                    who_text: &target.player,
                    what_text: Some(&boss),
                },
            );
        }
        Row::Death { timestamp, .. } => append_event_row(
            out,
            &EventRow {
                mark_var: "--danger",
                timestamp: *timestamp,
                tag_class: "t-tiny ink-danger",
                tag_text: "death",
                who_class: "ink-danger",
                who_text: "you died",
                what_text: None,
            },
        ),
    }
}

fn append_event_row(out: &mut String, row: &EventRow<'_>) {
    let clock = format_clock(row.timestamp);
    let _ = write!(
        out,
        "<div class=\"log-row\"><span class=\"log-mark\" style=\"background:var({});\"></span><span class=\"log-time\">{clock}</span><span class=\"log-tag {}\">",
        row.mark_var, row.tag_class
    );
    escape_html(row.tag_text, out);
    let _ = write!(out, "</span><span class=\"log-who {}\">", row.who_class);
    escape_html(row.who_text, out);
    out.push_str("</span>");
    if let Some(what) = row.what_text {
        out.push_str("<span class=\"log-what\">");
        escape_html(what, out);
        out.push_str("</span>");
    }
    out.push_str("</div>");
}
