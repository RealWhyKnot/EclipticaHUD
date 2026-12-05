use std::fmt::Write as _;

use super::engine::escape_html;
use super::frame::Frame;
use super::hit::Hit;
use super::layout::ASK_LINES;
use crate::update::{Badge, VERSION};

pub(super) fn write_update_prompt_html(out: &mut String, frame: &Frame) {
    let tag = match &frame.update {
        Badge::Ready(version) | Badge::Installing(version) | Badge::Failed(version) => version,
        Badge::None => return,
    };
    let next_version = tag.trim_start_matches(['v', 'V']);
    out.push_str(
        "<div class=\"prompt-overlay desktop-only\"><div class=\"prompt-card\"><div class=\"t-hero ink-text\">Update available</div><div class=\"t-body ink-danger ellipsis\" style=\"max-width:100%;\">Current version: ",
    );
    escape_html(VERSION, out);
    out.push_str(
        "</div><div class=\"t-body ink-good ellipsis\" style=\"max-width:100%;\">New version: ",
    );
    escape_html(next_version, out);
    out.push_str("</div><div class=\"prompt-actions\">");
    if matches!(frame.update, Badge::Installing(_)) {
        out.push_str(
            "<div class=\"btn btn-lg ink-dim\" style=\"flex:1;\">Downloading\u{2026}</div>",
        );
    } else {
        let now_class = frame.control(Hit::UpdateNow).class_name();
        let _ = write!(
            out,
            "<div id=\"hit-update-now\" data-hit=\"update-now\" class=\"btn btn-lg ctrl-choice-good {now_class}\" style=\"flex:1;\">Update</div>"
        );
    }
    let later_class = frame.control(Hit::UpdateLater).class_name();
    let _ = write!(
        out,
        "<div id=\"hit-update-later\" data-hit=\"update-later\" class=\"btn btn-lg {later_class}\">Later</div></div>"
    );
    if matches!(frame.update, Badge::Failed(_)) {
        out.push_str("<div class=\"t-tiny ink-danger\">Update failed</div>");
    } else if matches!(frame.update, Badge::Ready(_)) {
        let skip_class = if frame.is_hovered(Hit::UpdateSkip) {
            "ink-text"
        } else {
            "ink-dim"
        };
        let _ = write!(
            out,
            "<div id=\"hit-update-skip\" data-hit=\"update-skip\" class=\"t-tiny footer-link {skip_class}\">Skip this version</div>"
        );
    }
    out.push_str("</div></div>");
}

pub(super) fn write_usage_prompt_html(out: &mut String, frame: &Frame) {
    out.push_str(
        "<div class=\"prompt-overlay desktop-only\"><div class=\"prompt-card\"><div class=\"t-hero ink-text\">Share fight data?</div><div class=\"t-body ink-dim\">",
    );
    for (index, line) in ASK_LINES.iter().enumerate() {
        if index > 0 {
            out.push_str("<br>");
        }
        escape_html(line, out);
    }
    let yes_class = frame.control(Hit::UsageYes).class_name();
    let no_class = frame.control(Hit::UsageNo).class_name();
    let _ = write!(
        out,
        "</div><div class=\"prompt-actions\"><div id=\"hit-usage-yes\" data-hit=\"usage-yes\" class=\"btn btn-lg ctrl-choice-good {yes_class}\" style=\"flex:1;\">Share</div><div id=\"hit-usage-no\" data-hit=\"usage-no\" class=\"btn btn-lg {no_class}\">No thanks</div></div><div class=\"t-tiny ink-dim\">You can change this in settings</div></div></div>"
    );
}
