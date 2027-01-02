use super::Engine;
use super::com;
use super::decode;
use super::director;
use super::fetch;
use super::library;
use super::output::{self, Command};
use super::pcm;
use super::status::Status;
use super::tracks;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

const CHECK_START_LIMIT: Duration = Duration::from_secs(30);
const CHECK_POLL: Duration = Duration::from_millis(1);

fn check_track(directory: &Path, track: tracks::Track) {
    let was_cached = fetch::cached_ready(directory, track.id).is_some();
    let asked = Instant::now();
    let path = match fetch::fetch(directory, track.id, &fetch::Cancel::default()) {
        Ok(path) => path,
        Err(error) => {
            crate::console::complain(format_args!("{}: fetch failed: {error}", track.id));
            return;
        }
    };
    let bytes = std::fs::metadata(&path).map_or(0, |metadata| metadata.len());
    let clip = pcm::Clip::default();
    let mut first_audio = None;
    let filled = library::fill(
        directory,
        path,
        track,
        &clip,
        || true,
        || first_audio = Some(asked.elapsed()),
    );
    let (secs, loop_start, loop_start_secs) = {
        let body = clip.read();
        (body.secs(), body.loop_start(), body.loop_start_secs())
    };
    match filled {
        Ok(()) => crate::console::say(format_args!(
            "{} (start={}ms): {bytes} bytes, {secs:.2} s, loop_start {loop_start_secs:.2} s (frame {loop_start}), {}, first audio after {} ms, all decoded after {:.2} s",
            track.id,
            track.start_ms,
            if was_cached {
                "from cache"
            } else {
                "downloaded"
            },
            first_audio.map_or(0, |elapsed| elapsed.as_millis()),
            asked.elapsed().as_secs_f32()
        )),
        Err(error) => crate::console::complain(format_args!("{}: {error}", track.id)),
    }
}

fn check_start(track: tracks::Track) {
    let status = Arc::new(Status::default());
    let (engine, _threads) = match Engine::spawn(&status) {
        Ok(spawned) => spawned,
        Err(error) => {
            crate::console::complain(format_args!("music threads didn't start: {error}"));
            return;
        }
    };
    let _ = engine.audio.send(Command::Gain(0.0));
    let asked = Instant::now();
    let _ = engine.audio.send(Command::Want(director::Cue::new(
        track,
        director::FADE_IN_MS,
    )));
    while !status.has_played() && !status.is_failing() && asked.elapsed() < CHECK_START_LIMIT {
        std::thread::sleep(CHECK_POLL);
    }
    if status.has_played() {
        crate::console::say(format_args!(
            "{} (start={}ms): first audio frame reached the output {} ms after the request (muted)",
            track.id,
            track.start_ms,
            asked.elapsed().as_millis()
        ));
    } else {
        crate::console::complain(format_args!(
            "{}: music didn't start within {} s",
            track.id,
            CHECK_START_LIMIT.as_secs()
        ));
    }
}

fn resolve_check_tracks(args: impl Iterator<Item = String>) -> Vec<tracks::Track> {
    let wanted: Vec<String> = args.collect();
    if wanted.is_empty() {
        return [tracks::track_for("Corus", 1), tracks::track_for("Corus", 2)]
            .into_iter()
            .flatten()
            .collect();
    }
    let mut out = Vec::new();
    let mut index = 0;
    while index < wanted.len() {
        let argument = &wanted[index];
        if let Some(track) = tracks::named(argument) {
            out.push(track);
            index += 1;
        } else if let Some(track) = tracks::track_by_id(argument) {
            out.push(track);
            index += 1;
        } else if let Some((boss, phase_text)) = argument.split_once(':')
            && let Ok(phase) = phase_text.parse::<u32>()
            && let Some(track) = tracks::track_for(boss, phase)
        {
            out.push(track);
            index += 1;
        } else if index + 1 < wanted.len()
            && let Ok(phase) = wanted[index + 1].parse::<u32>()
            && let Some(track) = tracks::track_for(argument, phase)
        {
            out.push(track);
            index += 2;
        } else {
            if let Some(track) = tracks::track_for(
                crate::game::run::base_name(argument),
                crate::game::run::phase_number(argument),
            ) {
                out.push(track);
            }
            index += 1;
        }
    }
    out
}

pub(crate) fn check(args: impl Iterator<Item = String>) {
    let list = resolve_check_tracks(args);
    let _apartment = com::Apartment::enter();
    let Some(directory) = fetch::cache_directory() else {
        crate::console::complain(format_args!("no APPDATA folder"));
        return;
    };
    match decode::MediaFoundation::start() {
        Ok(_media) => {
            for track in &list {
                check_track(&directory, *track);
            }
        }
        Err(error) => crate::console::complain(format_args!("decoder: {error}")),
    }
    match output::probe_device() {
        Ok(frames) => crate::console::say(format_args!("audio output ok, {frames} frame buffer")),
        Err(error) => crate::console::complain(format_args!("audio output: {error}")),
    }
    if let Some(track) = list.first() {
        check_start(*track);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_check_tracks_supports_ids_boss_phases_and_named_zones() {
        let resolved = resolve_check_tracks(
            [
                "j4xCb_OU_lM",
                "Corus:2",
                "JimBringerPhase3",
                "Corus",
                "1",
                "Lobby",
                "intermission",
                "BRINGER",
                "jim-ending",
                "End-Of-Time",
            ]
            .into_iter()
            .map(String::from),
        );
        assert_eq!(
            resolved,
            vec![
                tracks::track_for("JimBringer", 1).expect("Jim P1"),
                tracks::track_for("Corus", 2).expect("Corus P2"),
                tracks::track_for("JimBringer", 3).expect("Jim P3"),
                tracks::track_for("Corus", 1).expect("Corus P1"),
                tracks::lobby(),
                tracks::intermission()[0],
                tracks::bringer_desert(),
                tracks::jim_ending(),
                tracks::end_of_time(),
            ]
        );
    }
}
