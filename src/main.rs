#![cfg_attr(not(test), windows_subsystem = "windows")]

mod board;
mod console;
mod discord;
mod game;
mod history;
mod hud;
mod json;
mod music;
mod numeric;
mod process;
mod relay;
mod scan;
mod update;
mod usage;
mod vr;
mod vrchat;

fn main() {
    std::panic::set_hook(Box::new(|info| {
        if let Some(base) = std::env::var_os("APPDATA") {
            let directory = std::path::PathBuf::from(base).join("EclipticaHUD");
            let _ = std::fs::create_dir_all(&directory);
            let _ = std::fs::write(directory.join("crash.txt"), info.to_string());
        }
    }));
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--scan") => scan::scan(args.next()),
        Some("--music-check") => music::check(args),
        Some("--discord-join") => {
            discord::log_init();
            discord::join_listener();
        }
        _ => {
            discord::log_init();
            hud::win32::run();
        }
    }
}
