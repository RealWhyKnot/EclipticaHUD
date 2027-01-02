use super::{
    App, BeginPaint, CREATESTRUCTW, DefWindowProcW, EndPaint, GW_OWNER, GWLP_USERDATA,
    GetCursorPos, GetWindow, HTCAPTION, HTCLIENT, HWND, IDC_ARROW, IDC_HAND, IDC_SIZENS,
    LOG_SIZE_BOUNDS, LPARAM, LRESULT, LoadCursorW, LogHit, MOVING, Ordering, PAINTSTRUCT, POINT,
    PostMessageW, ReleaseCapture, ScreenToClient, SetCapture, SetCursor, SetTimer,
    SetWindowLongPtrW, TIMER_ID, VK_ESCAPE, WM_CAPTURECHANGED, WM_CLOSE, WM_DESTROY, WM_DPICHANGED,
    WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSELEAVE, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCREATE, WM_NCHITTEST, WM_NCMOUSEMOVE,
    WM_PAINT, WM_SETCURSOR, WM_SIZE, WPARAM, apply_min_max_info, dpi_changed, drag_window,
    fit_windows, point, repaint_log, resize, save_log_position, save_log_size, size_from_lparam,
    sync_log, track_leave, with_app,
};

unsafe fn log_resize_hit(hwnd: HWND, lparam: LPARAM) -> LRESULT {
    // SAFETY: `log_wndproc` passes on the live window handle, and the user data is null or the App that `run` keeps alive.
    unsafe {
        let (cursor_x, cursor_y) = point(lparam);
        let mut cursor = POINT {
            x: cursor_x,
            y: cursor_y,
        };
        ScreenToClient(hwnd, &raw mut cursor);
        with_app(hwnd, |app| {
            let width = app.log.renderer.width;
            let height = app.log.renderer.height;
            if let Some(edge) =
                resize::edge_hit_test(cursor.x, cursor.y, width, height, resize::OUTER_RIM_PX)
            {
                return crate::numeric::to_isize(edge);
            }
            let thumb = app.log_thumb();
            let hit = app.log.renderer.log_hit_test(cursor.x, cursor.y, thumb);
            if hit.is_some_and(LogHit::is_clickable) {
                return crate::numeric::to_isize(HTCLIENT);
            }
            let border = resize::resize_border_px(app.log.dpi, app.shown_scale());
            if let Some(edge) = resize::edge_hit_test(cursor.x, cursor.y, width, height, border) {
                return crate::numeric::to_isize(edge);
            }
            if hit.is_some() {
                return crate::numeric::to_isize(HTCLIENT);
            }
            crate::numeric::to_isize(HTCAPTION)
        })
        .unwrap_or_else(|| crate::numeric::to_isize(HTCAPTION))
    }
}

pub(super) unsafe extern "system" fn log_wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: Windows calls this with a live window handle, and the user data is null or the App that `run` keeps alive.
    unsafe {
        match message {
            WM_NCCREATE => {
                let creation =
                    std::ptr::with_exposed_provenance::<CREATESTRUCTW>(lparam.cast_unsigned());
                SetWindowLongPtrW(
                    hwnd,
                    GWLP_USERDATA,
                    (*creation).lpCreateParams.expose_provenance().cast_signed(),
                );
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
            WM_PAINT => {
                let mut paint: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &raw mut paint);
                with_app(hwnd, |app| {
                    app.log.renderer.blit_to(hdc);
                });
                EndPaint(hwnd, &raw const paint);
                0
            }
            WM_NCHITTEST => log_resize_hit(hwnd, lparam),
            WM_GETMINMAXINFO => {
                with_app(hwnd, |app| {
                    apply_min_max_info(
                        hwnd,
                        lparam,
                        LOG_SIZE_BOUNDS,
                        app.log.dpi,
                        app.shown_scale(),
                    );
                });
                0
            }
            WM_SIZE => {
                let (new_width, new_height) = size_from_lparam(lparam);
                if new_width > 0 && new_height > 0 {
                    with_app(hwnd, |app| {
                        if (new_width, new_height)
                            != (app.log.renderer.width, app.log.renderer.height)
                        {
                            let (logical_width, logical_height) = resize::logical_from_physical(
                                new_width,
                                new_height,
                                app.log.dpi,
                                app.shown_scale(),
                                LOG_SIZE_BOUNDS,
                            );
                            app.set_log_size(logical_width, logical_height);
                            repaint_log(app);
                        }
                    });
                }
                0
            }
            _ => log_mouse(hwnd, message, wparam, lparam),
        }
    }
}

