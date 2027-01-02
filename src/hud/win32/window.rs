use super::{
    App, AtomicBool, CreateWindowExW, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute, GWLP_USERDATA,
    GetDpiForWindow, GetModuleHandleW, GetWindowLongPtrW, HTCAPTION, HWND, HWND_NOTOPMOST,
    HWND_TOPMOST, InvalidateRect, IsWindowVisible, LPARAM, LWA_ALPHA, MAX_SCALE, MINMAXINFO,
    Ordering, RECT, ReleaseCapture, SW_HIDE, SW_SHOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SendMessageW, SetLayeredWindowAttributes, SetWindowPos, ShowWindow, SizeBounds,
    TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, WM_NCLBUTTONDOWN, WPARAM, WS_EX_LAYERED,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, default_log_position, default_party_position,
    fit_scale, keep_on_screen, resize, save_log_position, save_party_position, saved_position,
    wide, work_of,
};
use crate::hud::flags::Flag;
use std::cell::RefCell;

pub(super) unsafe fn with_app<Out>(
    hwnd: HWND,
    action: impl FnOnce(&mut App) -> Out,
) -> Option<Out> {
    // SAFETY: the caller passes a window whose user data is null or the RefCell<App> that `run` keeps alive on this thread.
    unsafe {
        let pointer = std::ptr::with_exposed_provenance::<RefCell<App>>(
            GetWindowLongPtrW(hwnd, GWLP_USERDATA).cast_unsigned(),
        );
        let cell = pointer.as_ref()?;
        let mut guard = cell.try_borrow_mut().ok()?;
        Some(action(&mut guard))
    }
}

unsafe fn app_cell_ptr(hwnd: HWND) -> *const core::ffi::c_void {
    // SAFETY: the caller passes a live window of this thread.
    unsafe {
        std::ptr::with_exposed_provenance::<core::ffi::c_void>(
            GetWindowLongPtrW(hwnd, GWLP_USERDATA).cast_unsigned(),
        )
    }
}

pub(super) unsafe fn repaint(app: &mut App, hwnd: HWND) {
    // SAFETY: the caller passes a live window of this thread.
    unsafe {
        app.render();
        InvalidateRect(hwnd, std::ptr::null(), 0);
    }
}

pub(super) unsafe fn repaint_log(app: &mut App) {
    // SAFETY: the stored handle is null or a live window of this thread.
    unsafe {
        if !app.log.hwnd.is_null() {
            app.render_log();
            InvalidateRect(app.log.hwnd, std::ptr::null(), 0);
        }
    }
}

pub(super) unsafe fn repaint_party(app: &mut App) {
    // SAFETY: the stored handle is null or a live window of this thread.
    unsafe {
        if !app.party_window.hwnd.is_null() {
            app.render_party();
            InvalidateRect(app.party_window.hwnd, std::ptr::null(), 0);
        }
    }
}

pub(super) unsafe fn drag_window(hwnd: HWND) {
    // SAFETY: the caller passes a live window of this thread.
    unsafe {
        ReleaseCapture();
        SendMessageW(
            hwnd,
            WM_NCLBUTTONDOWN,
            crate::numeric::to_usize(HTCAPTION),
            0,
        );
    }
}

pub(super) fn point(lparam: LPARAM) -> (i32, i32) {
    (
        i32::from(crate::numeric::to_u16(lparam & 0xffff).cast_signed()),
        i32::from(crate::numeric::to_u16((lparam >> 16) & 0xffff).cast_signed()),
    )
}

pub(super) fn size_from_lparam(lparam: LPARAM) -> (i32, i32) {
    (
        i32::from(crate::numeric::to_u16(lparam & 0xffff)),
        i32::from(crate::numeric::to_u16((lparam >> 16) & 0xffff)),
    )
}

