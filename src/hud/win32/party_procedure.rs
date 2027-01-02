use super::{
    App, BeginPaint, CREATESTRUCTW, DefWindowProcW, EndPaint, GW_OWNER, GWLP_USERDATA,
    GetCursorPos, GetWindow, HTCAPTION, HTCLIENT, HWND, IDC_ARROW, IDC_HAND, LPARAM, LRESULT,
    LoadCursorW, MOVING, Ordering, PAINTSTRUCT, PARTY_SIZE_BOUNDS, POINT, PartyHit, PostMessageW,
    ReleaseCapture, ScreenToClient, SetCapture, SetCursor, SetTimer, SetWindowLongPtrW, TIMER_ID,
    VK_ESCAPE, WM_CAPTURECHANGED, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_ENTERSIZEMOVE,
    WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSELEAVE,
    WM_MOUSEMOVE, WM_NCCREATE, WM_NCHITTEST, WM_NCMOUSEMOVE, WM_PAINT, WM_SETCURSOR, WM_SIZE,
    WPARAM, apply_min_max_info, dpi_changed, drag_window, fit_windows, point, repaint,
    repaint_party, resize, save_party, save_party_position, save_party_size, size_from_lparam,
    sync_party, track_leave, with_app,
};
use crate::hud::flags::Flag;

unsafe fn party_resize_hit(hwnd: HWND, lparam: LPARAM) -> LRESULT {
    // SAFETY: `party_wndproc` passes on the live window handle, and the user data is null or the App that `run` keeps alive.
    unsafe {
        let (cursor_x, cursor_y) = point(lparam);
        let mut cursor = POINT {
            x: cursor_x,
            y: cursor_y,
        };
        ScreenToClient(hwnd, &raw mut cursor);
        with_app(hwnd, |app| {
            let width = app.party_window.renderer.width;
            let height = app.party_window.renderer.height;
            if let Some(edge) =
                resize::edge_hit_test(cursor.x, cursor.y, width, height, resize::OUTER_RIM_PX)
            {
                return crate::numeric::to_isize(edge);
            }
            let hit = app.party_hit(cursor.x, cursor.y);
            if hit.is_some_and(PartyHit::is_clickable) {
                return crate::numeric::to_isize(HTCLIENT);
            }
            let border = resize::resize_border_px(app.party_window.dpi, app.shown_scale());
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

unsafe fn party_size(hwnd: HWND, lparam: LPARAM) {
    // SAFETY: `party_wndproc` passes on the live window handle, and the user data is null or the App that `run` keeps alive.
    unsafe {
        let (new_width, new_height) = size_from_lparam(lparam);
        if new_width > 0 && new_height > 0 {
            with_app(hwnd, |app| {
                if (new_width, new_height)
                    != (
                        app.party_window.renderer.width,
                        app.party_window.renderer.height,
                    )
                {
                    let (logical_width, logical_height) = resize::logical_from_physical(
                        new_width,
                        new_height,
                        app.party_window.dpi,
                        app.shown_scale(),
                        PARTY_SIZE_BOUNDS,
                    );
                    app.set_party_size(logical_width, logical_height);
                    repaint_party(app);
                }
            });
        }
    }
}

pub(super) unsafe extern "system" fn party_wndproc(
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
                    app.party_window.renderer.blit_to(hdc);
                });
                EndPaint(hwnd, &raw const paint);
                0
            }
            WM_NCHITTEST => party_resize_hit(hwnd, lparam),
            WM_GETMINMAXINFO => {
                with_app(hwnd, |app| {
                    apply_min_max_info(
                        hwnd,
                        lparam,
                        PARTY_SIZE_BOUNDS,
                        app.party_window.dpi,
                        app.shown_scale(),
                    );
                });
                0
            }
            WM_SIZE => {
                party_size(hwnd, lparam);
                0
            }
            WM_MOUSEMOVE => {
                let (cursor_x, cursor_y) = point(lparam);
                with_app(hwnd, |app| {
                    let over = app.party_hit(cursor_x, cursor_y);
                    if app.party_set_hover(over) {
                        repaint_party(app);
                        if over.is_some() {
                            SetTimer(GetWindow(hwnd, GW_OWNER), TIMER_ID, 16, None);
                            app.nudge_timer();
                        }
                    }
                    if over.is_some() {
                        track_leave(hwnd, &mut app.party_window.is_tracking);
                    }
                });
                0
            }
            WM_MOUSELEAVE | WM_NCMOUSEMOVE => {
                with_app(hwnd, |app| {
                    if message == WM_MOUSELEAVE {
                        app.party_window.is_tracking = false;
                    }
                    if app.party_set_hover(None) {
                        repaint_party(app);
                    }
                });
                if message == WM_NCMOUSEMOVE {
                    DefWindowProcW(hwnd, message, wparam, lparam)
                } else {
                    0
                }
            }
            _ => party_click(hwnd, message, wparam, lparam),
        }
    }
}

