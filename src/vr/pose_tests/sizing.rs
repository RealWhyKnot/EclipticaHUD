use super::*;

#[test]
fn chosen_width_wins_the_width_sweep() {
    for (place, width, tilt, spin) in [
        (
            Place::Back,
            BACK_WIDTH_METERS,
            BACK_TILT_DEGREES,
            BACK_SPIN_DEGREES,
        ),
        (
            Place::Inside,
            INSIDE_WIDTH_METERS,
            INSIDE_TILT_DEGREES,
            INSIDE_SPIN_DEGREES,
        ),
    ] {
        let arms = arms_for(place);
        let chosen = fit(place, &arms, width, tilt, spin).score();
        let mut best = (0.0f32, f32::MIN);
        for step in 0..=24 {
            let swept_width = 0.08 + crate::numeric::to_f32(step) * 0.01;
            let score = best_angles(place, &arms, swept_width, 3, None).2.score();
            if score > best.1 {
                best = (swept_width, score);
            }
        }
        assert!(
            best.0 > 0.085 && best.0 < 0.315,
            "{place:?} edge {}",
            best.0
        );
        assert!(
            (best.0 - width).abs() <= 0.0101,
            "{place:?} sweep {} chosen {width}",
            best.0
        );
        assert!(chosen >= best.1 - 1e-3, "{place:?} {chosen} < {}", best.1);
    }
}

#[test]
fn full_panel_keeps_to_the_forearm_and_off_the_face() {
    for (place, width, tilt, spin) in [
        (
            Place::Back,
            BACK_WIDTH_METERS,
            BACK_TILT_DEGREES,
            BACK_SPIN_DEGREES,
        ),
        (
            Place::Inside,
            INSIDE_WIDTH_METERS,
            INSIDE_TILT_DEGREES,
            INSIDE_SPIN_DEGREES,
        ),
    ] {
        let result = fit(place, &arms_for(place), width, tilt, spin);
        assert!(
            result.forearm < FOREARM_METERS + 0.002,
            "{place:?} {result:?}"
        );
        assert!(result.eye_meters > EYE_MIN_METERS, "{place:?} {result:?}");
        assert!(
            result.facing < LIMIT_DEGREES && result.roll < LIMIT_DEGREES,
            "{place:?} {result:?}"
        );
        assert!(result.text_degrees > 0.4, "{place:?} {result:?}");
    }
}

#[test]
fn new_widths_ignore_the_desktop_scale_and_old_keeps_it() {
    for scale in [0.5f32, 1.0, 2.0] {
        assert_eq!(panel_width(Place::Old, 0.28 * scale), 0.28 * scale);
        assert_eq!(panel_width(Place::Back, 0.28 * scale), BACK_WIDTH_METERS);
        assert_eq!(
            panel_width(Place::Inside, 0.28 * scale),
            INSIDE_WIDTH_METERS
        );
    }
}

#[test]
#[ignore = "prints numbers for review"]
fn print_width_sweep() {
    let mut out = String::new();
    for place in [Place::Back, Place::Inside] {
        let arms = arms_for(place);
        let old = fit_world(&arms, FULL, |world| {
            let grip = component(TOUCH_GRIP.0, TOUCH_GRIP.1);
            multiply(&multiply(world, &invert(&grip)), &OLD_TRANSFORM)
        });
        let _ = writeln!(
            out,
            "{place:?} poses, old transform at 0.28 m\t{old:?}\tmargins {:?}",
            old.margins()
        );
        let mut best: Option<(f32, f32, f32, Fit)> = None;
        let mut width = 0.08f32;
        while width <= 0.3201 {
            let (tilt, spin, fit) = best_angles(place, &arms, width, 3, None);
            let margins = fit.margins();
            let _ = writeln!(
                out,
                "{place:?}\tw {width:.3}\ttilt {tilt}\tspin {spin}\tfacing {:.1}\troll {:.1}\ttext {:.2} deg\tforearm {:.3} m\tview {:.1} deg\teye {:.3} m\tmargins {:.2} {:.2} {:.2} {:.2} {:.2}\tscore {:.3}",
                fit.facing,
                fit.roll,
                fit.text_degrees,
                fit.forearm,
                fit.view_degrees,
                fit.eye_meters,
                margins[0],
                margins[1],
                margins[2],
                margins[3],
                margins[4],
                fit.score()
            );
            if best
                .as_ref()
                .is_none_or(|other| fit.score() > other.3.score())
            {
                best = Some((width, tilt, spin, fit));
            }
            width += 0.01;
        }
        let (best_width, best_tilt, best_spin, _) = best.unwrap();
        let mut fine: Option<(f32, f32, f32, Fit)> = None;
        let mut width = best_width - 0.01;
        while width <= best_width + 0.0101 {
            let (tilt, spin, fit) =
                best_angles(place, &arms, width, 1, Some((best_tilt, best_spin, 4)));
            if fine
                .as_ref()
                .is_none_or(|other| fit.score() > other.3.score())
            {
                fine = Some((width, tilt, spin, fit));
            }
            width += 0.0025;
        }
        let (width, tilt, spin, fit) = fine.unwrap();
        let _ = writeln!(
            out,
            "{place:?} best\tw {width:.4}\ttilt {tilt}\tspin {spin}\t{fit:?}\tmargins {:?}\tscore {:.3}",
            fit.margins(),
            fit.score()
        );
    }
    crate::console::say(format_args!("{out}"));
    if let Some(directory) = std::env::var_os("EHUD_VR_OUT") {
        std::fs::write(
            std::path::Path::new(&directory).join("width_sweep.txt"),
            out,
        )
        .unwrap();
    }
}

