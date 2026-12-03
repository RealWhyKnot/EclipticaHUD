pub(super) type Matrix34 = [[f32; 4]; 3];
pub(super) type Vector3 = [f32; 3];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hand {
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Place {
    Old,
    Back,
    Inside,
}

pub(super) const OLD_TRANSFORM: Matrix34 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, -1.0, 0.05],
    [0.0, 1.0, 0.0, 0.10],
];

pub(super) const INDEX_GRIP: (Vector3, Vector3) =
    ([-0.003_851, 0.003_715, 0.075_948], [15.392, -2.071, 0.303]);
pub(super) const TOUCH_GRIP: (Vector3, Vector3) =
    ([0.007, -0.001_829_41, 0.101_948_2], [20.6, 0.0, 0.0]);
pub(super) const VIVE_GRIP: (Vector3, Vector3) = ([0.0, 0.003, 0.097], [5.037, 0.0, 0.0]);

pub(super) const FOREARM_TILT_DEGREES: f32 = 15.0;
pub(super) const WRIST_ALONG_METERS: f32 = 0.07;
pub(super) const WRIST_DORSAL_METERS: f32 = 0.015;
pub(super) const SKIN_METERS: f32 = 0.02;
pub(super) const CLEAR_METERS: f32 = 0.02;
pub(super) const WRIST_GAP_METERS: f32 = 0.01;
pub(super) const SIDE_GAP_METERS: f32 = 0.02;
pub(super) const BACK_TILT_DEGREES: f32 = 7.0;
pub(super) const BACK_SPIN_DEGREES: f32 = -5.0;
pub(super) const BACK_WIDTH_METERS: f32 = 0.20;
pub(super) const INSIDE_TILT_DEGREES: f32 = 35.0;
pub(super) const INSIDE_SPIN_DEGREES: f32 = 65.0;
pub(super) const INSIDE_WIDTH_METERS: f32 = 0.1775;

pub(super) fn panel_width(place: Place, old_width: f32) -> f32 {
    match place {
        Place::Old => old_width,
        Place::Back => BACK_WIDTH_METERS,
        Place::Inside => INSIDE_WIDTH_METERS,
    }
}

pub(super) fn dot(left: Vector3, right: Vector3) -> f32 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

