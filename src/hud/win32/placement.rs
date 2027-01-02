use super::{
    GetMonitorInfoW, GetWindowRect, HWND, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL,
    MONITOR_FROM_FLAGS, MONITORINFO, MonitorFromRect, RECT, SPI_GETWORKAREA, SWP_NOACTIVATE,
    SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, SystemParametersInfoW, data_file, write_data,
};

pub(super) fn parse_position(text: &str) -> Option<(i32, i32, bool)> {
    let mut parts = text.split_whitespace();
    let left = parts.next()?.parse().ok()?;
    let top = parts.next()?.parse().ok()?;
    let is_open = parts.next().is_some_and(|value| value == "1");
    Some((left, top, is_open))
}

pub(super) fn load_position(name: &str) -> Option<(i32, i32, bool)> {
    parse_position(&std::fs::read_to_string(data_file(name)?).ok()?)
}

pub(super) fn monitor_work(bounds: &RECT) -> Option<RECT> {
    monitor_info(bounds, MONITOR_DEFAULTTONULL)
}

fn monitor_info(bounds: &RECT, flag: MONITOR_FROM_FLAGS) -> Option<RECT> {
    // SAFETY: `bounds` is a live RECT, and `info` has its size set before the call fills it.
    unsafe {
        let monitor = MonitorFromRect(bounds, flag);
        if monitor.is_null() {
            return None;
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = crate::numeric::to_u32(std::mem::size_of::<MONITORINFO>());
        (GetMonitorInfoW(monitor, &raw mut info) != 0).then_some(info.rcWork)
    }
}

pub(super) fn fit_spot(
    work: Option<RECT>,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
) -> Option<(i32, i32)> {
    let work = work?;
    let left = left.clamp(work.left, (work.right - width).max(work.left));
    let top = top.clamp(work.top, (work.bottom - height).max(work.top));
    Some((left, top))
}

pub(super) fn saved_position(name: &str, width: i32, height: i32) -> Option<(i32, i32)> {
    let (left, top, _) = load_position(name)?;
    let bounds = RECT {
        left,
        top,
        right: left.saturating_add(width),
        bottom: top.saturating_add(height),
    };
    fit_spot(monitor_work(&bounds), left, top, width, height)
}

pub(super) fn window_position(hwnd: HWND) -> Option<(i32, i32)> {
    let mut bounds = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `bounds` is a live RECT, and the call fails cleanly on a stale handle.
    (unsafe { GetWindowRect(hwnd, &raw mut bounds) } != 0).then_some((bounds.left, bounds.top))
}

pub(super) fn save_position(hwnd: HWND) {
    if let Some((left, top)) = window_position(hwnd) {
        write_data("pos.txt", &format!("{left} {top}"));
    }
}

pub(super) fn save_log_position(hwnd: HWND, is_open: bool) {
    if let Some((left, top)) = window_position(hwnd) {
        write_data("logpos.txt", &format!("{left} {top} {}", u8::from(is_open)));
    }
}

pub(super) fn save_party_position(hwnd: HWND, is_open: bool) {
    if let Some((left, top)) = window_position(hwnd) {
        write_data(
            "partypos.txt",
            &format!("{left} {top} {}", u8::from(is_open)),
        );
    }
}

pub(super) fn work_area() -> RECT {
    let mut work = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    // SAFETY: `work` is a live RECT, which is what SPI_GETWORKAREA writes.
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            (&raw mut work).cast::<core::ffi::c_void>(),
            0,
        );
    }
    work
}

pub(super) fn default_position(width: i32, height: i32) -> (i32, i32) {
    let work = work_area();
    (work.right - width - 24, work.bottom - height - 24)
}

pub(super) fn work_of(hwnd: HWND) -> RECT {
    bounds_of(hwnd)
        .and_then(|bounds| monitor_info(&bounds, MONITOR_DEFAULTTONEAREST))
        .unwrap_or_else(work_area)
}

