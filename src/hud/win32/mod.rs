mod log_procedure;
mod main_procedure;
mod party_procedure;
mod placement;
mod resize;
mod store;
mod window;

use crate::history::History;
use crate::hud::app::App;
use crate::hud::app::{WINDOW_STEPS, fit_scale};
use crate::hud::flags::Flag;
use crate::hud::render::{
    Hit, LOG_SIZE_BOUNDS, LogHit, MAX_ALPHA, MAX_SCALE, MIN_ALPHA, MIN_SCALE, PARTY_SIZE_BOUNDS,
    PartyHit, SizeBounds, main_size_bounds,
};
use crate::update;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTONULL, MONITOR_FROM_FLAGS, MONITORINFO, MonitorFromRect, PAINTSTRUCT,
    ScreenToClient,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetDpiForWindow,
    SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CreateWindowExW, DefWindowProcW, DispatchMessageW, GW_OWNER, GWLP_USERDATA,
    GetCursorPos, GetMessageW, GetWindow, GetWindowLongPtrW, GetWindowRect, HTCAPTION, HTCLIENT,
    HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IDC_HAND, IDC_SIZENS, IsWindowVisible, LWA_ALPHA,
    LoadCursorW, MINMAXINFO, MSG, PostMessageW, PostQuitMessage, RegisterClassW, SPI_GETWORKAREA,
    SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SendMessageW, SetCursor, SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, SystemParametersInfoW, TranslateMessage, WM_CAPTURECHANGED, WM_CLOSE, WM_DESTROY,
    WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_GETMINMAXINFO,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCREATE,
    WM_NCHITTEST, WM_NCLBUTTONDOWN, WM_NCMOUSEMOVE, WM_PAINT, WM_SETCURSOR, WM_SIZE, WM_TIMER,
    WNDCLASSW, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use log_procedure::log_wndproc;
use main_procedure::wndproc;
use party_procedure::party_wndproc;
use placement::{
    default_log_position, default_party_position, default_position, keep_on_screen, load_position,
    save_log_position, save_party_position, save_position, saved_position, work_of,
};
pub(crate) use store::data_file;
use store::{
    alpha_from, board_forgotten, board_from, board_key, is_usage_answered, load_board,
    load_discord, load_log_size, load_main_size, load_music, load_music_volume, load_party,
    load_party_size, load_redone_stage_music, load_skipped, load_sound, load_sound_volume,
    load_text, load_topmost, load_usage, save_alpha, save_board, save_discord, save_log_size,
    save_main_size, save_music, save_music_volume, save_party, save_party_size,
    save_redone_stage_music, save_scale, save_skipped, save_sound, save_sound_volume, save_topmost,
    save_usage, save_window, scale_from, window_from, write_data,
};
use window::{
    MOVING, apply_alpha, apply_dwm, apply_min_max_info, apply_size, dpi_changed, drag_window,
    fit_windows, keep_all_on_screen, point, repaint, repaint_log, repaint_party, size_from_lparam,
    sync_log, sync_party, sync_topmost, track_leave, with_app,
};

const TIMER_ID: usize = 1;

const WM_MOUSELEAVE: u32 = 0x02a3;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn register_class(
    module: windows_sys::Win32::Foundation::HINSTANCE,
    name: &[u16],
    procedure: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
) {
    // SAFETY: the class struct is zeroed and filled with a live module, a valid window procedure and a NUL-terminated name that outlives the call.
    unsafe {
        let mut class: WNDCLASSW = std::mem::zeroed();
        class.lpfnWndProc = Some(procedure);
        class.hInstance = module;
        class.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
        class.lpszClassName = name.as_ptr();
        RegisterClassW(&raw const class);
    }
}

fn build_app(dpi: u32) -> App {
    let mut app = App::new(dpi);
    app.flags.set(Flag::Sound, load_sound());
    app.set_sound_volume(load_sound_volume());
    app.flags.set(Flag::Topmost, load_topmost());
    app.set_redone_stage_music(load_redone_stage_music());
    app.set_music(load_music());
    app.set_music_volume(load_music_volume());
    app.set_scale(load_text("scale.txt").map_or(1.0, |text| scale_from(&text)));
    if let Some((saved_width, saved_height)) = load_main_size(app.flags.has(Flag::Music)) {
        app.set_main_size(saved_width, saved_height);
    }
    if let Some((saved_width, saved_height)) = load_party_size() {
        app.set_party_size(saved_width, saved_height);
    }
    if let Some((saved_width, saved_height)) = load_log_size() {
        app.set_log_size(saved_width, saved_height);
    }
    app.set_alpha(load_text("alpha.txt").map_or(MAX_ALPHA, |text| alpha_from(&text)));
    app.set_window(
        load_text("window.txt").map_or(crate::game::state::DEFAULT_WINDOW, |text| {
            window_from(&text)
        }),
    );
    app.set_history(data_file("history.db").and_then(|path| History::open(&path)));
    app.backfill_history();
    app.restore_usage(load_usage());
    app.flags.set(Flag::UsageAsk, !is_usage_answered());
    crate::usage::spawn(data_file("history.db"));
    let (is_board_on, is_board_deleting) = board_from(&load_board());
    if is_board_on {
        app.set_board(true);
    }
    if is_board_deleting {
        app.delete_board();
    }
    crate::board::spawn(board_key(), board_forgotten);
    if load_discord() {
        app.set_discord(true);
    }
    app.set_party(load_party());
    app.set_vr_config(crate::vr::load_config());
    app
}

pub(crate) fn run() {
    update::cleanup_old();
    update::spawn_check(load_skipped());
    // SAFETY: the App outlives the message loop that holds its pointer, and every buffer passed here outlives its call.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let dpi = GetDpiForSystem();
        let app = build_app(dpi);
        let (width, height) = (app.renderer.width, app.renderer.height);

        let module = GetModuleHandleW(std::ptr::null());
        let class_name = wide("EclipticaHUD");
        register_class(module, &class_name, wndproc);
        let log_class_name = wide("EclipticaHUDLog");
        register_class(module, &log_class_name, log_wndproc);
        let party_class_name = wide("EclipticaHUDParty");
        register_class(module, &party_class_name, party_wndproc);

        let (left, top) = saved_position("pos.txt", width, height)
            .unwrap_or_else(|| default_position(width, height));
        let title = wide("Ecliptica HUD");
        let app_cell = Box::new(std::cell::RefCell::new(app));
        let app_ptr: *const std::cell::RefCell<App> = &raw const *app_cell;
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_APPWINDOW | WS_EX_LAYERED,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            left,
            top,
            width,
            height,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            module,
            app_ptr.cast::<core::ffi::c_void>(),
        );
        if hwnd.is_null() {
            return;
        }
        apply_dwm(hwnd);
        with_app(hwnd, |app| {
            apply_alpha(app, hwnd);
            app.tick();
            app.render();
        });
        fit_windows(hwnd);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        sync_topmost(hwnd);
        SetTimer(hwnd, TIMER_ID, 1000, None);
        if load_position("logpos.txt").is_some_and(|(_, _, is_open)| is_open) {
            with_app(hwnd, App::log_open);
            sync_log(hwnd);
        }
        if load_position("partypos.txt").is_some_and(|(_, _, is_open)| is_open) {
            with_app(hwnd, App::party_open);
            sync_party(hwnd);
        }

        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&raw mut message, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
        drop(app_cell);
    }
    crate::relay::HUB.shutdown(std::time::Duration::from_millis(2500));
    if update::is_restart_pending() {
        update::relaunch();
    }
}
