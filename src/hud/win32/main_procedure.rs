use super::{
    BeginPaint, CREATESTRUCTW, DefWindowProcW, EndPaint, GWLP_USERDATA, GetCursorPos, HTCAPTION,
    HTCLIENT, HWND, Hit, IDC_ARROW, IDC_HAND, InvalidateRect, LPARAM, LRESULT, LWA_ALPHA,
    LoadCursorW, MOVING, Ordering, PAINTSTRUCT, POINT, PostMessageW, PostQuitMessage,
    ReleaseCapture, ScreenToClient, SetCapture, SetCursor, SetLayeredWindowAttributes, SetTimer,
    SetWindowLongPtrW, TIMER_ID, VK_ESCAPE, WM_CAPTURECHANGED, WM_CLOSE, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_GETMINMAXINFO,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSELEAVE, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_NCCREATE, WM_NCHITTEST, WM_NCMOUSEMOVE, WM_PAINT, WM_SETCURSOR, WM_SIZE, WM_TIMER, WPARAM,
    apply_alpha, apply_min_max_info, apply_size, dpi_changed, drag_window, fit_windows,
    keep_all_on_screen, main_size_bounds, point, repaint, resize, save_alpha, save_board,
    save_discord, save_log_position, save_main_size, save_music, save_music_volume,
    save_party_position, save_position, save_redone_stage_music, save_scale, save_skipped,
    save_sound, save_sound_volume, save_topmost, save_usage, save_window, size_from_lparam,
    sync_log, sync_party, sync_topmost, track_leave, update, with_app,
};
use crate::hud::flags::Flag;

const EFFECT_SYNC_TOPMOST: u8 = 1 << 0;
const EFFECT_FIT: u8 = 1 << 1;
const EFFECT_APPLY_SIZE: u8 = 1 << 2;
const EFFECT_SYNC_PARTY: u8 = 1 << 3;
const EFFECT_OPEN_SUPPORT: u8 = 1 << 4;

unsafe fn apply_click_effects(hwnd: HWND, effects: u8) {
    // SAFETY: `main_click` calls this outside any `RefCell` borrow with a live window handle.
    unsafe {
        if effects & EFFECT_SYNC_TOPMOST != 0 {
            sync_topmost(hwnd);
        }
        if effects & EFFECT_FIT != 0 {
            fit_windows(hwnd);
        }
        if effects & EFFECT_APPLY_SIZE != 0 {
            apply_size(hwnd);
        }
        if effects & EFFECT_SYNC_PARTY != 0 {
            sync_party(hwnd);
        }
        if effects & EFFECT_OPEN_SUPPORT != 0 {
            open_support();
        }
    }
}