pub(super) unsafe fn apply_min_max_info(
    hwnd: HWND,
    lparam: LPARAM,
    bounds: SizeBounds,
    dpi: u32,
    scale: f32,
) {
    // SAFETY: for WM_GETMINMAXINFO Windows passes `lparam` as a writable MINMAXINFO pointer for the duration of the message.
    unsafe {
        let info =
            &mut *std::ptr::with_exposed_provenance_mut::<MINMAXINFO>(lparam.cast_unsigned());
        let work = work_of(hwnd);
        let ((min_width, min_height), (max_width, max_height)) = resize::physical_bounds(
            bounds,
            dpi,
            scale,
            (work.right - work.left, work.bottom - work.top),
        );
        info.ptMinTrackSize.x = min_width;
        info.ptMinTrackSize.y = min_height;
        info.ptMaxTrackSize.x = max_width;
        info.ptMaxTrackSize.y = max_height;
    }
}

pub(super) unsafe fn track_leave(hwnd: HWND, is_tracking: &mut bool) {
    // SAFETY: the caller passes a live window of this thread, and `track` has its size set.
    unsafe {
        if *is_tracking {
            return;
        }
        let mut track = TRACKMOUSEEVENT {
            cbSize: crate::numeric::to_u32(std::mem::size_of::<TRACKMOUSEEVENT>()),
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };
        if TrackMouseEvent(&raw mut track) != 0 {
            *is_tracking = true;
        }
    }
}

pub(super) unsafe fn apply_alpha(app: &App, main: HWND) {
    // SAFETY: the caller passes a live layered window of this thread.
    unsafe {
        SetLayeredWindowAttributes(main, 0, app.alpha_byte(), LWA_ALPHA);
    }
}

pub(super) static MOVING: AtomicBool = AtomicBool::new(false);

fn window_sizes(app: &App, main: HWND) -> [(HWND, i32, i32); 3] {
    [
        (main, app.renderer.width, app.renderer.height),
        (
            app.log.hwnd,
            app.log.renderer.width,
            app.log.renderer.height,
        ),
        (
            app.party_window.hwnd,
            app.party_window.renderer.width,
            app.party_window.renderer.height,
        ),
    ]
}

pub(super) unsafe fn apply_size(main: HWND) {
    // SAFETY: the caller passes the main window, and the other handles are null or live windows of this thread.
    unsafe {
        let Some(targets) = with_app(main, |app| window_sizes(app, main)) else {
            return;
        };
        for (hwnd, width, height) in targets {
            if hwnd.is_null() {
                continue;
            }
            let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, width, height, flags);
            keep_on_screen(hwnd);
        }
        with_app(main, |app| {
            repaint(app, main);
            repaint_log(app);
            repaint_party(app);
        });
    }
}

pub(super) unsafe fn keep_all_on_screen(main: HWND) {
    // SAFETY: the caller passes the main window, and the other handles are null or live windows of this thread.
    let Some(handles) =
        (unsafe { with_app(main, |app| [main, app.log.hwnd, app.party_window.hwnd]) })
    else {
        return;
    };
    for hwnd in handles {
        if !hwnd.is_null() {
            keep_on_screen(hwnd);
        }
    }
}

fn scale_limit(app: &App, main: HWND) -> f32 {
    [
        (main, true, app.dpi, app.main_size),
        (app.log.hwnd, app.log.is_visible, app.log.dpi, app.log.size),
        (
            app.party_window.hwnd,
            app.party_window.is_visible,
            app.party_window.dpi,
            app.party_window.size,
        ),
    ]
    .into_iter()
    .filter(|&(hwnd, shown, _, _)| shown && !hwnd.is_null())
    .map(|(hwnd, _, dpi, size)| {
        let work = work_of(hwnd);
        fit_scale(dpi, size, (work.right - work.left, work.bottom - work.top))
    })
    .fold(MAX_SCALE, f32::min)
}

