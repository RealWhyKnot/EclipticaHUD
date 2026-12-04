mod pose;
#[cfg(test)]
mod pose_tests;

use crate::process;
use pose::Matrix34;
use std::time::Instant;

pub(crate) use pose::{Hand, Place};

const OVERLAY_KEY: &str = "whyknot.eclipticahud";
const OVERLAY_NAME: &str = "Ecliptica HUD";
const PARTY_KEY: &str = "whyknot.eclipticahud.party";
const PARTY_NAME: &str = "Ecliptica HUD shared damage";
pub(crate) const WIDTH_METERS: f32 = 0.28;
const RETRY_SECS: u64 = 10;
const MAX_FAILURES: u32 = 3;
const MAX_GRIP_OFFSET_METERS: f32 = 0.25;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct VrConfig {
    pub hand: Hand,
    pub place: Place,
}

impl Default for VrConfig {
    fn default() -> Self {
        VrConfig {
            hand: Hand::Left,
            place: Place::Back,
        }
    }
}

fn apply(config: &mut VrConfig, key: &str, value: &str) {
    let lowered = value.trim().to_ascii_lowercase();
    match key.trim().to_ascii_lowercase().as_str() {
        "hand" => match lowered.as_str() {
            "left" | "l" => config.hand = Hand::Left,
            "right" | "r" => config.hand = Hand::Right,
            _ => {}
        },
        "place" => match lowered.as_str() {
            "old" => config.place = Place::Old,
            "back" => config.place = Place::Back,
            "inside" => config.place = Place::Inside,
            _ => {}
        },
        _ => {}
    }
}

pub(crate) fn config_from(text: &str, environment: &dyn Fn(&str) -> Option<String>) -> VrConfig {
    let mut config = VrConfig::default();
    for line in text.lines() {
        if let Some((file_key, value)) = line.split_once('=') {
            apply(&mut config, file_key, value);
        }
    }
    for key in ["hand", "place"] {
        if let Some(value) = environment(&format!("EHUD_VR_{}", key.to_ascii_uppercase())) {
            apply(&mut config, key, &value);
        }
    }
    config
}

pub(crate) fn load_config() -> VrConfig {
    let text = std::env::var_os("APPDATA")
        .map(|base| {
            std::path::PathBuf::from(base)
                .join("EclipticaHUD")
                .join("vr.txt")
        })
        .and_then(|config_path| std::fs::read_to_string(config_path).ok())
        .unwrap_or_default();
    config_from(&text, &|name| std::env::var(name).ok())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Main,
    Party,
}

fn role(hand: Hand) -> openvr::TrackedControllerRole {
    match hand {
        Hand::Left => openvr::TrackedControllerRole::LeftHand,
        Hand::Right => openvr::TrackedControllerRole::RightHand,
    }
}

fn is_plausible_grip(matrix: &Matrix34) -> bool {
    let position = pose::origin(matrix);
    let determinant = pose::dot(
        pose::axis(matrix, 0),
        pose::cross(pose::axis(matrix, 1), pose::axis(matrix, 2)),
    );
    matrix.iter().flatten().all(|value| value.is_finite())
        && pose::dot(position, position).sqrt() < MAX_GRIP_OFFSET_METERS
        && (determinant - 1.0).abs() < 0.01
}

fn grip_for(context: &openvr::Context, index: openvr::TrackedDeviceIndex, hand: Hand) -> Matrix34 {
    let Ok(system) = context.system() else {
        return pose::grip_for_model("", hand);
    };
    let Ok(model) =
        system.string_tracked_device_property(index, openvr::property::RenderModelName_String)
    else {
        return pose::grip_for_model("", hand);
    };
    if let Ok(models) = context.render_models() {
        // SAFETY: ControllerState is plain data for which all zeroes is a valid value.
        let state: openvr::ControllerState = unsafe { std::mem::zeroed() };
        let mode = openvr::render_models::ControllerMode::default();
        for name in [c"openxr_grip", c"handgrip"] {
            if let Some(component) = models.component_state(&model, name, &state, &mode)
                && is_plausible_grip(&component.tracking_to_component_local)
            {
                return component.tracking_to_component_local;
            }
        }
    }
    pose::grip_for_model(&model.to_string_lossy(), hand)
}

