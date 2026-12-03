use super::*;

#[test]
fn every_transform_is_a_proper_rotation() {
    for place in [Place::Old, Place::Back, Place::Inside] {
        for hand in [Hand::Left, Hand::Right] {
            for (_, family) in FAMILIES {
                let grip = for_hand(&component(family.0, family.1), hand);
                assert_rigid(&grip);
                for size in [FULL, BACK, INSIDE] {
                    assert_rigid(&overlay_transform(place, hand, &grip, size.0, size.1));
                }
            }
        }
    }
}

#[test]
fn component_rotation_matches_the_render_model_meshes() {
    let grip = component(TOUCH_GRIP.0, TOUCH_GRIP.1);
    let up_handle = scale(axis(&grip, 2), -1.0);
    assert!((up_handle[1] - 20.6f32.to_radians().sin()).abs() < 1e-4);
    assert!((up_handle[2] + 20.6f32.to_radians().cos()).abs() < 1e-4);
    let back = invert(&grip);
    let round_trip = point(&back, point(&grip, [0.01, 0.02, 0.03]));
    assert!(
        subtract(round_trip, [0.01, 0.02, 0.03])
            .iter()
            .all(|delta| delta.abs() < 1e-5)
    );
}

#[test]
fn old_panel_cannot_face_the_eye_from_a_watch_check() {
    for hand in [Hand::Left, Hand::Right] {
        for (name, family) in FAMILIES {
            for arm in [WATCH, WATCH_HIGH, WATCH_LOW] {
                let result = case(Place::Old, hand, family, arm, FULL);
                assert!(
                    result.natural.facing > 80.0,
                    "{name} {} natural {}",
                    arm.name,
                    result.natural.facing
                );
                assert!(
                    result.best_facing > 50.0,
                    "{name} {} best {}",
                    arm.name,
                    result.best_facing
                );
            }
        }
    }
}

#[test]
fn back_panel_faces_the_eye_from_a_watch_check() {
    for hand in [Hand::Left, Hand::Right] {
        for (name, family) in FAMILIES {
            for arm in WATCHES {
                let result = case(Place::Back, hand, family, arm, BACK);
                assert!(
                    result.natural.facing < LIMIT_DEGREES,
                    "{name} {} {}",
                    arm.name,
                    result.natural.facing
                );
                assert!(
                    result.natural.roll.abs() < LIMIT_DEGREES,
                    "{name} {} roll {}",
                    arm.name,
                    result.natural.roll
                );
                assert!(
                    result.best_roll_delta.abs() < LIMIT_DEGREES,
                    "{name} {}",
                    arm.name
                );
            }
        }
    }
}

#[test]
fn inside_panel_faces_the_eye_with_the_palm_toward_the_face() {
    for hand in [Hand::Left, Hand::Right] {
        for (name, family) in FAMILIES {
            for arm in FACES {
                let result = case(Place::Inside, hand, family, arm, INSIDE);
                assert!(
                    result.natural.facing < LIMIT_DEGREES,
                    "{name} {}",
                    result.natural.facing
                );
                assert!(
                    result.natural.roll.abs() < LIMIT_DEGREES,
                    "{name} roll {}",
                    result.natural.roll
                );
                assert!(result.best_roll_delta.abs() < LIMIT_DEGREES, "{name}");
            }
        }
    }
}

#[test]
fn right_hand_is_the_mirror_of_the_left() {
    for place in [Place::Old, Place::Back, Place::Inside] {
        for (name, family) in FAMILIES {
            for arm in [WATCH, FACE] {
                let left_case = case(place, Hand::Left, family, arm, size_of(place));
                let right_case = case(place, Hand::Right, family, arm, size_of(place));
                assert!(
                    (left_case.natural.facing - right_case.natural.facing).abs() < 0.5,
                    "{name}"
                );
                assert!(
                    (left_case.natural.roll + right_case.natural.roll).abs() < 0.5,
                    "{name}"
                );
                assert!(
                    (left_case.pronation - right_case.pronation).abs() < 0.6,
                    "{name}"
                );
            }
        }
    }
}

#[test]
fn new_placement_does_not_depend_on_the_controller() {
    let natural = natural_roll(WATCH);
    let base = panel_world(Place::Back, Hand::Left, TOUCH_GRIP, WATCH, natural, BACK);
    for (_, family) in FAMILIES {
        let panel = panel_world(Place::Back, Hand::Left, family, WATCH, natural, BACK);
        let delta = subtract(origin(&panel), origin(&base));
        assert!(angle_degrees(axis(&panel, 2), axis(&base, 2)) < 0.05);
        assert!(dot(delta, delta) < 1e-8);
    }
}

