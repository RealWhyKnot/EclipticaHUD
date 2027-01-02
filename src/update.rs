pub(crate) use crate::json::{json_object_slice, json_str};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(crate) const VERSION: &str = match option_env!("EHUD_VERSION") {
    Some(version) => version,
    None => "dev",
};
pub(crate) const REPOSITORY: &str = "RealWhyKnot/EclipticaHUD";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CHECK_RETRY_SECS: [u64; 4] = [10, 60, 300, 900];
const FETCH_RETRY_SECS: [u64; 3] = [5, 20, 60];
const CAPTURE_TIMEOUT: Duration = Duration::from_secs(30);
const HASH_TIMEOUT: Duration = Duration::from_secs(60);
const FETCH_TIMEOUT: Duration = Duration::from_secs(615);
const POLL_STEP: Duration = Duration::from_millis(25);

type Version = [u64; 4];

pub(crate) struct UpdateInfo {
    pub tag: String,
    url: String,
    digest: String,
}

enum Status {
    Idle,
    Available(UpdateInfo),
    Installing(String),
    Restart(String),
    Failed(UpdateInfo),
}

static STATUS: Mutex<Status> = Mutex::new(Status::Idle);
static SKIPPED: Mutex<Option<String>> = Mutex::new(None);
static ANNOUNCED: Mutex<Option<Version>> = Mutex::new(None);

#[derive(Clone, PartialEq, Default)]
pub(crate) enum Badge {
    #[default]
    None,
    Ready(String),
    Installing(String),
    Failed(String),
}

fn lock<Value>(mutex: &Mutex<Value>) -> std::sync::MutexGuard<'_, Value> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn status() -> std::sync::MutexGuard<'static, Status> {
    lock(&STATUS)
}

pub(crate) fn badge() -> Badge {
    match &*status() {
        Status::Idle => Badge::None,
        Status::Available(info) => Badge::Ready(info.tag.clone()),
        Status::Installing(tag) | Status::Restart(tag) => Badge::Installing(tag.clone()),
        Status::Failed(info) => Badge::Failed(info.tag.clone()),
    }
}

pub(crate) fn is_restart_pending() -> bool {
    matches!(*status(), Status::Restart(_))
}

pub(crate) fn cleanup_old() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(exe.with_extension("exe.old"));
    }
}

pub(crate) fn spawn_check(skipped: Option<String>) {
    if parse_version(VERSION).is_none() {
        return;
    }
    *lock(&SKIPPED) = skipped;
    spawn_lookup(check);
}

pub(crate) fn announce(tag: &str) {
    let (Some(own), Some(announced)) = (parse_version(VERSION), parse_version(tag)) else {
        return;
    };
    let mut known = lock(&ANNOUNCED);
    if !is_news(announced, own, *known) {
        return;
    }
    *known = Some(announced);
    drop(known);
    spawn_lookup(move || {
        check()?
            .filter(|info| parse_version(&info.tag) >= Some(announced))
            .map(Some)
            .ok_or(())
    });
}

fn is_news(announced: Version, own: Version, known: Option<Version>) -> bool {
    announced > own && known.is_none_or(|version| announced > version)
}

fn spawn_lookup(lookup: impl FnMut() -> Result<Option<UpdateInfo>, ()> + Send + 'static) {
    let _ = std::thread::Builder::new()
        .name("update".into())
        .spawn(move || {
            let Ok(Some(info)) = retry(&CHECK_RETRY_SECS, std::thread::sleep, lookup) else {
                return;
            };
            let mut known = lock(&ANNOUNCED);
            *known = (*known).max(parse_version(&info.tag));
            drop(known);
            if lock(&SKIPPED).as_ref() != Some(&info.tag) {
                offer(&mut status(), info);
            }
        });
}

fn offer(current: &mut Status, info: UpdateInfo) {
    let is_open = match current {
        Status::Idle => true,
        Status::Available(known) | Status::Failed(known) => {
            parse_version(&info.tag) > parse_version(&known.tag)
        }
        Status::Installing(_) | Status::Restart(_) => false,
    };
    if is_open {
        *current = Status::Available(info);
    }
}

pub(crate) fn spawn_install() {
    let mut current = status();
    let (next, info) = match std::mem::replace(&mut *current, Status::Idle) {
        Status::Available(available) | Status::Failed(available) => {
            (Status::Installing(available.tag.clone()), Some(available))
        }
        other => (other, None),
    };
    *current = next;
    drop(current);
    let Some(info) = info else {
        return;
    };
    std::thread::spawn(move || {
        let done = install(&info);
        *status() = if done {
            Status::Restart(info.tag)
        } else {
            Status::Failed(info)
        };
    });
}