struct Slot {
    kind: Kind,
    handle: openvr::overlay::OverlayHandle,
    placed: Option<(u32, Matrix34)>,
    is_frame_needed: bool,
    failures: u32,
    is_visible: bool,
    alpha: f32,
    width_meters: f32,
}

struct Inner {
    context: openvr::Context,
    main: Slot,
    party: Option<Slot>,
    was_party_tried: bool,
    grip: Option<(u32, Hand, Matrix34)>,
    main_size: (f32, f32),
}

pub(crate) struct VrOverlay {
    inner: Option<Inner>,
    last_try: Option<Instant>,
    config: VrConfig,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum VrStatus {
    Off,
    On,
    Failing,
}

pub(crate) struct Panel<'frame> {
    pub(crate) rgba: &'frame [u8],
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) has_changed: bool,
    pub(crate) is_visible: bool,
    pub(crate) alpha: f32,
    pub(crate) scale: f32,
}

struct VrFrame<'frame> {
    rgba: &'frame [u8],
    width: u32,
    height: u32,
    has_changed: bool,
    is_visible: bool,
    alpha: f32,
    width_meters: f32,
}

impl Slot {
    fn create(context: &openvr::Context, kind: Kind, is_visible: bool) -> Option<Slot> {
        let mut overlay = context.overlay().ok()?;
        let (key, name) = match kind {
            Kind::Main => (OVERLAY_KEY, OVERLAY_NAME),
            Kind::Party => (PARTY_KEY, PARTY_NAME),
        };
        let handle = overlay.create_overlay(key, name).ok()?;
        let _ = overlay.set_width(handle, WIDTH_METERS);
        let _ = overlay.set_visibility(handle, is_visible);
        Some(Slot {
            kind,
            handle,
            placed: None,
            is_frame_needed: true,
            failures: 0,
            is_visible,
            alpha: 1.0,
            width_meters: WIDTH_METERS,
        })
    }

    fn place(&mut self, context: &openvr::Context, target: Option<(u32, Matrix34)>) {
        let Some((index, grip)) = target else {
            return;
        };
        if self.placed == Some((index, grip)) {
            return;
        }
        let Ok(mut overlay) = context.overlay() else {
            return;
        };
        let device = openvr::TrackedDeviceIndex(index);
        if overlay
            .set_transform_tracked_device_relative(
                self.handle,
                device,
                &openvr::pose::Matrix3x4(grip),
            )
            .is_ok()
        {
            self.placed = Some((index, grip));
        }
    }

    fn push(
        &mut self,
        context: &openvr::Context,
        frame: &VrFrame,
        target: Option<(u32, Matrix34)>,
    ) {
        if self.is_visible != frame.is_visible
            && let Ok(mut overlay) = context.overlay()
            && overlay
                .set_visibility(self.handle, frame.is_visible)
                .is_ok()
        {
            self.is_visible = frame.is_visible;
        }
        let alpha = frame.alpha.clamp(0.0, 1.0);
        if self.alpha.to_bits() != alpha.to_bits()
            && let Ok(mut overlay) = context.overlay()
            && overlay.set_opacity(self.handle, alpha).is_ok()
        {
            self.alpha = alpha;
        }
        if self.width_meters.to_bits() != frame.width_meters.to_bits()
            && let Ok(mut overlay) = context.overlay()
            && overlay.set_width(self.handle, frame.width_meters).is_ok()
        {
            self.width_meters = frame.width_meters;
        }
        self.place(context, target);
        if !(frame.has_changed || self.is_frame_needed) || frame.rgba.is_empty() {
            return;
        }
        let is_ok = match context.overlay() {
            Ok(mut overlay) => overlay
                .set_raw_data(
                    self.handle,
                    frame.rgba,
                    crate::numeric::to_usize(frame.width),
                    crate::numeric::to_usize(frame.height),
                    4,
                )
                .is_ok(),
            Err(_) => false,
        };
        if is_ok {
            self.failures = 0;
            self.is_frame_needed = false;
        } else {
            self.failures += 1;
        }
    }
}

fn frame_size(frame: &VrFrame) -> (f32, f32) {
    let height = if frame.width == 0 {
        0.0
    } else {
        frame.width_meters * crate::numeric::to_f32(frame.height)
            / crate::numeric::to_f32(frame.width)
    };
    (frame.width_meters, height)
}