pub(super) fn cross(left: Vector3, right: Vector3) -> Vector3 {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

pub(super) fn add(left: Vector3, right: Vector3) -> Vector3 {
    [left[0] + right[0], left[1] + right[1], left[2] + right[2]]
}

#[cfg(test)]
pub(super) fn subtract(left: Vector3, right: Vector3) -> Vector3 {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

pub(super) fn scale(vector: Vector3, factor: f32) -> Vector3 {
    [vector[0] * factor, vector[1] * factor, vector[2] * factor]
}

#[cfg(test)]
pub(super) fn normalized(vector: Vector3) -> Vector3 {
    let length = dot(vector, vector).sqrt();
    if length <= f32::EPSILON {
        return vector;
    }
    scale(vector, 1.0 / length)
}

#[cfg(test)]
pub(super) fn angle_degrees(left: Vector3, right: Vector3) -> f32 {
    dot(normalized(left), normalized(right))
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

pub(super) fn from_axes(
    x_axis: Vector3,
    y_axis: Vector3,
    z_axis: Vector3,
    translation: Vector3,
) -> Matrix34 {
    [
        [x_axis[0], y_axis[0], z_axis[0], translation[0]],
        [x_axis[1], y_axis[1], z_axis[1], translation[1]],
        [x_axis[2], y_axis[2], z_axis[2], translation[2]],
    ]
}

pub(super) fn axis(matrix: &Matrix34, column: usize) -> Vector3 {
    [matrix[0][column], matrix[1][column], matrix[2][column]]
}

pub(super) fn origin(matrix: &Matrix34) -> Vector3 {
    axis(matrix, 3)
}

pub(super) fn multiply(left: &Matrix34, right: &Matrix34) -> Matrix34 {
    let mut out = [[0.0; 4]; 3];
    for (row_index, row) in out.iter_mut().enumerate() {
        for (column_index, cell) in row.iter_mut().enumerate() {
            let mut value = (0..3)
                .map(|inner| left[row_index][inner] * right[inner][column_index])
                .sum::<f32>();
            if column_index == 3 {
                value += left[row_index][3];
            }
            *cell = value;
        }
    }
    out
}

#[cfg(test)]
pub(super) fn invert(matrix: &Matrix34) -> Matrix34 {
    let mut out = [[0.0; 4]; 3];
    for (row_index, row) in out.iter_mut().enumerate() {
        for (column_index, cell) in row.iter_mut().take(3).enumerate() {
            *cell = matrix[column_index][row_index];
        }
    }
    let translation = origin(matrix);
    for row in &mut out {
        row[3] = -(row[0] * translation[0] + row[1] * translation[1] + row[2] * translation[2]);
    }
    out
}

#[cfg(test)]
pub(super) fn point(matrix: &Matrix34, position: Vector3) -> Vector3 {
    let rotated = transform_direction(matrix, position);
    [
        rotated[0] + matrix[0][3],
        rotated[1] + matrix[1][3],
        rotated[2] + matrix[2][3],
    ]
}

#[cfg(test)]
pub(super) fn transform_direction(matrix: &Matrix34, vector: Vector3) -> Vector3 {
    [
        matrix[0][0] * vector[0] + matrix[0][1] * vector[1] + matrix[0][2] * vector[2],
        matrix[1][0] * vector[0] + matrix[1][1] * vector[1] + matrix[1][2] * vector[2],
        matrix[2][0] * vector[0] + matrix[2][1] * vector[1] + matrix[2][2] * vector[2],
    ]
}

pub(super) fn component(origin: Vector3, rotation_degrees: Vector3) -> Matrix34 {
    let (sin_x, cos_x) = rotation_degrees[0].to_radians().sin_cos();
    let (sin_y, cos_y) = rotation_degrees[1].to_radians().sin_cos();
    let (sin_z, cos_z) = rotation_degrees[2].to_radians().sin_cos();
    let rotation_x = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, cos_x, -sin_x, 0.0],
        [0.0, sin_x, cos_x, 0.0],
    ];
    let rotation_y = [
        [cos_y, 0.0, sin_y, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-sin_y, 0.0, cos_y, 0.0],
    ];
    let rotation_z = [
        [cos_z, -sin_z, 0.0, 0.0],
        [sin_z, cos_z, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];
    let mut matrix = multiply(&multiply(&rotation_x, &rotation_y), &rotation_z);
    for (row_index, row) in matrix.iter_mut().enumerate() {
        row[3] = origin[row_index];
    }
    matrix
}

pub(super) fn mirror(matrix: &Matrix34) -> Matrix34 {
    let signs = [-1.0f32, 1.0, 1.0];
    let mut out = *matrix;
    for (row_index, row) in out.iter_mut().enumerate() {
        for (column_index, cell) in row.iter_mut().take(3).enumerate() {
            *cell *= signs[row_index] * signs[column_index];
        }
        row[3] *= signs[row_index];
    }
    out
}

pub(super) fn for_hand(matrix: &Matrix34, hand: Hand) -> Matrix34 {
    match hand {
        Hand::Left => *matrix,
        Hand::Right => mirror(matrix),
    }
}

pub(super) fn grip_for_model(model: &str, hand: Hand) -> Matrix34 {
    let lowered = model.to_ascii_lowercase();
    let (grip_origin, grip_rotation) = if lowered.contains("knu") || lowered.contains("index") {
        INDEX_GRIP
    } else if lowered.contains("vive_controller") || lowered.contains("vr_controller_vive") {
        VIVE_GRIP
    } else {
        TOUCH_GRIP
    };
    for_hand(&component(grip_origin, grip_rotation), hand)
}

pub(super) fn forearm() -> Vector3 {
    let (sine, cosine) = FOREARM_TILT_DEGREES.to_radians().sin_cos();
    [0.0, cosine, sine]
}

pub(super) fn dorsal(hand: Hand) -> Vector3 {
    match hand {
        Hand::Left => [-1.0, 0.0, 0.0],
        Hand::Right => [1.0, 0.0, 0.0],
    }
}

pub(super) fn wrist(hand: Hand) -> Vector3 {
    add(
        scale(forearm(), WRIST_ALONG_METERS),
        scale(dorsal(hand), WRIST_DORSAL_METERS),
    )
}

pub(super) fn panel_in_grip(place: Place, hand: Hand, width: f32, height: f32) -> Matrix34 {
    let (tilt, spin) = match place {
        Place::Inside => (INSIDE_TILT_DEGREES, INSIDE_SPIN_DEGREES),
        _ => (BACK_TILT_DEGREES, BACK_SPIN_DEGREES),
    };
    panel_in_grip_with(place, hand, width, height, tilt, spin)
}

pub(super) fn panel_in_grip_with(
    place: Place,
    hand: Hand,
    width: f32,
    height: f32,
    tilt: f32,
    spin: f32,
) -> Matrix34 {
    let along = forearm();
    let back = dorsal(hand);
    let sign = if hand == Hand::Left { 1.0 } else { -1.0 };
    let (out, matrix) = match place {
        Place::Old | Place::Back => {
            let right = scale(along, -sign);
            let base = from_axes(right, cross(back, right), back, [0.0; 3]);
            let rotation = component([0.0; 3], [0.0, tilt * sign, spin * sign]);
            (back, multiply(&base, &rotation))
        }
        Place::Inside => {
            let inward = scale(back, -1.0);
            let up = scale(along, -1.0);
            let base = from_axes(cross(up, inward), up, inward, [0.0; 3]);
            let rotation = component([0.0; 3], [-tilt, 0.0, spin * sign]);
            (inward, multiply(&base, &rotation))
        }
    };
    let half = |direction: Vector3| {
        dot(axis(&matrix, 0), direction).abs() * width / 2.0
            + dot(axis(&matrix, 1), direction).abs() * height / 2.0
    };
    let center = add(
        add(wrist(hand), scale(along, WRIST_GAP_METERS + half(along))),
        scale(out, SKIN_METERS + CLEAR_METERS + half(out)),
    );
    let mut matrix = matrix;
    for (index, row) in matrix.iter_mut().enumerate() {
        row[3] = center[index];
    }
    matrix
}

pub(super) fn overlay_transform(
    place: Place,
    hand: Hand,
    grip: &Matrix34,
    width: f32,
    height: f32,
) -> Matrix34 {
    match place {
        Place::Old => for_hand(&OLD_TRANSFORM, hand),
        _ => multiply(grip, &panel_in_grip(place, hand, width, height)),
    }
}

pub(super) fn shifted(matrix: &Matrix34, offset_x: f32, offset_y: f32) -> Matrix34 {
    let translation = [
        [1.0, 0.0, 0.0, offset_x],
        [0.0, 1.0, 0.0, offset_y],
        [0.0, 0.0, 1.0, 0.0],
    ];
    multiply(matrix, &translation)
}

pub(super) fn side_sign(hand: Hand) -> f32 {
    match hand {
        Hand::Left => 1.0,
        Hand::Right => -1.0,
    }
}

pub(super) fn beside(
    main: &Matrix34,
    sign: f32,
    main_size: (f32, f32),
    side_size: (f32, f32),
    gap: f32,
) -> Matrix34 {
    let offset_x = sign * (f32::midpoint(main_size.0, side_size.0) + gap);
    let offset_y = (main_size.1 - side_size.1) / 2.0;
    shifted(main, offset_x, offset_y)
}

pub(super) fn above(
    main: &Matrix34,
    main_size: (f32, f32),
    side_size: (f32, f32),
    gap: f32,
) -> Matrix34 {
    shifted(main, 0.0, f32::midpoint(main_size.1, side_size.1) + gap)
}

pub(super) fn party(
    main: &Matrix34,
    place: Place,
    hand: Hand,
    main_size: (f32, f32),
    side_size: (f32, f32),
    gap: f32,
) -> Matrix34 {
    match place {
        Place::Old => beside(main, side_sign(hand), main_size, side_size, gap),
        _ => above(main, main_size, side_size, gap),
    }
}