pub(crate) fn skip() -> Option<String> {
    let mut current = status();
    match std::mem::replace(&mut *current, Status::Idle) {
        Status::Available(info) | Status::Failed(info) => {
            *lock(&SKIPPED) = Some(info.tag.clone());
            Some(info.tag)
        }
        other => {
            *current = other;
            None
        }
    }
}

pub(crate) fn relaunch() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).spawn();
    }
}

fn retry<Out>(
    delays: &[u64],
    mut sleep: impl FnMut(Duration),
    mut operation: impl FnMut() -> Result<Out, ()>,
) -> Result<Out, ()> {
    for &secs in delays {
        if let Ok(value) = operation() {
            return Ok(value);
        }
        sleep(Duration::from_secs(secs));
    }
    operation()
}

fn check() -> Result<Option<UpdateInfo>, ()> {
    let Some(own) = parse_version(VERSION) else {
        return Ok(None);
    };
    let body = run_capture(
        "curl.exe",
        &[
            "-s",
            "--max-time",
            "10",
            "-H",
            "Accept: application/vnd.github+json",
            "-A",
            concat!("EclipticaHUD/", env!("CARGO_PKG_VERSION")),
            &format!("https://api.github.com/repos/{REPOSITORY}/releases/latest"),
        ],
    )
    .ok_or(())?;
    let tag = json_str(&body, "tag_name").ok_or(())?;
    if parse_version(&tag).is_none_or(|version| version <= own) {
        return Ok(None);
    }
    let (url, digest) = pick_executable_asset(&body).ok_or(())?;
    Ok(Some(UpdateInfo { tag, url, digest }))
}

fn fetch(info: &UpdateInfo, temporary_path: &Path) -> Result<(), ()> {
    if !info.url.starts_with("https://") {
        return Err(());
    }
    let mut command = system_command("curl.exe");
    command
        .args([
            "-fsL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-time",
            "600",
            "-o",
        ])
        .arg(temporary_path)
        .arg(&info.url);
    let fetched = status_with_timeout(&mut command, FETCH_TIMEOUT);
    if fetched && sha256(temporary_path).as_deref() == Some(&info.digest.to_ascii_lowercase()) {
        return Ok(());
    }
    let _ = std::fs::remove_file(temporary_path);
    Err(())
}

fn install(info: &UpdateInfo) -> bool {
    if parse_version(&info.tag).is_none() {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let unique = format!(
        "exe.part.{}.{}",
        std::process::id(),
        crate::board::random_hex(8)
    );
    let temporary_path = exe.with_extension(unique);
    if retry(&FETCH_RETRY_SECS, std::thread::sleep, || {
        fetch(info, &temporary_path)
    })
    .is_err()
    {
        let _ = std::fs::remove_file(&temporary_path);
        return false;
    }
    let old = exe.with_extension("exe.old");
    let _ = std::fs::remove_file(&old);
    if std::fs::rename(&exe, &old).is_err() {
        let _ = std::fs::remove_file(&temporary_path);
        return false;
    }
    if std::fs::rename(&temporary_path, &exe).is_err() {
        let _ = std::fs::rename(&old, &exe);
        let _ = std::fs::remove_file(&temporary_path);
        return false;
    }
    true
}

pub(crate) fn system_command(exe: &str) -> Command {
    let path = match std::env::var_os("SystemRoot") {
        Some(root) => PathBuf::from(root).join("System32").join(exe),
        None => PathBuf::from(exe),
    };
    let mut command = Command::new(path);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

fn wait_with_timeout(
    child: &mut std::process::Child,
    timeout: Duration,
) -> Option<std::process::ExitStatus> {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(POLL_STEP),
            Ok(None) | Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn status_with_timeout(command: &mut Command, timeout: Duration) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let Ok(mut child) = command.spawn() else {
        return false;
    };
    wait_with_timeout(&mut child, timeout).is_some_and(|status| status.success())
}

fn capture_with_timeout(command: &mut Command, timeout: Duration) -> Option<String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command.spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        bytes
    });
    let status = wait_with_timeout(&mut child, timeout);
    let bytes = reader.join().ok()?;
    let exit_status = status?;
    if !exit_status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn run_capture(exe: &str, args: &[&str]) -> Option<String> {
    let mut command = system_command(exe);
    command.args(args);
    capture_with_timeout(&mut command, CAPTURE_TIMEOUT)
}

fn sha256(path: &Path) -> Option<String> {
    let mut command = system_command("certutil.exe");
    command.arg("-hashfile").arg(path).arg("SHA256");
    let stdout = capture_with_timeout(&mut command, HASH_TIMEOUT)?;
    stdout
        .split_whitespace()
        .find(|token| {
            token.len() == 64 && token.chars().all(|character| character.is_ascii_hexdigit())
        })
        .map(str::to_ascii_lowercase)
}