unsafe fn party_click(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: `party_wndproc` passes on the live window handle and message Windows gave it, and the user data is null or the App that `run` keeps alive.
    unsafe {
        match message {
            WM_LBUTTONDOWN => {
                let (cursor_x, cursor_y) = point(lparam);
                let action = with_app(hwnd, |app| match app.party_hit(cursor_x, cursor_y) {
                    Some(hit) if hit.is_clickable() => {
                        app.party_window.pressed = Some(hit);
                        true
                    }
                    _ => false,
                });
                match action {
                    Some(true) => {
                        SetCapture(hwnd);
                        with_app(hwnd, |app| repaint_party(app));
                    }
                    Some(false) => drag_window(hwnd),
                    None => {}
                }
                0
            }
            WM_LBUTTONUP => {
                let (cursor_x, cursor_y) = point(lparam);
                let pressed = with_app(hwnd, |app| app.party_window.pressed.take()).flatten();
                ReleaseCapture();
                with_app(hwnd, |app| {
                    if let Some(hit) = pressed
                        .filter(|candidate| app.party_hit(cursor_x, cursor_y) == Some(*candidate))
                    {
                        app.party_activate(hit);
                        if hit == PartyHit::Toggle {
                            save_party(app.flags.has(Flag::Party));
                        }
                    }
                    app.party_window.hover = app.party_hit(cursor_x, cursor_y);
                    repaint_party(app);
                });
                let owner = GetWindow(hwnd, GW_OWNER);
                sync_party(owner);
                with_app(owner, |app| repaint(app, owner));
                0
            }
            WM_CAPTURECHANGED => {
                with_app(hwnd, |app| {
                    if app.party_window.pressed.take().is_some() {
                        repaint_party(app);
                    }
                });
                0
            }
            WM_SETCURSOR if crate::numeric::to_u32(lparam & 0xffff) == HTCLIENT => {
                let mut position = POINT { x: 0, y: 0 };
                GetCursorPos(&raw mut position);
                ScreenToClient(hwnd, &raw mut position);
                let pointing = with_app(hwnd, |app| {
                    app.party_hit(position.x, position.y)
                        .is_some_and(super::super::render::PartyHit::is_clickable)
                })
                .unwrap_or(false);
                let cursor = if pointing { IDC_HAND } else { IDC_ARROW };
                SetCursor(LoadCursorW(std::ptr::null_mut(), cursor));
                1
            }
            WM_KEYDOWN if wparam == crate::numeric::to_usize(VK_ESCAPE) => {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                0
            }
            _ => party_frame(hwnd, message, wparam, lparam),
        }
    }
}

unsafe fn party_frame(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: `party_wndproc` passes on the live window handle and message Windows gave it, and the user data is null or the App that `run` keeps alive.
    unsafe {
        match message {
            WM_CLOSE => {
                with_app(hwnd, App::party_close);
                let owner = GetWindow(hwnd, GW_OWNER);
                sync_party(owner);
                with_app(owner, |app| repaint(app, owner));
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
                    save_party_size(app.party_window.size.0, app.party_window.size.1);
                });
                save_party_position(hwnd, true);
                0
            }
            WM_DPICHANGED => {
                let owner = GetWindow(hwnd, GW_OWNER);
                dpi_changed(owner, hwnd, wparam, lparam);
                0
            }
            WM_DESTROY => {
                with_app(hwnd, |app| {
                    app.party_window.hwnd = std::ptr::null_mut();
                });
                0
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}
