use super::pose::*;
use std::fmt::Write as _;

mod placement;
mod sizing;

const EYE: Vector3 = [0.0, 1.65, 0.0];
const UP: Vector3 = [0.0, 1.0, 0.0];
const FULL: (f32, f32) = (0.28, 0.28 * 640.0 / 360.0);
const BACK: (f32, f32) = (BACK_WIDTH_METERS, BACK_WIDTH_METERS * ASPECT);
const INSIDE: (f32, f32) = (INSIDE_WIDTH_METERS, INSIDE_WIDTH_METERS * ASPECT);
const LIMIT_DEGREES: f32 = 20.0;

fn size_of(place: Place) -> (f32, f32) {
    match place {
        Place::Old => FULL,
        Place::Back => BACK,
        Place::Inside => INSIDE,
    }
}

#[derive(Clone, Copy)]
pub(super) struct Arm {
    pub name: &'static str,
    pub wrist: Vector3,
    pub forearm: Vector3,
    pub is_palm_facing: bool,
}

pub(super) const WATCH: Arm = Arm {
    name: "watch check, palm down",
    wrist: [-0.02, 1.32, -0.30],
    forearm: [-0.80, -0.30, 0.52],
    is_palm_facing: false,
};
pub(super) const WATCH_HIGH: Arm = Arm {
    name: "watch check, forearm raised",
    wrist: [-0.03, 1.40, -0.30],
    forearm: [-0.72, -0.55, 0.42],
    is_palm_facing: false,
};
pub(super) const WATCH_LOW: Arm = Arm {
    name: "watch check, hand low",
    wrist: [0.0, 1.20, -0.32],
    forearm: [-0.85, -0.10, 0.52],
    is_palm_facing: false,
};
pub(super) const FACE: Arm = Arm {
    name: "palm toward face",
    wrist: [-0.05, 1.42, -0.28],
    forearm: [-0.35, -0.80, 0.30],
    is_palm_facing: true,
};

pub(super) const FACE_LOW: Arm = Arm {
    name: "palm toward face, hand low",
    wrist: [-0.04, 1.30, -0.30],
    forearm: [-0.55, -0.45, 0.55],
    is_palm_facing: true,
};

pub(super) const WATCHES: [Arm; 3] = [WATCH, WATCH_HIGH, WATCH_LOW];
pub(super) const FACES: [Arm; 2] = [FACE, FACE_LOW];

pub(super) const FAMILIES: [(&str, (Vector3, Vector3)); 3] = [
    ("Index", INDEX_GRIP),
    ("Touch", TOUCH_GRIP),
    ("Vive", VIVE_GRIP),
];

pub(super) fn arm_for(arm: Arm, hand: Hand) -> Arm {
    match hand {
        Hand::Left => arm,
        Hand::Right => Arm {
            wrist: [-arm.wrist[0], arm.wrist[1], arm.wrist[2]],
            forearm: [-arm.forearm[0], arm.forearm[1], arm.forearm[2]],
            ..arm
        },
    }
}

fn roll_basis(forearm_direction: Vector3) -> (Vector3, Vector3) {
    let first_basis = normalized(subtract(
        UP,
        scale(forearm_direction, dot(UP, forearm_direction)),
    ));
    (first_basis, cross(forearm_direction, first_basis))
}

pub(super) fn back_normal(arm: Arm, roll: f32) -> Vector3 {
    let forearm_direction = normalized(arm.forearm);
    let (first_basis, second_basis) = roll_basis(forearm_direction);
    let (sine, cosine) = roll.to_radians().sin_cos();
    add(scale(first_basis, cosine), scale(second_basis, sine))
}

pub(super) fn grip_world(arm: Arm, hand: Hand, roll: f32, tilt_degrees: f32) -> Matrix34 {
    let along = normalized(arm.forearm);
    let back = back_normal(arm, roll);
    let x_axis = scale(back, dorsal(hand)[0]);
    let side = cross(along, x_axis);
    let (sin_tilt, cos_tilt) = tilt_degrees.to_radians().sin_cos();
    let y_axis = add(scale(along, cos_tilt), scale(side, sin_tilt));
    let z_axis = subtract(scale(along, sin_tilt), scale(side, cos_tilt));
    let origin = subtract(
        arm.wrist,
        add(
            scale(along, WRIST_ALONG_METERS),
            scale(back, WRIST_DORSAL_METERS),
        ),
    );
    from_axes(x_axis, y_axis, z_axis, origin)
}

