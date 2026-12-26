use super::redact::log_line;
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::filter::filter_fn;
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::{Layer, Registry};

const MAX_BYTES: u64 = 2 * 1024 * 1024;
const MAX_BACKUPS: usize = 3;
const TARGET: &str = concat!(env!("CARGO_CRATE_NAME"), "::discord");
const MUSIC_TARGET: &str = concat!(env!("CARGO_CRATE_NAME"), "::music");
static LOG_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BuildChannel {
    Dev,
    Beta,
    Release,
}

fn build_channel_for(
    explicit: Option<&str>,
    build_version: Option<&str>,
    pkg_version: &str,
    debug: bool,
) -> BuildChannel {
    match explicit {
        Some("dev") => BuildChannel::Dev,
        Some("beta") => BuildChannel::Beta,
        Some("release") => BuildChannel::Release,
        _ if debug => BuildChannel::Dev,
        _ if build_version.is_some_and(|version| version.contains("-beta"))
            || pkg_version.contains("-beta") =>
        {
            BuildChannel::Beta
        }
        _ => BuildChannel::Release,
    }
}

fn build_channel() -> BuildChannel {
    build_channel_for(
        option_env!("ECLIPTICA_HUD_CHANNEL"),
        option_env!("EHUD_VERSION"),
        env!("CARGO_PKG_VERSION"),
        cfg!(debug_assertions),
    )
}

fn is_file_logging_enabled(channel: BuildChannel, env_override: Option<&str>) -> bool {
    let normalized = env_override.map(str::trim).map(str::to_ascii_lowercase);
    match channel {
        BuildChannel::Dev => true,
        BuildChannel::Beta => !matches!(normalized.as_deref(), Some("0" | "false" | "off" | "no")),
        BuildChannel::Release => matches!(normalized.as_deref(), Some("1" | "true" | "on" | "yes")),
    }
}

fn backup_path(path: &Path, index: usize) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".{index}"));
    PathBuf::from(name)
}

fn rotate_if_needed(path: &Path, incoming_bytes: u64, max_bytes: u64, max_backups: usize) -> bool {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return true;
    };
    if !metadata.is_file() {
        return false;
    }
    if metadata.len() == 0 || metadata.len().saturating_add(incoming_bytes) <= max_bytes {
        return true;
    }
    if max_backups == 0 {
        return fs::remove_file(path).is_ok();
    }
    let oldest = backup_path(path, max_backups);
    if oldest.exists() {
        let _ = fs::remove_file(&oldest);
    }
    for index in (1..max_backups).rev() {
        let source = backup_path(path, index);
        if source.exists() {
            let _ = fs::rename(&source, backup_path(path, index + 1));
        }
    }
    fs::rename(path, backup_path(path, 1)).is_ok()
}

fn append_to(path: &Path, line: &str, max_bytes: u64, max_backups: usize) {
    if let Some(parent) = path.parent()
        && fs::create_dir_all(parent).is_err()
    {
        return;
    }
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |age| age.as_secs());
    let formatted = format!("{secs} {line}\n");
    let incoming = u64::try_from(formatted.len()).unwrap_or(u64::MAX);
    let _guard = LOG_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    if !rotate_if_needed(path, incoming, max_bytes, max_backups) {
        return;
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(formatted.as_bytes());
    }
}

struct TextLayer<Sink>(Sink);

#[derive(Default)]
struct Message(String);

impl Visit for Message {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let _ = write!(self.0, "{value:?}");
        }
    }
}

impl<Inner: Subscriber, Sink: Fn(&str) + Send + Sync + 'static> Layer<Inner> for TextLayer<Sink> {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, Inner>) {
        let mut message = Message::default();
        event.record(&mut message);
        (self.0)(&log_line(&message.0));
    }
}

fn layer<Inner: Subscriber + for<'span> LookupSpan<'span>>(
    target: &'static str,
    sink: impl Fn(&str) + Send + Sync + 'static,
) -> impl Layer<Inner> {
    TextLayer(sink).with_filter(filter_fn(move |metadata| {
        metadata.target().starts_with(target)
    }))
}

#[cfg(test)]
fn subscriber(sink: impl Fn(&str) + Send + Sync + 'static) -> impl Subscriber {
    Registry::default().with(layer(TARGET, sink))
}

pub(crate) fn init() {
    let env_override = std::env::var("ECLIPTICA_HUD_LOG").ok();
    if !is_file_logging_enabled(build_channel(), env_override.as_deref()) {
        return;
    }
    let _ = tracing::subscriber::set_global_default(
        Registry::default()
            .with(layer(TARGET, |line| append("discord.log", line)))
            .with(layer(MUSIC_TARGET, |line| append("music.log", line))),
    );
}

fn append(name: &str, line: &str) {
    let Some(base) = std::env::var_os("APPDATA") else {
        return;
    };
    let path = PathBuf::from(base).join("EclipticaHUD").join(name);
    append_to(&path, line, MAX_BYTES, MAX_BACKUPS);
}

#[cfg(test)]
thread_local! {
    static LOGGED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub(super) fn take_logged() -> Vec<String> {
    static CAPTURE: std::sync::Once = std::sync::Once::new();
    CAPTURE.call_once(|| {
        let _ = tracing::subscriber::set_global_default(subscriber(|line| {
            LOGGED.with(|logged| logged.borrow_mut().push(line.to_string()));
        }));
    });
    LOGGED.with(|logged| std::mem::take(&mut *logged.borrow_mut()))
}