impl Inner {
    fn target(
        &mut self,
        config: VrConfig,
        kind: Kind,
        size: (f32, f32),
    ) -> Option<(u32, Matrix34)> {
        let system = self.context.system().ok()?;
        let index = system.tracked_device_index_for_controller_role(role(config.hand))?;
        let grip = match self.grip {
            Some((cached_index, cached_hand, cached))
                if cached_index == index.0 && cached_hand == config.hand =>
            {
                cached
            }
            _ => {
                let cached = grip_for(&self.context, index, config.hand);
                self.grip = Some((index.0, config.hand, cached));
                cached
            }
        };
        let main = pose::overlay_transform(
            config.place,
            config.hand,
            &grip,
            self.main_size.0,
            self.main_size.1,
        );
        let transform = match kind {
            Kind::Main => main,
            Kind::Party => pose::party(
                &main,
                config.place,
                config.hand,
                self.main_size,
                size,
                pose::SIDE_GAP_METERS * size.0 / WIDTH_METERS,
            ),
        };
        Some((index.0, transform))
    }
}

impl VrOverlay {
    pub(crate) fn new() -> Self {
        VrOverlay {
            inner: None,
            last_try: None,
            config: VrConfig::default(),
        }
    }

    pub(crate) fn set_config(&mut self, config: VrConfig) {
        self.config = config;
    }

    fn try_init(&mut self) {
        self.last_try = Some(Instant::now());
        if !process::is_running("vrserver.exe") {
            return;
        }
        // SAFETY: this runs only while `inner` is None, which means no other context is live.
        let Ok(context) = (unsafe { openvr::init(openvr::ApplicationType::Overlay) }) else {
            return;
        };
        let Some(main) = Slot::create(&context, Kind::Main, true) else {
            return;
        };
        self.inner = Some(Inner {
            context,
            main,
            party: None,
            was_party_tried: false,
            grip: None,
            main_size: (0.0, 0.0),
        });
    }

    pub(crate) fn status(&self) -> VrStatus {
        match &self.inner {
            None => VrStatus::Off,
            Some(inner) if inner.main.failures > 0 => VrStatus::Failing,
            Some(_) => VrStatus::On,
        }
    }

    pub(crate) fn submit(&mut self, panel: &Panel<'_>) {
        let frame = &VrFrame {
            rgba: panel.rgba,
            width: panel.width,
            height: panel.height,
            has_changed: panel.has_changed,
            is_visible: panel.is_visible,
            alpha: panel.alpha,
            width_meters: pose::panel_width(self.config.place, WIDTH_METERS * panel.scale),
        };
        if self.inner.is_none() {
            let is_due = self
                .last_try
                .is_none_or(|attempted| attempted.elapsed().as_secs() >= RETRY_SECS);
            if is_due {
                self.try_init();
            }
        }
        let config = self.config;
        let Some(inner) = self.inner.as_mut() else {
            return;
        };
        let size = frame_size(frame);
        if size.1 > 0.0 {
            inner.main_size = size;
        }
        let target = inner.target(config, Kind::Main, size);
        inner.main.push(&inner.context, frame, target);
        if inner.main.failures >= MAX_FAILURES {
            self.inner = None;
        }
    }