pub(super) fn panel_world(
    place: Place,
    hand: Hand,
    family: (Vector3, Vector3),
    arm: Arm,
    roll: f32,
    size: (f32, f32),
) -> Matrix34 {
    let world_grip = grip_world(arm, hand, roll, FOREARM_TILT_DEGREES);
    let grip = for_hand(&component(family.0, family.1), hand);
    let raw = multiply(&world_grip, &invert(&grip));
    multiply(&raw, &overlay_transform(place, hand, &grip, size.0, size.1))
}

pub(super) struct View {
    pub facing: f32,
    pub roll: f32,
    pub dist: f32,
}

pub(super) fn view(panel: &Matrix34) -> View {
    let center = origin(panel);
    let to_eye = subtract(EYE, center);
    let eye_direction = normalized(to_eye);
    let normal = axis(panel, 2);
    let up_axis = axis(panel, 1);
    let up_flat = normalized(subtract(UP, scale(eye_direction, dot(UP, eye_direction))));
    let side_flat = normalized(subtract(
        up_axis,
        scale(eye_direction, dot(up_axis, eye_direction)),
    ));
    let roll = dot(cross(up_flat, side_flat), eye_direction)
        .atan2(dot(up_flat, side_flat))
        .to_degrees();
    View {
        facing: angle_degrees(normal, to_eye),
        roll,
        dist: dot(to_eye, to_eye).sqrt(),
    }
}

fn sweep(measure: impl Fn(f32) -> f32) -> (f32, f32) {
    let mut best = (0.0, f32::MAX);
    let mut roll = -180.0;
    while roll < 180.0 {
        let value = measure(roll);
        if value < best.1 {
            best = (roll, value);
        }
        roll += 0.25;
    }
    best
}

pub(super) fn natural_roll(arm: Arm) -> f32 {
    let forearm_direction = normalized(arm.forearm);
    let skin = if arm.is_palm_facing { -1.0 } else { 1.0 };
    sweep(|roll| {
        let back = back_normal(arm, roll);
        let point_on_back = add(
            add(arm.wrist, scale(forearm_direction, 0.04)),
            scale(back, 0.025 * skin),
        );
        angle_degrees(scale(back, skin), subtract(EYE, point_on_back))
    })
    .0
}

pub(super) fn wrap(degrees: f32) -> f32 {
    let mut degrees = degrees % 360.0;
    if degrees > 180.0 {
        degrees -= 360.0;
    }
    if degrees < -180.0 {
        degrees += 360.0;
    }
    degrees
}

pub(super) struct Case {
    pub natural: View,
    pub best_roll_delta: f32,
    pub best_facing: f32,
    pub pronation: f32,
}

pub(super) fn case(
    place: Place,
    hand: Hand,
    family: (Vector3, Vector3),
    arm: Arm,
    size: (f32, f32),
) -> Case {
    let arm = arm_for(arm, hand);
    let roll_at_rest = natural_roll(arm);
    let natural = view(&panel_world(place, hand, family, arm, roll_at_rest, size));
    let (best, best_facing) =
        sweep(|roll| view(&panel_world(place, hand, family, arm, roll, size)).facing);
    let delta = wrap(best - roll_at_rest);
    let pronation = if hand == Hand::Left { -delta } else { delta };
    Case {
        natural,
        best_roll_delta: delta,
        best_facing,
        pronation,
    }
}

fn determinant(matrix: &Matrix34) -> f32 {
    dot(axis(matrix, 0), cross(axis(matrix, 1), axis(matrix, 2)))
}

fn assert_rigid(matrix: &Matrix34) {
    assert!(
        (determinant(matrix) - 1.0).abs() < 1e-4,
        "det {}",
        determinant(matrix)
    );
    for row in 0..3 {
        for column in 0..3 {
            let want = if row == column { 1.0 } else { 0.0 };
            assert!((dot(axis(matrix, row), axis(matrix, column)) - want).abs() < 1e-4);
        }
    }
}

fn corners(matrix: &Matrix34, size: (f32, f32)) -> [Vector3; 4] {
    let (half_width, half_height) = (size.0 / 2.0, size.1 / 2.0);
    [
        (-half_width, -half_height),
        (half_width, -half_height),
        (half_width, half_height),
        (-half_width, half_height),
    ]
    .map(|(offset_x, offset_y)| point(matrix, [offset_x, offset_y, 0.0]))
}

pub(super) const ASPECT: f32 = 640.0 / 360.0;
pub(super) const SMALL_TEXT_PX: f32 = 11.0;
pub(super) const CAP_EM: f32 = 0.70;
pub(super) const TEXT_MIN_DEGREES: f32 = 8.0 / 15.0;
pub(super) const FOREARM_METERS: f32 = 0.25;
pub(super) const VIEW_MAX_DEGREES: f32 = 25.0;
pub(super) const EYE_MIN_METERS: f32 = 0.25;
pub(super) const FACE_MAX_DEGREES: f32 = 15.0;