pub(super) fn keep_on_screen(hwnd: HWND) {
    let Some(bounds) = bounds_of(hwnd) else {
        return;
    };
    let spot = fit_spot(
        Some(work_of(hwnd)),
        bounds.left,
        bounds.top,
        bounds.right - bounds.left,
        bounds.bottom - bounds.top,
    );
    if let Some((left, top)) = spot.filter(|&candidate| candidate != (bounds.left, bounds.top)) {
        // SAFETY: the call takes no pointers and fails cleanly on a stale handle.
        unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                left,
                top,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
}

pub(super) fn default_log_position(main: HWND, width: i32, height: i32) -> (i32, i32) {
    let work = work_of(main);
    let (main_x, main_y) = window_position(main).unwrap_or((work.right, work.bottom));
    let mut main_bounds = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `main_bounds` is a live RECT, and the call fails cleanly on a stale handle.
    unsafe { GetWindowRect(main, &raw mut main_bounds) };
    let left = if main_x - width - 12 >= work.left {
        main_x - width - 12
    } else {
        main_bounds.right + 12
    };
    fit_spot(Some(work), left, main_y, width, height).unwrap_or((left, main_y))
}

fn bounds_of(hwnd: HWND) -> Option<RECT> {
    let mut bounds = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: `bounds` is a live RECT, and the call fails cleanly on a stale handle.
    (unsafe { GetWindowRect(hwnd, &raw mut bounds) } != 0).then_some(bounds)
}

pub(super) fn default_party_position(
    main: HWND,
    log: Option<HWND>,
    width: i32,
    height: i32,
) -> (i32, i32) {
    let Some(main_bounds) = bounds_of(main) else {
        return default_position(width, height);
    };
    let left = log
        .and_then(bounds_of)
        .map_or(main_bounds.left, |log_bounds| {
            log_bounds.left.min(main_bounds.left)
        });
    party_spot(&work_of(main), &main_bounds, left, width, height)
}

pub(super) fn party_spot(
    work: &RECT,
    main: &RECT,
    left: i32,
    width: i32,
    height: i32,
) -> (i32, i32) {
    let spot_x = if left - width - 12 >= work.left {
        left - width - 12
    } else {
        main.right + 12
    };
    let spot_x = spot_x.clamp(work.left, (work.right - width).max(work.left));
    let spot_y = (main.bottom - height).clamp(work.top, (work.bottom - height).max(work.top));
    (spot_x, spot_y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_parse() {
        assert_eq!(parse_position("10 20"), Some((10, 20, false)));
        assert_eq!(parse_position("10 20 1"), Some((10, 20, true)));
        assert_eq!(parse_position("10 20 0\n"), Some((10, 20, false)));
        assert_eq!(parse_position("-5 7 1"), Some((-5, 7, true)));
        assert_eq!(parse_position("x"), None);
        assert_eq!(parse_position(""), None);
    }

    #[test]
    fn saved_spot_on_a_missing_monitor_is_dropped() {
        let far = RECT {
            left: 1_000_000,
            top: 1_000_000,
            right: 1_000_360,
            bottom: 1_000_392,
        };
        assert!(monitor_work(&far).is_none());
        assert_eq!(fit_spot(None, 2686, 56, 360, 392), None);
    }

    #[test]
    fn saved_spot_is_pulled_onto_its_monitor() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        assert_eq!(fit_spot(Some(work), 1043, 203, 360, 640), Some((1043, 203)));
        assert_eq!(fit_spot(Some(work), 1800, 56, 360, 392), Some((1560, 56)));
        assert_eq!(fit_spot(Some(work), -200, 900, 360, 392), Some((0, 648)));
        assert_eq!(fit_spot(Some(work), 50, 50, 2400, 1200), Some((0, 0)));
        let left = RECT {
            left: -3440,
            top: 0,
            right: 0,
            bottom: 1400,
        };
        assert_eq!(
            fit_spot(Some(left), -100, 1300, 360, 392),
            Some((-360, 1008))
        );
    }

    #[test]
    fn party_window_goes_left_of_the_leftmost_window() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let main = RECT {
            left: 1536,
            top: 376,
            right: 1896,
            bottom: 1016,
        };
        assert_eq!(party_spot(&work, &main, main.left, 360, 392), (1164, 624));
        assert_eq!(party_spot(&work, &main, 1104, 360, 392), (732, 624));
        assert_eq!(party_spot(&work, &main, 300, 360, 392), (1560, 624));
        let short = RECT {
            left: 1536,
            top: 0,
            right: 1896,
            bottom: 200,
        };
        assert_eq!(party_spot(&work, &short, short.left, 360, 392), (1164, 0));
    }
}