    pub(crate) fn submit_party(&mut self, panel: &Panel<'_>) {
        let config = self.config;
        let frame = &VrFrame {
            rgba: panel.rgba,
            width: panel.width,
            height: panel.height,
            has_changed: panel.has_changed,
            is_visible: panel.is_visible,
            alpha: panel.alpha,
            width_meters: pose::panel_width(config.place, WIDTH_METERS * panel.scale),
        };
        let Some(inner) = self.inner.as_mut() else {
            return;
        };
        if inner.party.is_none() {
            if !frame.is_visible || inner.was_party_tried {
                return;
            }
            inner.was_party_tried = true;
            inner.party = Slot::create(&inner.context, Kind::Party, false);
        }
        let size = frame_size(frame);
        let target = inner.target(config, Kind::Party, size);
        let Some(slot) = inner.party.as_mut() else {
            return;
        };
        debug_assert_eq!(slot.kind, Kind::Party);
        if slot.failures >= MAX_FAILURES {
            return;
        }
        slot.push(&inner.context, frame, target);
        if slot.failures >= MAX_FAILURES
            && let Ok(mut overlay) = inner.context.overlay()
        {
            let _ = overlay.set_visibility(slot.handle, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_environment(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn config_defaults_to_left_back() {
        let config = config_from("", &no_environment);
        assert_eq!(config, VrConfig::default());
        assert_eq!((config.hand, config.place), (Hand::Left, Place::Back));
    }

    #[test]
    fn config_reads_the_file_and_environment_wins() {
        let text = "hand = Right\nplace=inside\nlook=bar\nbuzz=off\njunk\n=\nhand=sideways\n";
        let config = config_from(text, &no_environment);
        assert_eq!((config.hand, config.place), (Hand::Right, Place::Inside));
        let environment = |key: &str| match key {
            "EHUD_VR_PLACE" => Some("old".to_string()),
            _ => None,
        };
        let config = config_from(text, &environment);
        assert_eq!((config.hand, config.place), (Hand::Right, Place::Old));
    }

    #[test]
    fn oversized_config_text_is_ignored_safely() {
        let long = format!("hand={}\nplace={}\n", "x".repeat(100_000), "é".repeat(5000));
        assert_eq!(config_from(&long, &no_environment), VrConfig::default());
    }

    #[test]
    fn grip_sanity_check_rejects_garbage() {
        assert!(is_plausible_grip(&pose::component(
            pose::TOUCH_GRIP.0,
            pose::TOUCH_GRIP.1
        )));
        let mut far = pose::component(pose::INDEX_GRIP.0, pose::INDEX_GRIP.1);
        far[2][3] = 0.5;
        assert!(!is_plausible_grip(&far));
        assert!(!is_plausible_grip(&[[0.0; 4]; 3]));
        let mut not_a_number = pose::OLD_TRANSFORM;
        not_a_number[0][0] = f32::NAN;
        assert!(!is_plausible_grip(&not_a_number));
        assert!(!is_plausible_grip(&pose::mirror(&pose::from_axes(
            [-1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0; 3]
        ))));
    }

    #[test]
    fn frame_height_follows_the_texture_aspect() {
        let frame = VrFrame {
            rgba: &[],
            width: 480,
            height: 240,
            has_changed: false,
            is_visible: true,
            alpha: 1.0,
            width_meters: pose::BACK_WIDTH_METERS,
        };
        let (width_meters, height_meters) = frame_size(&frame);
        assert_eq!(width_meters, pose::BACK_WIDTH_METERS);
        assert!((height_meters - pose::BACK_WIDTH_METERS / 2.0).abs() < 1e-6);
        assert_eq!(frame_size(&VrFrame { width: 0, ..frame }).1, 0.0);
    }

    #[test]
    fn party_overlay_sits_beside_the_main_one_with_tops_aligned() {
        let main_height = |size_scale: f32| WIDTH_METERS * size_scale * 640.0 / 360.0;
        let party_height = |size_scale: f32| WIDTH_METERS * size_scale * 392.0 / 360.0;
        for scale in [0.5f32, 1.0, 1.5, 2.0] {
            let main_size = (WIDTH_METERS * scale, main_height(scale));
            let party_size = (WIDTH_METERS * scale, party_height(scale));
            let matrix = pose::OLD_TRANSFORM;
            let party_transform = pose::party(
                &matrix,
                Place::Old,
                Hand::Left,
                main_size,
                party_size,
                pose::SIDE_GAP_METERS * party_size.0 / WIDTH_METERS,
            );
            for row in 0..3 {
                for column in 0..3 {
                    assert_eq!(matrix[row][column], party_transform[row][column]);
                }
            }
            let main_top = matrix[2][3] + main_height(scale) / 2.0;
            let party_top = party_transform[2][3] + party_height(scale) / 2.0;
            assert!((main_top - party_top).abs() < 0.001, "{scale}");
            let gap = (party_transform[0][3] - matrix[0][3]) - WIDTH_METERS * scale;
            assert!((gap - 0.02 * scale).abs() < 0.0005, "{scale} {gap}");
        }
    }
}
