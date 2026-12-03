use crate::game::event::format_clock;

pub(super) fn format_animated(value: f32) -> String {
    crate::numeric::to_u64(value.max(0.0).round()).to_string()
}

pub(super) fn format_ago(now: u64, timestamp: u64) -> String {
    let elapsed = now.saturating_sub(timestamp);
    if elapsed < 60 {
        format!("{elapsed}s ago")
    } else {
        format_clock(timestamp)
    }
}

pub(super) fn format_count(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

pub(super) fn format_run_deaths(deaths: u32) -> String {
    format!("{deaths} run death{}", if deaths == 1 { "" } else { "s" })
}

pub(super) fn format_duration(secs: u64) -> String {
    if secs >= 60 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
    }
}

pub(super) fn group_digits(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

pub(super) const UNITS: [&str; 6] = ["K", "M", "B", "T", "Qa", "Qi"];

pub(super) fn compact(value: u64) -> String {
    if value < 1000 {
        return value.to_string();
    }
    let mut drop = value.ilog10() - 2;
    let divisor = 10u128.pow(drop);
    let mut scaled = (u128::from(value) + divisor / 2) / divisor;
    if scaled >= 1000 {
        scaled /= 10;
        drop += 1;
    }
    let group = drop.div_ceil(3);
    let digits = scaled.to_string();
    let (whole, fraction) = digits.split_at(crate::numeric::to_usize(drop + 3 - 3 * group));
    let dot = if fraction.is_empty() { "" } else { "." };
    format!(
        "{whole}{dot}{fraction}{}",
        UNITS[crate::numeric::to_usize(group) - 1]
    )
}