#[test]
fn party_panel_stays_off_the_arm_and_hand() {
    for place in [Place::Back, Place::Inside] {
        for hand in [Hand::Left, Hand::Right] {
            let result = party_fit(place, hand, |main, size| {
                let party_size = (size.0, size.0 * PARTY_ASPECT);
                party(
                    main,
                    place,
                    hand,
                    size,
                    party_size,
                    SIDE_GAP_METERS * size.0 / 0.28,
                )
            });
            assert!(result.clear_meters > 0.05, "{place:?} {hand:?} {result:?}");
            assert!(
                result.reach.1 < FOREARM_METERS,
                "{place:?} {hand:?} {result:?}"
            );
            assert!(
                result.eye_meters > EYE_MIN_METERS,
                "{place:?} {hand:?} {result:?}"
            );
        }
    }
}

#[test]
#[ignore = "prints numbers for review"]
fn print_party_options() {
    let mut out = String::new();
    for place in [Place::Back, Place::Inside] {
        for index in 0..4 {
            let mut label = "";
            let result = party_fit(place, Hand::Left, |main, size| {
                let (option_label, placement) = party_options(main, size)[index];
                label = option_label;
                placement
            });
            let _ = writeln!(
                out,
                "{place:?}\t{label}\tfacing {:.1}\toff the main view centre {:.1} deg\teye {:.3} m\treach along forearm {:.3}..{:.3} m\tclear of arm and hand {:.3} m",
                result.facing,
                result.off_degrees,
                result.eye_meters,
                result.reach.0,
                result.reach.1,
                result.clear_meters
            );
        }
    }
    crate::console::say(format_args!("{out}"));
    if let Some(directory) = std::env::var_os("EHUD_VR_OUT") {
        std::fs::write(
            std::path::Path::new(&directory).join("party_options.txt"),
            out,
        )
        .unwrap();
    }
}

#[test]
#[ignore = "writes a file for review"]
fn write_geometry_json() {
    let Some(directory) = std::env::var_os("EHUD_VR_OUT") else {
        return;
    };
    let mut parts = Vec::new();
    for (label, place, arm, size) in [
        ("old_watch", Place::Old, WATCH, FULL),
        ("old_face", Place::Old, FACE, FULL),
        ("back_watch", Place::Back, WATCH, BACK),
        ("inside_face", Place::Inside, FACE, INSIDE),
    ] {
        let natural = natural_roll(arm);
        let panel = panel_world(place, Hand::Left, TOUCH_GRIP, arm, natural, size);
        let grip = grip_world(arm, Hand::Left, natural, FOREARM_TILT_DEGREES);
        let forearm_direction = normalized(arm.forearm);
        let seen = view(&panel);
        let corner_texts: Vec<String> = corners(&panel, size)
            .iter()
            .map(|corner| format_vector(*corner))
            .collect();
        let party_size = (size.0, size.0 * PARTY_ASPECT);
        let side = party(
            &panel,
            place,
            Hand::Left,
            size,
            party_size,
            SIDE_GAP_METERS * size.0 / 0.28,
        );
        let party_corner_texts: Vec<String> = corners(&side, party_size)
            .iter()
            .map(|corner| format_vector(*corner))
            .collect();
        parts.push(format!(
            "\"{label}\":{{\"arm\":\"{}\",\"wrist\":{},\"elbow\":{},\"knuckles\":{},\"dorsal\":{},\"grip\":{},\"corners\":[{}],\"party\":[{}],\"shoulder\":{},\"center\":{},\"normal\":{},\"right\":{},\"up\":{},\"facing\":{:.1},\"roll\":{:.1},\"dist\":{:.3},\"w\":{},\"h\":{}}}",
            arm.name,
            format_vector(arm.wrist),
            format_vector(add(arm.wrist, scale(forearm_direction, 0.26))),
            format_vector(subtract(arm.wrist, scale(forearm_direction, 0.09))),
            format_vector(back_normal(arm, natural)),
            format_vector(origin(&grip)),
            corner_texts.join(","),
            party_corner_texts.join(","),
            format_vector(SHOULDER),
            format_vector(origin(&panel)),
            format_vector(axis(&panel, 2)),
            format_vector(axis(&panel, 0)),
            format_vector(axis(&panel, 1)),
            seen.facing,
            seen.roll,
            seen.dist,
            size.0,
            size.1
        ));
    }
    let json = format!("{{\"eye\":{},{}}}", format_vector(EYE), parts.join(","));
    std::fs::write(std::path::Path::new(&directory).join("geometry.json"), json).unwrap();
}