unsafe fn log_mouse(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: `log_wndproc` passes on the live window handle and message Windows gave it, and the user data is null or the App that `run` keeps alive.
    unsafe {
        match message {
            WM_MOUSEMOVE => {
                let (cursor_x, cursor_y) = point(lparam);
                with_app(hwnd, |app| {
                    if app.log.drag.is_some() {
                        app.log_drag_to(cursor_y);
                        repaint_log(app);
                    } else {
                        let thumb = app.log_thumb();
                        let over = app.log.renderer.log_hit_test(cursor_x, cursor_y, thumb);
                        if app.log_set_hover(over) {
                            repaint_log(app);
                            if over.is_some() {
                                SetTimer(GetWindow(hwnd, GW_OWNER), TIMER_ID, 16, None);
                                app.nudge_timer();
                            }
                        }
                        if over.is_some() {
                            track_leave(hwnd, &mut app.log.is_tracking);
                        }
                    }
                });
                0
            }
            WM_MOUSELEAVE | WM_NCMOUSEMOVE => {
                with_app(hwnd, |app| {
                    if message == WM_MOUSELEAVE {
                        app.log.is_tracking = false;
                    }
                    if app.log.drag.is_none() && app.log_set_hover(None) {
                        repaint_log(app);
                    }
                });
                if message == WM_NCMOUSEMOVE {
                    DefWindowProcW(hwnd, message, wparam, lparam)
                } else {
                    0
                }
            }
            WM_LBUTTONDOWN => {
                let (cursor_x, cursor_y) = point(lparam);
                let action = with_app(hwnd, |app| {
                    let thumb = app.log_thumb();
                    match app.log.renderer.log_hit_test(cursor_x, cursor_y, thumb) {
                        Some(LogHit::Title | LogHit::Count) | None => None,
                        Some(hit) => {
                            app.log_press(hit, cursor_y);
                            Some(hit == LogHit::Thumb)
                        }
                    }
                });
                match action {
                    Some(Some(needs_capture)) => {
                        if needs_capture {
                            SetCapture(hwnd);
                        }
                        with_app(hwnd, |app| repaint_log(app));
                    }
                    Some(None) => drag_window(hwnd),
                    None => {}
                }
                if let Some(owner) = GetWindow(hwnd, GW_OWNER).as_mut() {
                    sync_log(owner);
                }
                0
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                let was_dragging = with_app(hwnd, |app| {
                    let was_dragging_before = app.log.drag.is_some();
                    app.log_release();
                    was_dragging_before
                })
                .unwrap_or(false);
                if message == WM_LBUTTONUP {
                    ReleaseCapture();
                }
                if was_dragging {
                    with_app(hwnd, |app| repaint_log(app));
                }
                0
            }
            WM_MOUSEWHEEL => {
                let delta =
                    i32::from(crate::numeric::to_u16((wparam >> 16) & 0xffff).cast_signed());
                with_app(hwnd, |app| {
                    app.log_wheel(delta);
                    repaint_log(app);
                    SetTimer(GetWindow(hwnd, GW_OWNER), TIMER_ID, 16, None);
                });
                0
            }
            _ => log_frame(hwnd, message, wparam, lparam),
        }
    }
}

unsafe fn log_frame(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: `log_wndproc` passes on the live window handle and message Windows gave it, and the user data is null or the App that `run` keeps alive.
    unsafe {
        match message {
            WM_SETCURSOR if crate::numeric::to_u32(lparam & 0xffff) == HTCLIENT => {
                let mut position = POINT { x: 0, y: 0 };
                GetCursorPos(&raw mut position);
                ScreenToClient(hwnd, &raw mut position);
                let cursor = with_app(hwnd, |app| {
                    match app
                        .log
                        .renderer
                        .log_hit_test(position.x, position.y, app.log_thumb())
                    {
                        Some(LogHit::Thumb | LogHit::Track) => IDC_SIZENS,
                        Some(hit) if hit.is_clickable() => IDC_HAND,
                        _ => IDC_ARROW,
                    }
                })
                .unwrap_or(IDC_ARROW);
                SetCursor(LoadCursorW(std::ptr::null_mut(), cursor));
                1
            }
            WM_KEYDOWN if wparam == crate::numeric::to_usize(VK_ESCAPE) => {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                0
            }
            WM_CLOSE => {
                with_app(hwnd, App::log_close);
                if let Some(owner) = GetWindow(hwnd, GW_OWNER).as_mut() {
                    sync_log(owner);
                }
                0
            }
            WM_ENTERSIZEMOVE => {
                MOVING.store(true, Ordering::Relaxed);
                0
            }
            WM_EXITSIZEMOVE => {
                MOVING.store(false, Ordering::Relaxed);
                let owner = GetWindow(hwnd, GW_OWNER);
                fit_windows(owner);
                with_app(hwnd, |app| {
                    save_log_size(app.log.size.0, app.log.size.1);
                });
                save_log_position(hwnd, true);
                0
            }
            WM_DPICHANGED => {
                let owner = GetWindow(hwnd, GW_OWNER);
                dpi_changed(owner, hwnd, wparam, lparam);
                0
            }
            WM_DESTROY => {
                with_app(hwnd, |app| {
                    app.log.hwnd = std::ptr::null_mut();
                });
                0
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}