#[derive(Clone, Copy, Debug)]
pub(super) struct Fit {
    pub facing: f32,
    pub roll: f32,
    pub text_degrees: f32,
    pub forearm: f32,
    pub view_degrees: f32,
    pub eye_meters: f32,
}

impl Fit {
    pub(super) fn margins(&self) -> [f32; 5] {
        [
            1.0 - self.facing.max(self.roll) / FACE_MAX_DEGREES,
            self.text_degrees / TEXT_MIN_DEGREES - 1.0,
            1.0 - self.forearm / FOREARM_METERS,
            1.0 - self.view_degrees / VIEW_MAX_DEGREES,
            self.eye_meters / EYE_MIN_METERS - 1.0,
        ]
    }

    pub(super) fn score(&self) -> f32 {
        self.margins().into_iter().fold(f32::MAX, f32::min)
    }
}

fn nearest_on_panel(matrix: &Matrix34, size: (f32, f32), target: Vector3) -> Vector3 {
    let relative = subtract(target, origin(matrix));
    let offset_x = dot(relative, axis(matrix, 0)).clamp(-size.0 / 2.0, size.0 / 2.0);
    let offset_y = dot(relative, axis(matrix, 1)).clamp(-size.1 / 2.0, size.1 / 2.0);
    point(matrix, [offset_x, offset_y, 0.0])
}

pub(super) fn fit(place: Place, arms: &[(Arm, f32)], width: f32, tilt: f32, spin: f32) -> Fit {
    let size = (width, width * ASPECT);
    let local = panel_in_grip_with(place, Hand::Left, size.0, size.1, tilt, spin);
    let mut result = fit_world(arms, size, |grip| multiply(grip, &local));
    result.forearm = corners(&local, size)
        .iter()
        .map(|corner| dot(subtract(*corner, wrist(Hand::Left)), forearm()))
        .fold(0.0, f32::max);
    result
}

pub(super) fn fit_world(
    arms: &[(Arm, f32)],
    size: (f32, f32),
    panel: impl Fn(&Matrix34) -> Matrix34,
) -> Fit {
    let limit = CAP_EM * SMALL_TEXT_PX * size.0 / 360.0;
    let mut fit = Fit {
        facing: 0.0,
        roll: 0.0,
        text_degrees: f32::MAX,
        forearm: 0.0,
        view_degrees: 0.0,
        eye_meters: f32::MAX,
    };
    for &(arm, roll_at_rest) in arms {
        let grip = grip_world(arm, Hand::Left, roll_at_rest, FOREARM_TILT_DEGREES);
        let placed = panel(&grip);
        let seen = view(&placed);
        fit.facing = fit.facing.max(seen.facing);
        fit.roll = fit.roll.max(seen.roll.abs());
        let normal = axis(&placed, 2);
        let to_center = subtract(origin(&placed), EYE);
        for corner in corners(&placed, size) {
            let to_eye = subtract(EYE, corner);
            let distance = dot(to_eye, to_eye).sqrt();
            let slant = angle_degrees(normal, to_eye).to_radians().cos().max(0.0);
            fit.text_degrees = fit
                .text_degrees
                .min((limit * slant / distance).atan().to_degrees());
            fit.view_degrees = fit
                .view_degrees
                .max(angle_degrees(to_center, subtract(corner, EYE)));
        }
        let near = subtract(nearest_on_panel(&placed, size, EYE), EYE);
        fit.eye_meters = fit.eye_meters.min(dot(near, near).sqrt());
    }
    fit
}

pub(super) fn arms_for(place: Place) -> Vec<(Arm, f32)> {
    let arms: &[Arm] = match place {
        Place::Inside => &FACES,
        _ => &WATCHES,
    };
    arms.iter().map(|&arm| (arm, natural_roll(arm))).collect()
}

pub(super) fn best_angles(
    place: Place,
    arms: &[(Arm, f32)],
    width: f32,
    step: i32,
    around: Option<(f32, f32, i32)>,
) -> (f32, f32, Fit) {
    let (tilt_range, spin_range) = match around {
        Some((tilt_center, spin_center, reach)) => (
            ((crate::numeric::to_i32(tilt_center) - reach).max(0)
                ..=(crate::numeric::to_i32(tilt_center) + reach))
                .step_by(crate::numeric::to_usize(step)),
            ((crate::numeric::to_i32(spin_center) - reach)
                ..=(crate::numeric::to_i32(spin_center) + reach))
                .step_by(crate::numeric::to_usize(step)),
        ),
        None => (
            (0..=75).step_by(crate::numeric::to_usize(step)),
            (-90..=90).step_by(crate::numeric::to_usize(step)),
        ),
    };
    let mut best: Option<(f32, f32, Fit)> = None;
    for tilt_center in tilt_range {
        for spin_center in spin_range.clone() {
            let candidate = fit(
                place,
                arms,
                width,
                crate::numeric::to_f32(tilt_center),
                crate::numeric::to_f32(spin_center),
            );
            if best
                .as_ref()
                .is_none_or(|current| candidate.score() > current.2.score())
            {
                best = Some((
                    crate::numeric::to_f32(tilt_center),
                    crate::numeric::to_f32(spin_center),
                    candidate,
                ));
            }
        }
    }
    best.unwrap()
}