pub(super) unsafe fn fit_windows(main: HWND) {
    // SAFETY: the caller passes the main window, and the other handles are null or live windows of this thread.
    unsafe {
        let needs_apply = with_app(main, |app| {
            let (log, party) = (app.log.hwnd, app.party_window.hwnd);
            let mut has_changed = false;
            for (hwnd, dpi) in [
                (main, &mut app.dpi),
                (log, &mut app.log.dpi),
                (party, &mut app.party_window.dpi),
            ] {
                let now = if hwnd.is_null() {
                    0
                } else {
                    GetDpiForWindow(hwnd)
                };
                if now != 0 && now != *dpi {
                    *dpi = now;
                    has_changed = true;
                }
            }
            let resized = app.set_scale_limit(scale_limit(app, main));
            if has_changed && !resized {
                app.rescale();
            }
            has_changed || resized
        })
        .unwrap_or(false);
        if needs_apply {
            apply_size(main);
        }
    }
}

pub(super) unsafe fn dpi_changed(main: HWND, hwnd: HWND, wparam: WPARAM, lparam: LPARAM) {
    // SAFETY: for WM_DPICHANGED the system passes `lparam` as a pointer to a RECT that lives for the message.
    unsafe {
        let dpi = crate::numeric::to_u32(wparam & 0xffff);
        let suggested = *std::ptr::with_exposed_provenance::<RECT>(lparam.cast_unsigned());
        let size = with_app(main, |app| {
            if hwnd == main {
                app.dpi = dpi;
            } else if hwnd == app.log.hwnd {
                app.log.dpi = dpi;
            } else if hwnd == app.party_window.hwnd {
                app.party_window.dpi = dpi;
            }
            app.rescale();
            window_sizes(app, main)
                .into_iter()
                .find(|&(handle, _, _)| handle == hwnd)
                .map(|(_, width, height)| (width, height))
        })
        .flatten();
        if let Some((width, height)) = size {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                suggested.left,
                suggested.top,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        if !MOVING.load(Ordering::Relaxed) {
            fit_windows(main);
        }
        with_app(main, |app| {
            repaint(app, main);
            repaint_log(app);
            repaint_party(app);
        });
    }
}

pub(super) unsafe fn sync_topmost(main: HWND) {
    // SAFETY: the caller passes the main window, whose user data is null or the live App.
    unsafe {
        let Some((is_topmost, log_hwnd, party_hwnd)) = with_app(main, |app| {
            (
                app.flags.has(Flag::Topmost),
                app.log.hwnd,
                app.party_window.hwnd,
            )
        }) else {
            return;
        };
        let after = if is_topmost {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        SetWindowPos(main, after, 0, 0, 0, 0, flags);
        for hwnd in [log_hwnd, party_hwnd] {
            if !hwnd.is_null() {
                SetWindowPos(hwnd, after, 0, 0, 0, 0, flags);
            }
        }
    }
}

pub(super) unsafe fn apply_dwm(hwnd: HWND) {
    // SAFETY: the caller passes a live window, and each attribute pointer and size describe a live i32.
    unsafe {
        let dark: i32 = 1;
        DwmSetWindowAttribute(
            hwnd,
            crate::numeric::to_u32(DWMWA_USE_IMMERSIVE_DARK_MODE),
            (&raw const dark).cast::<core::ffi::c_void>(),
            4,
        );
        let round: i32 = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            crate::numeric::to_u32(DWMWA_WINDOW_CORNER_PREFERENCE),
            (&raw const round).cast::<core::ffi::c_void>(),
            4,
        );
    }
}

pub(super) unsafe fn create_log_window(main: HWND) {
    // SAFETY: the caller passes the main window, whose user data is null or the live App.
    unsafe {
        let app_ptr = app_cell_ptr(main);
        if app_ptr.is_null() {
            return;
        }
        let Some((width, height)) = with_app(main, |app| {
            (app.log.renderer.width, app.log.renderer.height)
        }) else {
            return;
        };
        let (left, top) = saved_position("logpos.txt", width, height)
            .unwrap_or_else(|| default_log_position(main, width, height));
        let module = GetModuleHandleW(std::ptr::null());
        let class_name = wide("EclipticaHUDLog");
        let title = wide("Ecliptica HUD log");
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            left,
            top,
            width,
            height,
            main,
            std::ptr::null_mut(),
            module,
            app_ptr,
        );
        if hwnd.is_null() {
            return;
        }
        apply_dwm(hwnd);
        SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
        with_app(main, |app| {
            app.log.hwnd = hwnd;
        });
    }
}