fn parse_version(text: &str) -> Option<Version> {
    if text.len() > 64 {
        return None;
    }
    let text = text.trim_start_matches(['v', 'V']);
    let (core, suffix) = match text.split_once('-') {
        Some((core, suffix)) => (core, Some(suffix)),
        None => (text, None),
    };
    if let Some(suffix) = suffix
        && (suffix.is_empty()
            || suffix.contains("..")
            || !suffix
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')))
    {
        return None;
    }
    let mut parts = core.split('.').map(|part| part.parse().ok());
    let version = [
        parts.next()??,
        parts.next()??,
        parts.next()??,
        parts.next()??,
    ];
    if parts.next().is_some() {
        return None;
    }
    Some(version)
}

fn pick_executable_asset(body: &str) -> Option<(String, String)> {
    let assets = crate::json::object_value_slice(body, "assets")?;
    let mut rest = crate::json::trim_start(assets).strip_prefix('[')?;
    loop {
        rest = crate::json::trim_start(rest);
        if rest.starts_with(']') {
            return None;
        }
        let item_len = crate::json::skip_value(rest)?;
        let item = &rest[..item_len];
        if let Some(url_slice) = crate::json::object_value_slice(item, "browser_download_url")
            && let Some((url, _)) = crate::json::parse_string(url_slice)
        {
            let clean_path = url.split(['?', '#']).next().unwrap_or(&url);
            if url.starts_with("https://")
                && std::path::Path::new(clean_path)
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
                && let Some(digest_slice) = crate::json::object_value_slice(item, "digest")
                && let Some((digest, _)) = crate::json::parse_string(digest_slice)
                && let Some(sha) = digest.strip_prefix("sha256:")
            {
                return Some((url, sha.to_string()));
            }
        }
        rest = crate::json::trim_start(&rest[item_len..]).strip_prefix(',')?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_strings_decode_their_escapes() {
        let body = r#"{"action":"resolved","url":"https:\/\/a.example\/x?b=1&c=\"2\"","n":"a\\b"}"#;
        assert_eq!(
            json_str(body, "url").as_deref(),
            Some("https://a.example/x?b=1&c=\"2\"")
        );
        assert_eq!(json_str(body, "n").as_deref(), Some("a\\b"));
        assert_eq!(json_str(body, "action").as_deref(), Some("resolved"));
        assert_eq!(json_str(r#"{"url":"cut"#, "url"), None);
        assert_eq!(json_str(body, "missing"), None);
    }

    #[test]
    fn version_parsing() {
        assert_eq!(parse_version("v2026.9.8.1"), Some([2026, 9, 8, 1]));
        assert_eq!(
            parse_version("2026.12.31.10-beta"),
            Some([2026, 12, 31, 10])
        );
        assert_eq!(parse_version("dev"), None);
        assert_eq!(parse_version("v1.2.3"), None);
        assert_eq!(parse_version("v1.2.3.4.5"), None);
        assert!(parse_version("v2026.9.9.0").unwrap() > parse_version("v2026.9.8.11").unwrap());
    }

    #[test]
    fn an_announcement_is_news_once_and_only_when_newer() {
        let own = [2026, 12, 22, 0];
        assert!(is_news([2026, 12, 22, 1], own, None));
        assert!(!is_news(own, own, None));
        assert!(!is_news([2026, 12, 21, 9], own, None));
        assert!(!is_news([2026, 12, 23, 0], own, Some([2026, 12, 23, 0])));
        assert!(!is_news([2026, 12, 23, 0], own, Some([2026, 12, 24, 0])));
        assert!(is_news([2026, 12, 23, 1], own, Some([2026, 12, 23, 0])));
    }

    #[test]
    fn an_offer_never_disturbs_an_install_or_goes_backwards() {
        let info = |tag: &str| UpdateInfo {
            tag: tag.to_string(),
            url: String::new(),
            digest: String::new(),
        };
        let shown = |status: &Status| match status {
            Status::Idle => "idle".to_string(),
            Status::Available(info) => format!("ready {}", info.tag),
            Status::Failed(info) => format!("failed {}", info.tag),
            Status::Installing(tag) | Status::Restart(tag) => format!("busy {tag}"),
        };
        for (mut before, tag, after) in [
            (Status::Idle, "v2026.12.22.1", "ready v2026.12.22.1"),
            (
                Status::Available(info("v2026.12.22.1")),
                "v2026.12.22.10",
                "ready v2026.12.22.10",
            ),
            (
                Status::Available(info("v2026.12.22.1")),
                "v2026.12.22.0",
                "ready v2026.12.22.1",
            ),
            (
                Status::Failed(info("v2026.12.22.1")),
                "v2026.12.22.1",
                "failed v2026.12.22.1",
            ),
            (
                Status::Failed(info("v2026.12.22.1")),
                "v2026.12.22.2",
                "ready v2026.12.22.2",
            ),
            (
                Status::Installing("v2026.12.22.1".into()),
                "v2026.12.22.2",
                "busy v2026.12.22.1",
            ),
            (
                Status::Restart("v2026.12.22.1".into()),
                "v2026.12.22.2",
                "busy v2026.12.22.1",
            ),
        ] {
            offer(&mut before, info(tag));
            assert_eq!(shown(&before), after);
        }
    }

    #[test]
    fn asset_picking() {
        let body = concat!(
            "{\"tag_name\":\"v2026.9.9.1\",\"assets\":[",
            "{\"name\":\"a.sha256\",\"digest\":\"sha256:",
            "aa",
            "\",",
            "\"browser_download_url\":\"https://x/a.sha256\"},",
            "{\"name\":\"ecliptica-hud-2026.9.9.1.exe\",",
            "\"digest\":\"sha256:AB12ab12AB12ab12AB12ab12AB12ab12AB12ab12AB12ab12AB12ab12AB12ab12\",",
            "\"browser_download_url\":\"https://x/ecliptica-hud-2026.9.9.1.exe\"}]}"
        );
        assert_eq!(json_str(body, "tag_name").as_deref(), Some("v2026.9.9.1"));
        let (url, sha) = pick_executable_asset(body).unwrap();
        assert_eq!(url, "https://x/ecliptica-hud-2026.9.9.1.exe");
        assert_eq!(
            sha,
            "AB12ab12AB12ab12AB12ab12AB12ab12AB12ab12AB12ab12AB12ab12AB12ab12"
        );
    }

    #[test]
    fn retry_backs_off_until_success() {
        let mut slept = Vec::new();
        let mut calls = 0;
        let out = retry(
            &[1, 2, 3],
            |delay| slept.push(delay.as_secs()),
            || {
                calls += 1;
                if calls < 3 { Err(()) } else { Ok(calls) }
            },
        );
        assert_eq!(out, Ok(3));
        assert_eq!(slept, [1, 2]);
    }

    #[test]
    fn retry_stops_after_the_last_attempt() {
        let mut slept = Vec::new();
        let mut calls = 0;
        let out: Result<(), ()> = retry(
            &[1, 2],
            |delay| slept.push(delay.as_secs()),
            || {
                calls += 1;
                Err(())
            },
        );
        assert_eq!(out, Err(()));
        assert_eq!(calls, 3);
        assert_eq!(slept, [1, 2]);
    }

    #[test]
    fn retry_does_not_wait_on_first_success() {
        let mut slept = 0;
        let out = retry(&CHECK_RETRY_SECS, |_| slept += 1, || Ok(7));
        assert_eq!(out, Ok(7));
        assert_eq!(slept, 0);
    }

    #[test]
    fn asset_picking_refuses_without_digest() {
        let body = concat!(
            "{\"assets\":[{\"name\":\"e.exe\",\"digest\":null,",
            "\"browser_download_url\":\"https://x/e.exe\"}]}"
        );
        assert_eq!(pick_executable_asset(body), None);
    }

    #[test]
    fn capture_with_timeout_returns_stdout_and_kills_slow_child() {
        let mut fast = system_command("cmd.exe");
        fast.args(["/C", "echo", "ready"]);
        let output = capture_with_timeout(&mut fast, Duration::from_secs(5)).expect("fast command");
        assert_eq!(output.trim(), "ready");

        let mut failing = system_command("cmd.exe");
        failing.args(["/C", "exit", "1"]);
        assert_eq!(
            capture_with_timeout(&mut failing, Duration::from_secs(5)),
            None
        );

        let started = Instant::now();
        let mut slow = system_command("ping.exe");
        slow.args(["-n", "10", "127.0.0.1"]);
        assert_eq!(
            capture_with_timeout(&mut slow, Duration::from_millis(150)),
            None
        );
        assert!(started.elapsed() < Duration::from_secs(3));

        let mut ok_status = system_command("cmd.exe");
        ok_status.args(["/C", "exit", "0"]);
        assert!(status_with_timeout(&mut ok_status, Duration::from_secs(5)));

        let mut slow_status = system_command("ping.exe");
        slow_status.args(["-n", "10", "127.0.0.1"]);
        assert!(!status_with_timeout(
            &mut slow_status,
            Duration::from_millis(150)
        ));
    }
}