const SHOULDER: Vector3 = [-0.19, 1.50, 0.02];
const PARTY_ASPECT: f32 = 420.0 / 360.0;

fn segment_distance(from: Vector3, start: Vector3, end: Vector3) -> f32 {
    let segment = subtract(end, start);
    let along = (dot(subtract(from, start), segment) / dot(segment, segment)).clamp(0.0, 1.0);
    let offset = subtract(from, add(start, scale(segment, along)));
    dot(offset, offset).sqrt()
}

fn party_options(main: &Matrix34, size: (f32, f32)) -> [(&'static str, Matrix34); 4] {
    let party_size = (size.0, size.0 * PARTY_ASPECT);
    let gap = SIDE_GAP_METERS * size.0 / 0.28;
    let offset_y = f32::midpoint(size.1, party_size.1) + gap;
    [
        ("toward elbow", beside(main, -1.0, size, party_size, gap)),
        ("toward hand", beside(main, 1.0, size, party_size, gap)),
        ("above", shifted(main, 0.0, offset_y)),
        ("below", shifted(main, 0.0, -offset_y)),
    ]
}

#[derive(Debug)]
struct PartyFit {
    facing: f32,
    off_degrees: f32,
    eye_meters: f32,
    reach: (f32, f32),
    clear_meters: f32,
}

fn party_fit(
    place: Place,
    hand: Hand,
    mut side: impl FnMut(&Matrix34, (f32, f32)) -> Matrix34,
) -> PartyFit {
    let width = panel_width(place, 0.28);
    let main_size = (width, width * ASPECT);
    let party_size = (width, width * PARTY_ASPECT);
    let arms: &[Arm] = if place == Place::Inside {
        &FACES
    } else {
        &WATCHES
    };
    let shoulder = match hand {
        Hand::Left => SHOULDER,
        Hand::Right => [-SHOULDER[0], SHOULDER[1], SHOULDER[2]],
    };
    let mut fit = PartyFit {
        facing: 0.0,
        off_degrees: 0.0,
        eye_meters: f32::MAX,
        reach: (f32::MAX, f32::MIN),
        clear_meters: f32::MAX,
    };
    for arm in arms {
        let arm = arm_for(*arm, hand);
        let grip = grip_world(arm, hand, natural_roll(arm), FOREARM_TILT_DEGREES);
        let main = multiply(&grip, &panel_in_grip(place, hand, main_size.0, main_size.1));
        let placed = side(&main, main_size);
        let along = normalized(arm.forearm);
        let elbow = add(arm.wrist, scale(along, 0.26));
        let hand_end = subtract(arm.wrist, scale(along, 0.18));
        fit.facing = fit.facing.max(view(&placed).facing);
        let to_main = subtract(origin(&main), EYE);
        for corner in corners(&placed, party_size) {
            fit.off_degrees = fit
                .off_degrees
                .max(angle_degrees(to_main, subtract(corner, EYE)));
            let along_meters = dot(subtract(corner, arm.wrist), along);
            fit.reach = (fit.reach.0.min(along_meters), fit.reach.1.max(along_meters));
        }
        for column in 0..=20 {
            for row in 0..=20 {
                let sample = point(
                    &placed,
                    [
                        (crate::numeric::to_f32(column) / 20.0 - 0.5) * party_size.0,
                        (crate::numeric::to_f32(row) / 20.0 - 0.5) * party_size.1,
                        0.0,
                    ],
                );
                fit.clear_meters = fit
                    .clear_meters
                    .min(segment_distance(sample, elbow, shoulder) - 0.05)
                    .min(segment_distance(sample, arm.wrist, elbow) - 0.035)
                    .min(segment_distance(sample, arm.wrist, hand_end) - 0.04);
            }
        }
        let near = subtract(nearest_on_panel(&placed, party_size, EYE), EYE);
        fit.eye_meters = fit.eye_meters.min(dot(near, near).sqrt());
    }
    fit
}

fn format_vector(vector: Vector3) -> String {
    format!("[{:.4},{:.4},{:.4}]", vector[0], vector[1], vector[2])
}