#[test]
fn wrong_controller_guess_stays_within_a_few_degrees() {
    let natural = natural_roll(WATCH);
    for (name, real) in FAMILIES {
        let grip = grip_world(WATCH, Hand::Left, natural, FOREARM_TILT_DEGREES);
        let raw = multiply(&grip, &invert(&component(real.0, real.1)));
        let guess = component(TOUCH_GRIP.0, TOUCH_GRIP.1);
        let panel = multiply(
            &raw,
            &overlay_transform(Place::Back, Hand::Left, &guess, BACK.0, BACK.1),
        );
        let seen = view(&panel);
        assert!(seen.facing < 25.0, "{name} {}", seen.facing);
    }
}

#[test]
fn panel_keeps_clear_of_the_wrist_and_off_the_hand() {
    for place in [Place::Back, Place::Inside] {
        for hand in [Hand::Left, Hand::Right] {
            for size in [BACK, INSIDE, FULL] {
                let panel = panel_in_grip(place, hand, size.0, size.1);
                let out = if place == Place::Back {
                    dorsal(hand)
                } else {
                    scale(dorsal(hand), -1.0)
                };
                let mut lowest = f32::MAX;
                let mut nearest = f32::MAX;
                for corner in corners(&panel, size) {
                    let relative = subtract(corner, wrist(hand));
                    lowest = lowest.min(dot(relative, out));
                    nearest = nearest.min(dot(relative, forearm()));
                }
                assert!(
                    (lowest - (SKIN_METERS + CLEAR_METERS)).abs() < 1e-4,
                    "{place:?} {lowest}"
                );
                assert!(
                    (nearest - WRIST_GAP_METERS).abs() < 1e-4,
                    "{place:?} {nearest}"
                );
            }
        }
    }
}

#[test]
fn back_panel_reads_left_to_right_toward_the_hand() {
    for hand in [Hand::Left, Hand::Right] {
        let panel = panel_in_grip_with(Place::Back, hand, BACK.0, BACK.1, 0.0, 0.0);
        let toward_hand = dot(axis(&panel, 0), scale(forearm(), -1.0));
        let want = if hand == Hand::Left { 1.0 } else { -1.0 };
        assert!((toward_hand - want).abs() < 1e-5);
    }
}

#[test]
fn party_panel_keeps_its_old_spot_with_the_old_transform() {
    let main_height = |scale: f32| 0.28 * scale * 640.0 / 360.0;
    let party_height = |scale: f32| 0.28 * scale * 392.0 / 360.0;
    for scale in [0.5f32, 1.0, 1.5, 2.0] {
        let matrix = OLD_TRANSFORM;
        let party_transform = party(
            &matrix,
            Place::Old,
            Hand::Left,
            (0.28 * scale, main_height(scale)),
            (0.28 * scale, party_height(scale)),
            SIDE_GAP_METERS * scale,
        );
        assert!(
            (party_transform[0][3] - 0.30 * scale).abs() < 1e-5,
            "{scale}"
        );
        assert!(
            (party_transform[2][3] - (0.10 + 0.0965 * scale)).abs() < 1e-3,
            "{scale}"
        );
        for row in 0..3 {
            for column in 0..3 {
                assert_eq!(matrix[row][column], party_transform[row][column]);
            }
        }
    }
}

#[test]
#[ignore = "prints numbers for review"]
fn print_comfort_table() {
    let mut out = String::new();
    let arms = [WATCH, WATCH_HIGH, WATCH_LOW, FACE, FACE_LOW];
    for (place, size) in [
        (Place::Old, FULL),
        (Place::Back, BACK),
        (Place::Inside, INSIDE),
    ] {
        for (name, family) in FAMILIES {
            for arm in arms {
                for hand in [Hand::Left, Hand::Right] {
                    let result = case(place, hand, family, arm, size);
                    let _ = writeln!(
                        out,
                        "{place:?}\t{name}\t{hand:?}\t{}\tfacing {:.1}\timage roll {:.1}\tdist {:.2}\tbest facing {:.1}\textra pronation {:.1}",
                        arm.name,
                        result.natural.facing,
                        result.natural.roll,
                        result.natural.dist,
                        result.best_facing,
                        result.pronation
                    );
                }
            }
        }
    }
    for tilt in [0.0f32, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0] {
        let mut worst = 0.0f32;
        for arm in [WATCH, WATCH_HIGH, WATCH_LOW] {
            let natural = natural_roll(arm);
            let grip = grip_world(arm, Hand::Left, natural, tilt);
            let panel = multiply(
                &grip,
                &panel_in_grip(Place::Back, Hand::Left, BACK.0, BACK.1),
            );
            worst = worst.max(view(&panel).facing);
        }
        let _ = writeln!(
            out,
            "true forearm tilt {tilt}\tworst back facing {worst:.1}"
        );
    }
    crate::console::say(format_args!("{out}"));
    if let Some(directory) = std::env::var_os("EHUD_VR_OUT") {
        std::fs::write(
            std::path::Path::new(&directory).join("comfort_table.txt"),
            out,
        )
        .unwrap();
    }
}