unsafe fn activate_main_hit(app: &mut crate::hud::app::App, hwnd: HWND, hit: Hit) -> u8 {
    let mut effects = 0u8;
    // SAFETY: `main_click` passes a live window handle; only non-reentering Win32 calls happen here.
    unsafe {
        match hit {
            Hit::Close => {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            Hit::UpdateNow => {
                update::spawn_install();
                app.poll_badge();
            }
            Hit::UpdateSkip => {
                if let Some(tag) = app.skip_update() {
                    save_skipped(&tag);
                }
            }
            Hit::Mute | Hit::Sound => {
                app.activate(hit);
                save_sound(app.flags.has(Flag::Sound));
            }
            Hit::Pin => {
                app.activate(hit);
                save_topmost(app.flags.has(Flag::Topmost));
                effects |= EFFECT_SYNC_TOPMOST;
            }
            Hit::Discord => {
                app.activate(hit);
                save_discord(app.flags.has(Flag::Discord));
            }
            Hit::Music => {
                app.activate(hit);
                save_music(app.flags.has(Flag::Music));
                save_main_size(app.main_size.0, app.main_size.1);
                effects |= EFFECT_FIT | EFFECT_APPLY_SIZE;
            }
            Hit::RedoneStageMusic => {
                app.activate(hit);
                save_redone_stage_music(app.flags.has(Flag::RedoneStageMusic));
            }
            Hit::Usage | Hit::UsageYes | Hit::UsageNo => {
                app.activate(hit);
                save_usage(app.flags.has(Flag::Usage));
            }
            Hit::Board | Hit::BoardDelete => {
                app.activate(hit);
                save_board(app.flags.has(Flag::Board));
            }
            Hit::Party => {
                app.activate(hit);
                effects |= EFFECT_SYNC_PARTY;
            }
            Hit::ScaleDown | Hit::ScaleUp => {
                if app.activate(hit) {
                    save_scale(app.scale);
                    effects |= EFFECT_APPLY_SIZE;
                }
            }
            Hit::WindowDown | Hit::WindowUp => {
                if app.activate(hit) {
                    save_window(app.game_state.effective_window());
                }
            }
            Hit::AlphaDown | Hit::AlphaUp => {
                if app.activate(hit) {
                    save_alpha(app.alpha);
                    apply_alpha(app, hwnd);
                }
            }
            Hit::VrHand | Hit::VrPlace => {
                if app.activate(hit) {
                    let _ = crate::vr::save_config(app.vr_config());
                }
            }
            Hit::Support => {
                effects |= EFFECT_OPEN_SUPPORT;
            }
            _ => {
                app.activate(hit);
            }
        }
    }
    effects
}

fn set_volume_at(app: &mut crate::hud::app::App, hit: Hit, cursor_x: i32) -> bool {
    match hit {
        Hit::SoundVolume => app.sound_volume_at(cursor_x),
        Hit::MusicVolume => app.music_volume_at(cursor_x),
        _ => false,
    }
}

fn save_volume_for(app: &crate::hud::app::App, hit: Hit) {
    match hit {
        Hit::SoundVolume => {
            save_sound_volume(app.sound_volume);
            app.preview_sound_volume();
        }
        Hit::MusicVolume => save_music_volume(app.music_volume),
        _ => {}
    }
}

unsafe fn main_timer(hwnd: HWND) {
    // SAFETY: `wndproc` passes on the live window handle, and the user data is null or the App that `run` keeps alive.
    unsafe {
        with_app(hwnd, |app| {
            let tick = app.tick();
            if tick.redraw.is_main_dirty {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            if app.log.is_visible && !app.log.hwnd.is_null() {
                if app.log.alpha != app.log.alpha_shown {
                    SetLayeredWindowAttributes(app.log.hwnd, 0, app.log.alpha, LWA_ALPHA);
                    app.log.alpha_shown = app.log.alpha;
                }
                if tick.redraw.is_log_dirty {
                    InvalidateRect(app.log.hwnd, std::ptr::null(), 0);
                }
            }
            let window = &mut app.party_window;
            if window.is_visible && !window.hwnd.is_null() {
                if window.alpha != window.alpha_shown {
                    SetLayeredWindowAttributes(window.hwnd, 0, window.alpha, LWA_ALPHA);
                    window.alpha_shown = window.alpha;
                }
                if tick.redraw.is_party_dirty {
                    InvalidateRect(window.hwnd, std::ptr::null(), 0);
                }
            }
            if let Some(milliseconds) = tick.timer_ms {
                SetTimer(hwnd, TIMER_ID, milliseconds, None);
            }
            if tick.should_quit {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
        });
        sync_log(hwnd);
        sync_party(hwnd);
    }
}

unsafe fn main_resize_hit(hwnd: HWND, lparam: LPARAM) -> LRESULT {
    // SAFETY: `wndproc` passes on the live window handle, and the user data is null or the App that `run` keeps alive.
    unsafe {
        let (cursor_x, cursor_y) = point(lparam);
        let mut cursor = POINT {
            x: cursor_x,
            y: cursor_y,
        };
        ScreenToClient(hwnd, &raw mut cursor);
        with_app(hwnd, |app| {
            let width = app.renderer.width;
            let height = app.renderer.height;
            if let Some(edge) =
                resize::edge_hit_test(cursor.x, cursor.y, width, height, resize::OUTER_RIM_PX)
            {
                return crate::numeric::to_isize(edge);
            }
            let hit = app.hover_hit(cursor.x, cursor.y);
            if hit.is_some_and(Hit::is_clickable) {
                return crate::numeric::to_isize(HTCLIENT);
            }
            let border = resize::resize_border_px(app.dpi, app.shown_scale());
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

unsafe fn main_size(hwnd: HWND, lparam: LPARAM) {
    // SAFETY: `wndproc` passes on the live window handle, and the user data is null or the App that `run` keeps alive.
    unsafe {
        let (new_width, new_height) = size_from_lparam(lparam);
        if new_width > 0 && new_height > 0 {
            with_app(hwnd, |app| {
                if (new_width, new_height) != (app.renderer.width, app.renderer.height) {
                    let (logical_width, logical_height) = resize::logical_from_physical(
                        new_width,
                        new_height,
                        app.dpi,
                        app.shown_scale(),
                        main_size_bounds(app.flags.has(Flag::Music)),
                    );
                    app.set_main_size(logical_width, logical_height);
                    repaint(app, hwnd);
                }
            });
        }
    }
}

pub(super) unsafe extern "system" fn wndproc(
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
            WM_TIMER if wparam == TIMER_ID => {
                main_timer(hwnd);
                0
            }
            WM_PAINT => {
                let mut paint: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &raw mut paint);
                with_app(hwnd, |app| {
                    app.renderer.blit_to(hdc);
                });
                EndPaint(hwnd, &raw const paint);
                0
            }
            WM_NCHITTEST => main_resize_hit(hwnd, lparam),
            WM_GETMINMAXINFO => {
                with_app(hwnd, |app| {
                    apply_min_max_info(
                        hwnd,
                        lparam,
                        main_size_bounds(app.flags.has(Flag::Music)),
                        app.dpi,
                        app.shown_scale(),
                    );
                });
                0
            }
            WM_SIZE => {
                main_size(hwnd, lparam);
                0
            }
            _ => main_mouse(hwnd, message, wparam, lparam),
        }
    }
}

unsafe fn main_mouse(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: `wndproc` passes on the live window handle and message Windows gave it, and the user data is null or the App that `run` keeps alive.
    unsafe {
        match message {
            WM_MOUSEMOVE => {
                let (cursor_x, cursor_y) = point(lparam);
                with_app(hwnd, |app| {
                    if let Some(hit) = app.pressed
                        && set_volume_at(app, hit, cursor_x)
                    {
                        repaint(app, hwnd);
                    }
                    let over = app.hover_hit(cursor_x, cursor_y);
                    if app.set_hover(over) {
                        repaint(app, hwnd);
                        if over.is_some() {
                            SetTimer(hwnd, TIMER_ID, 16, None);
                            app.nudge_timer();
                        }
                    }
                    if over.is_some() {
                        let mut is_tracking = app.flags.has(Flag::Tracking);
                        track_leave(hwnd, &mut is_tracking);
                        app.flags.set(Flag::Tracking, is_tracking);
                    }
                });
                0
            }
            WM_MOUSELEAVE | WM_NCMOUSEMOVE => {
                with_app(hwnd, |app| {
                    if message == WM_MOUSELEAVE {
                        app.flags.set(Flag::Tracking, false);
                    }
                    if app.set_hover(None) {
                        repaint(app, hwnd);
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
                    let hit = app
                        .enabled_hit(cursor_x, cursor_y)
                        .filter(|candidate| candidate.is_clickable());
                    if let Some(hit) = hit {
                        app.pressed = Some(hit);
                        set_volume_at(app, hit, cursor_x);
                    }
                    hit.is_some()
                });
                match action {
                    Some(true) => {
                        SetCapture(hwnd);
                        with_app(hwnd, |app| repaint(app, hwnd));
                    }
                    Some(false) => drag_window(hwnd),
                    None => {}
                }
                0
            }
            _ => main_click(hwnd, message, wparam, lparam),
        }
    }
}

unsafe fn main_click(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: `wndproc` passes on the live window handle and message Windows gave it, and the user data is null or the App that `run` keeps alive.
    unsafe {
        match message {
            WM_LBUTTONUP => {
                let (cursor_x, cursor_y) = point(lparam);
                let pressed = with_app(hwnd, |app| app.pressed.take()).flatten();
                ReleaseCapture();
                if let Some(hit) = pressed {
                    let effects = with_app(hwnd, |app| {
                        save_volume_for(app, hit);
                        if app.enabled_hit(cursor_x, cursor_y) == Some(hit) {
                            activate_main_hit(app, hwnd, hit)
                        } else {
                            0
                        }
                    })
                    .unwrap_or_default();
                    apply_click_effects(hwnd, effects);
                    with_app(hwnd, |app| {
                        app.hover = app.hover_hit(cursor_x, cursor_y);
                        repaint(app, hwnd);
                    });
                }
                sync_log(hwnd);
                0
            }
            _ => main_frame(hwnd, message, wparam, lparam),
        }
    }
}

unsafe fn main_wheel(hwnd: HWND, wparam: WPARAM, lparam: LPARAM) {
    // SAFETY: `main_frame` passes on the live window handle and message Windows gave it, and the user data is null or the App that `run` keeps alive.
    unsafe {
        let (cursor_x, cursor_y) = point(lparam);
        let mut position = POINT {
            x: cursor_x,
            y: cursor_y,
        };
        ScreenToClient(hwnd, &raw mut position);
        let delta = i32::from(crate::numeric::to_u16((wparam >> 16) & 0xffff).cast_signed());
        with_app(hwnd, |app| {
            let over = app.enabled_hit(position.x, position.y);
            match over {
                Some(Hit::SoundVolume) if app.sound_volume_wheel(delta) => {
                    save_sound_volume(app.sound_volume);
                    app.preview_sound_volume();
                    repaint(app, hwnd);
                }
                Some(Hit::MusicVolume) if app.music_volume_wheel(delta) => {
                    save_music_volume(app.music_volume);
                    repaint(app, hwnd);
                }
                Some(Hit::Splits) if app.split_wheel(delta) => {
                    repaint(app, hwnd);
                }
                _ => {}
            }
        });
    }
}

unsafe fn main_frame(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: `wndproc` passes on the live window handle and message Windows gave it, and the user data is null or the App that `run` keeps alive.
    unsafe {
        match message {
            WM_MOUSEWHEEL => {
                main_wheel(hwnd, wparam, lparam);
                0
            }
            WM_CAPTURECHANGED => {
                with_app(hwnd, |app| {
                    if let Some(hit) = app.pressed.take() {
                        save_volume_for(app, hit);
                        repaint(app, hwnd);
                    }
                });
                0
            }
            WM_SETCURSOR if crate::numeric::to_u32(lparam & 0xffff) == HTCLIENT => {
                let mut position = POINT { x: 0, y: 0 };
                GetCursorPos(&raw mut position);
                ScreenToClient(hwnd, &raw mut position);
                let pointing = with_app(hwnd, |app| {
                    app.enabled_hit(position.x, position.y)
                        .is_some_and(super::super::render::Hit::is_clickable)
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
            WM_ENTERSIZEMOVE => {
                MOVING.store(true, Ordering::Relaxed);
                0
            }
            WM_EXITSIZEMOVE => {
                MOVING.store(false, Ordering::Relaxed);
                fit_windows(hwnd);
                with_app(hwnd, |app| {
                    save_main_size(app.main_size.0, app.main_size.1);
                });
                save_position(hwnd);
                0
            }
            WM_DPICHANGED => {
                dpi_changed(hwnd, hwnd, wparam, lparam);
                0
            }
            WM_DISPLAYCHANGE => {
                fit_windows(hwnd);
                keep_all_on_screen(hwnd);
                0
            }
            WM_CLOSE => {
                with_app(hwnd, |app| {
                    if !app.log.hwnd.is_null() {
                        save_log_position(app.log.hwnd, app.log.is_visible);
                    }
                    if !app.party_window.hwnd.is_null() {
                        save_party_position(app.party_window.hwnd, app.party_window.is_visible);
                    }
                });
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
            WM_DESTROY => {
                save_position(hwnd);
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}

fn open_support() {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb: Vec<u16> = OsStr::new("open").encode_wide().chain([0]).collect();
    let target: Vec<u16> = OsStr::new(crate::hud::render::SUPPORT_URL)
        .encode_wide()
        .chain([0])
        .collect();
    // SAFETY: `verb` and `target` are NUL-terminated UTF-16 strings kept alive for the call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.addr() <= 32 {
        tracing::warn!("Could not open browser for support link");
    }
}
