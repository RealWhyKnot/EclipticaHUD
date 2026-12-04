use super::tests::{Stress, frame, log_view, pane, party_row, png, sample_party, stress_party};
use super::*;
use crate::discord::Link;
use crate::game::state::GameState;
use crate::hud::flags::Flag;
use crate::hud::timeline::{self, Filter};
use crate::update::Badge;

mod main_pages;
mod party_pages;

use main_pages::main_states;
use party_pages::party_states;

fn line(seconds: u64, message: &str) -> String {
    format!(
        "2026.10.22 {:02}:{:02}:{:02} Debug      -  {message}",
        16 + seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

pub(super) fn tour_game_state(is_you: bool, secs: u64) -> (GameState, u64) {
    let mut game_state = GameState::default();
    let mut feed = |seconds: u64, message: &str| {
        game_state.feed(&line(seconds, message));
    };
    feed(0, "User Authenticated: Me (Alt) (usr_1)");
    feed(0, "[Behaviour] Joining wrld_1:1~hidden(usr_1)~region(use)");
    feed(0, "[Behaviour] OnPlayerJoined Me (Alt) (usr_1)");
    feed(0, "[Behaviour] OnPlayerJoined Be\u{430}r (Hands) (usr_2)");
    feed(0, "[Behaviour] OnPlayerJoined Sora (usr_3)");
    feed(
        0,
        "ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade",
    );
    feed(
        1,
        "ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.4",
    );
    for seconds in 2..40 {
        feed(
            seconds,
            &format!("Dealing {} STRIKE damage", 900 + seconds * 37 % 400),
        );
        if seconds % 4 == 0 {
            feed(
                seconds,
                "damage has been taken: 140, from source: (Kakarot) attack_Kick",
            );
        }
    }
    feed(40, "Boss Kakarot dead, personal damage dealt: ");
    feed(
        44,
        "ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.7 as class: Blade",
    );
    feed(
        46,
        "ECLIPTICA - now fighting boss: Hakli(Clone) on phase: 0.7",
    );
    for seconds in 47..46 + secs {
        feed(
            seconds,
            &format!("Dealing {} STRIKE damage", 700 + seconds * 53 % 600),
        );
        if seconds % 3 == 0 {
            feed(
                seconds,
                "damage has been taken: 95, from source: (Hakli) Edge Sweep",
            );
        }
        if seconds % 7 == 0 {
            feed(
                seconds,
                "damage has been taken: 210, from source: (Gildhorn) Rock Slam",
            );
        }
    }
    let who = if is_you {
        "Me (Alt)"
    } else {
        "Be\u{430}r (Hands)"
    };
    feed(
        46 + secs,
        &format!("ownership of Hakli transferred to {who}"),
    );
    let now = crate::game::event::split_line(&line(46 + secs, "x"))
        .unwrap()
        .timestamp;
    (game_state, now)
}

fn intermission_game_state() -> (GameState, u64) {
    let mut game_state = GameState::default();
    let mut feed = |seconds: u64, message: &str| {
        game_state.feed(&line(seconds, message));
    };
    feed(0, "User Authenticated: Me (Alt) (usr_1)");
    feed(0, "[Behaviour] Joining wrld_1:1~hidden(usr_1)~region(use)");
    feed(
        0,
        "ECLIPTICA - now in stage: Stage_OuterHeven on phase: 0.4 as class: Blade",
    );
    feed(
        1,
        "ECLIPTICA - now fighting boss: Kakarot(Clone) on phase: 0.4",
    );
    for seconds in 2..40 {
        feed(
            seconds,
            &format!("Dealing {} STRIKE damage", 900 + seconds * 37 % 400),
        );
    }
    feed(40, "Boss Kakarot dead, personal damage dealt: ");
    feed(40, "STRIKE DMG: 900");
    feed(40, "NON-STRIKE DMG: 0");
    feed(44, "ECLIPTICA - now in intermission");
    let now = crate::game::event::split_line(&line(50, "x"))
        .unwrap()
        .timestamp;
    (game_state, now)
}

fn output_directory() -> std::path::PathBuf {
    let tag = std::env::var("EHUD_TOUR").unwrap_or_else(|_| "after".to_string());
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("ui-tour")
        .join(tag);
    std::fs::create_dir_all(&directory).unwrap();
    directory
}

pub(super) fn save(renderer: &Renderer, name: &str) {
    let (width, height) = (
        renderer.width.cast_unsigned(),
        renderer.height.cast_unsigned(),
    );
    // SAFETY: `bits` points at the DIB section's width * height * 4 bytes, which live as long as the renderer.
    let pixels = unsafe {
        std::slice::from_raw_parts(renderer.bits, crate::numeric::to_usize(width * height * 4))
    };
    let mut rgb = Vec::with_capacity(crate::numeric::to_usize(width * height * 3));
    for pixel in pixels.chunks(4) {
        rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
    }
    std::fs::write(
        output_directory().join(format!("{name}.png")),
        png(width, height, &rgb),
    )
    .unwrap();
}

fn history_game_state(stages: u64) -> GameState {
    let mut game_state = GameState::default();
    let mut feed = |seconds: u64, message: &str| {
        game_state.feed(&line(seconds, message));
    };
    feed(0, "User Authenticated: Me (Alt) (usr_1)");
    feed(0, "[Behaviour] Joining wrld_1:1~hidden(usr_1)~region(use)");
    for stage in 0..stages {
        let (start, phase) = (stage * 130, if stage % 2 == 0 { "0.2" } else { "0.6" });
        let (boss, hit) = if stage % 2 == 0 {
            ("Kakarot", "(Kakarot) attack_Kick")
        } else {
            ("Hakli", "(Hakli) Edge Sweep")
        };
        feed(
            start,
            &format!(
                "ECLIPTICA - now in stage: Stage_OuterHeven on phase: {phase} as class: Blade"
            ),
        );
        for seconds in start + 1..start + 70 {
            feed(
                seconds,
                &format!("Dealing {} STRIKE damage", 300 + seconds * 41 % 500),
            );
            if seconds % 5 == 0 {
                feed(
                    seconds,
                    "damage has been taken: 80, from source: (Gildhorn) Rock Slam",
                );
            }
        }
        feed(
            start + 72,
            &format!("ECLIPTICA - now fighting boss: {boss}(Clone) on phase: {phase}"),
        );
        for seconds in start + 73..start + 120 {
            feed(
                seconds,
                &format!("Dealing {} STRIKE damage", 900 + seconds * 37 % 400),
            );
            if seconds % 4 == 0 {
                feed(
                    seconds,
                    &format!("damage has been taken: 140, from source: {hit}"),
                );
            }
        }
        feed(
            start + 120,
            &format!("Boss {boss} dead, personal damage dealt: "),
        );
    }
    game_state
}

fn stage_game_state(kind: u8) -> GameState {
    match kind {
        0 => tour_game_state(false, 60).0,
        1 => tour_game_state(true, 60).0,
        3 => intermission_game_state().0,
        7 => history_game_state(2),
        8 => history_game_state(15),
        9 => {
            let mut game_state = history_game_state(2);
            game_state.feed(&line(
                260,
                "ECLIPTICA - now in stage: Stage_CopiedCity on phase: 0.8 as class: Blade",
            ));
            for seconds in 261..300 {
                game_state.feed(&line(seconds, "Dealing 420 STRIKE damage"));
            }
            game_state
        }
        4..=6 => {
            let mut game_state = tour_game_state(false, 60).0;
            let dead = "Local controller dead, switching off.";
            if kind != 4 {
                game_state.feed(&line(100, dead));
                game_state.feed(&line(103, "Dealing 40 STRIKE damage"));
            }
            if kind != 6 {
                game_state.feed(&line(106, dead));
            }
            game_state
        }
        _ => GameState::default(),
    }
}

#[test]
#[ignore = "writes images for review"]
fn write_ui_tour() {
    for dpi in [96, 192] {
        let suffix = if dpi == 96 { "" } else { "@2x" };
        for (name, kind, frame) in main_states() {
            let game_state = stage_game_state(kind);
            let mut renderer = Renderer::for_main(dpi, frame.flags.has(Flag::Music));
            renderer.draw_main(&game_state, &frame);
            save(&renderer, &format!("{name}{suffix}"));
        }
        let (game_state, _) = tour_game_state(false, 60);
        let source = timeline::live(&game_state);
        let mut renderer = Renderer::new(dpi, LOG_WIDTH, LOG_HEIGHT);
        renderer.draw_log(source, &log_view(Filter::All));
        save(&renderer, &format!("log_all{suffix}"));
        let mut renderer = Renderer::new(dpi, LOG_WIDTH, LOG_HEIGHT);
        renderer.draw_log(None, &log_view(Filter::All));
        save(&renderer, &format!("log_empty{suffix}"));
        for (name, party_pane) in party_states() {
            for is_vr in [false, true] {
                let mut renderer = Renderer::new(dpi, PARTY_WIDTH, PARTY_HEIGHT);
                renderer.draw_party(&PartyView {
                    pane: &party_pane,
                    hover: None,
                    pressed: None,
                    tip: None,
                    is_vr,
                    is_copied: false,
                });
                let tag = if is_vr { "_vr" } else { "" };
                save(&renderer, &format!("party_{name}{tag}{suffix}"));
            }
        }
        let party_pane = pane(sample_party());
        let mut renderer = Renderer::new(dpi, PARTY_WIDTH, PARTY_HEIGHT);
        renderer.draw_party(&PartyView {
            pane: &party_pane,
            hover: Some(PartyHit::Toggle),
            pressed: None,
            tip: Some(PartyHit::Toggle),
            is_vr: false,
            is_copied: false,
        });
        save(&renderer, &format!("party_hover_toggle{suffix}"));
        let party_pane = PartyPane {
            rows: Vec::new(),
            fight: None,
            link: crate::relay::Link::Taken,
            ..pane(Vec::new())
        };
        let mut renderer = Renderer::new(dpi, PARTY_WIDTH, PARTY_HEIGHT);
        renderer.draw_party(&PartyView {
            pane: &party_pane,
            hover: Some(PartyHit::Status),
            pressed: None,
            tip: Some(PartyHit::Status),
            is_vr: false,
            is_copied: false,
        });
        save(&renderer, &format!("party_taken_tip{suffix}"));
    }
}