pub(super) unsafe fn sync_log(main: HWND) {
    // SAFETY: the caller passes the main window, whose user data is null or the live App.
    unsafe {
        let Some((should_show, needs_create)) =
            with_app(main, |app| (app.log.is_visible, app.log.hwnd.is_null()))
        else {
            return;
        };
        if should_show && needs_create {
            create_log_window(main);
            sync_topmost(main);
        }
        let Some(hwnd) = with_app(main, |app| app.log.hwnd) else {
            return;
        };
        if hwnd.is_null() {
            return;
        }
        let is_shown = IsWindowVisible(hwnd) != 0;
        if should_show != is_shown {
            fit_windows(main);
        }
        if should_show && !is_shown {
            let alpha = with_app(main, |app| {
                app.render_log();
                app.log.alpha_shown = app.log.alpha;
                app.log.alpha
            });
            if let Some(alpha) = alpha {
                SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
            }
            ShowWindow(hwnd, SW_SHOW);
            save_log_position(hwnd, true);
        } else if !should_show && is_shown {
            ShowWindow(hwnd, SW_HIDE);
            save_log_position(hwnd, false);
        }
    }
}

pub(super) unsafe fn create_party_window(main: HWND) {
    // SAFETY: the caller passes the main window, whose user data is null or the live App.
    unsafe {
        let app_ptr = app_cell_ptr(main);
        if app_ptr.is_null() {
            return;
        }
        let Some((width, height, log)) = with_app(main, |app| {
            (
                app.party_window.renderer.width,
                app.party_window.renderer.height,
                (!app.log.hwnd.is_null() && app.log.is_visible).then_some(app.log.hwnd),
            )
        }) else {
            return;
        };
        let (left, top) = saved_position("partypos.txt", width, height)
            .unwrap_or_else(|| default_party_position(main, log, width, height));
        let module = GetModuleHandleW(std::ptr::null());
        let class_name = wide("EclipticaHUDParty");
        let title = wide("Ecliptica HUD shared damage");
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            left,
            top,
            width,
            height,
            main,
            std::ptr::null_mut(),
            module,
            app_ptr,
        );
        if hwnd.is_null() {
            return;
        }
        apply_dwm(hwnd);
        SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA);
        with_app(main, |app| {
            app.party_window.hwnd = hwnd;
        });
    }
}

pub(super) unsafe fn sync_party(main: HWND) {
    // SAFETY: the caller passes the main window, whose user data is null or the live App.
    unsafe {
        let Some((should_show, needs_create)) = with_app(main, |app| {
            (app.party_window.is_visible, app.party_window.hwnd.is_null())
        }) else {
            return;
        };
        if should_show && needs_create {
            create_party_window(main);
            sync_topmost(main);
        }
        let Some(hwnd) = with_app(main, |app| app.party_window.hwnd) else {
            return;
        };
        if hwnd.is_null() {
            return;
        }
        let is_shown = IsWindowVisible(hwnd) != 0;
        if should_show != is_shown {
            fit_windows(main);
        }
        if should_show && !is_shown {
            let alpha = with_app(main, |app| {
                app.render_party();
                app.party_window.alpha_shown = app.party_window.alpha;
                app.party_window.alpha
            });
            if let Some(alpha) = alpha {
                SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
            }
            ShowWindow(hwnd, SW_SHOW);
            save_party_position(hwnd, true);
        } else if !should_show && is_shown {
            ShowWindow(hwnd, SW_HIDE);
            save_party_position(hwnd, false);
        }
    }
}
