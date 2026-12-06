use crate::hud::render::SizeBounds;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT,
};

pub(super) const RESIZE_BORDER_DP: i32 = 6;
pub(super) const OUTER_RIM_PX: i32 = 2;

fn effective_scale(dpi: u32, scale: f32) -> f32 {
    let valid_dpi = if dpi == 0 { 96 } else { dpi };
    let safe_scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let effective_dpi = crate::numeric::to_u32(
        (crate::numeric::to_f32(valid_dpi) * safe_scale)
            .round()
            .max(1.0),
    );
    crate::numeric::to_f32(effective_dpi) / 96.0
}

fn to_physical(logical: i32, factor: f32) -> i32 {
    crate::numeric::to_i32((crate::numeric::to_f32(logical) * factor).round()).max(1)
}

pub(super) fn resize_border_px(dpi: u32, scale: f32) -> i32 {
    let scaled = (crate::numeric::to_f32(RESIZE_BORDER_DP) * effective_scale(dpi, scale)).round();
    crate::numeric::to_i32(scaled).clamp(3, 12)
}

pub(super) fn edge_hit_test(
    client_x: i32,
    client_y: i32,
    width: i32,
    height: i32,
    border: i32,
) -> Option<u32> {
    if width <= 0 || height <= 0 || border <= 0 {
        return None;
    }
    if client_x < 0 || client_y < 0 || client_x >= width || client_y >= height {
        return None;
    }
    let on_left = client_x < border;
    let on_right = client_x >= width - border;
    let on_top = client_y < border;
    let on_bottom = client_y >= height - border;
    if !(on_left || on_right || on_top || on_bottom) {
        return None;
    }
    let corner = border.saturating_mul(2);
    let near_left = client_x < corner;
    let near_right = client_x >= width - corner;
    let near_top = client_y < corner;
    let near_bottom = client_y >= height - corner;
    if (on_top && near_left) || (on_left && near_top) {
        Some(HTTOPLEFT)
    } else if (on_top && near_right) || (on_right && near_top) {
        Some(HTTOPRIGHT)
    } else if (on_bottom && near_left) || (on_left && near_bottom) {
        Some(HTBOTTOMLEFT)
    } else if (on_bottom && near_right) || (on_right && near_bottom) {
        Some(HTBOTTOMRIGHT)
    } else if on_left {
        Some(HTLEFT)
    } else if on_right {
        Some(HTRIGHT)
    } else if on_top {
        Some(HTTOP)
    } else {
        Some(HTBOTTOM)
    }
}

pub(super) fn physical_bounds(
    bounds: SizeBounds,
    dpi: u32,
    scale: f32,
    work_size: (i32, i32),
) -> ((i32, i32), (i32, i32)) {
    let factor = effective_scale(dpi, scale);
    let (work_width, work_height) = work_size;
    let raw_max_width = to_physical(bounds.max_width, factor);
    let raw_max_height = to_physical(bounds.max_height, factor);
    let max_width = if work_width > 0 {
        raw_max_width.min(work_width)
    } else {
        raw_max_width
    };
    let max_height = if work_height > 0 {
        raw_max_height.min(work_height)
    } else {
        raw_max_height
    };
    let min_width = to_physical(bounds.min_width, factor).min(max_width);
    let min_height = to_physical(bounds.min_height, factor).min(max_height);
    ((min_width, min_height), (max_width, max_height))
}

fn logical_axis(phys: i32, factor: f32, minimum: i32, maximum: i32) -> i32 {
    let mut logical = crate::numeric::to_i32((crate::numeric::to_f32(phys) / factor).round())
        .clamp(minimum, maximum);
    while phys > 0 && logical > minimum && to_physical(logical, factor) > phys {
        logical -= 1;
    }
    logical
}

pub(super) fn logical_from_physical(
    phys_width: i32,
    phys_height: i32,
    dpi: u32,
    scale: f32,
    bounds: SizeBounds,
) -> (i32, i32) {
    let factor = effective_scale(dpi, scale);
    (
        logical_axis(phys_width, factor, bounds.min_width, bounds.max_width),
        logical_axis(phys_height, factor, bounds.min_height, bounds.max_height),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::render::{LOG_SIZE_BOUNDS, PARTY_SIZE_BOUNDS, main_size_bounds};

    #[test]
    fn resize_border_scales_and_clamps() {
        assert_eq!(resize_border_px(96, 1.0), 6);
        assert_eq!(resize_border_px(96, 0.5), 3);
        assert_eq!(resize_border_px(96, 0.4), 3);
        assert_eq!(resize_border_px(96, 0.8), 5);
        assert_eq!(resize_border_px(144, 1.0), 9);
        assert_eq!(resize_border_px(192, 1.0), 12);
        assert_eq!(resize_border_px(192, 1.5), 12);
    }

    #[test]
    fn edge_hit_test_covers_all_edges_corners_and_interior() {
        let width = 360;
        let height = 640;
        let border = 6;
        assert_eq!(edge_hit_test(0, 0, width, height, border), Some(HTTOPLEFT));
        assert_eq!(edge_hit_test(11, 2, width, height, border), Some(HTTOPLEFT));
        assert_eq!(edge_hit_test(2, 11, width, height, border), Some(HTTOPLEFT));
        assert_eq!(
            edge_hit_test(359, 0, width, height, border),
            Some(HTTOPRIGHT)
        );
        assert_eq!(
            edge_hit_test(348, 2, width, height, border),
            Some(HTTOPRIGHT)
        );
        assert_eq!(
            edge_hit_test(357, 11, width, height, border),
            Some(HTTOPRIGHT)
        );
        assert_eq!(
            edge_hit_test(0, 639, width, height, border),
            Some(HTBOTTOMLEFT)
        );
        assert_eq!(
            edge_hit_test(11, 638, width, height, border),
            Some(HTBOTTOMLEFT)
        );
        assert_eq!(
            edge_hit_test(2, 628, width, height, border),
            Some(HTBOTTOMLEFT)
        );
        assert_eq!(
            edge_hit_test(359, 639, width, height, border),
            Some(HTBOTTOMRIGHT)
        );
        assert_eq!(
            edge_hit_test(348, 638, width, height, border),
            Some(HTBOTTOMRIGHT)
        );
        assert_eq!(
            edge_hit_test(357, 628, width, height, border),
            Some(HTBOTTOMRIGHT)
        );
        assert_eq!(edge_hit_test(2, 320, width, height, border), Some(HTLEFT));
        assert_eq!(
            edge_hit_test(357, 320, width, height, border),
            Some(HTRIGHT)
        );
        assert_eq!(edge_hit_test(180, 2, width, height, border), Some(HTTOP));
        assert_eq!(
            edge_hit_test(180, 638, width, height, border),
            Some(HTBOTTOM)
        );
        assert_eq!(edge_hit_test(11, 11, width, height, border), None);
        assert_eq!(edge_hit_test(180, 320, width, height, border), None);
        assert_eq!(edge_hit_test(-1, 10, width, height, border), None);
        assert_eq!(edge_hit_test(360, 10, width, height, border), None);
        assert_eq!(edge_hit_test(10, -1, width, height, border), None);
        assert_eq!(edge_hit_test(10, 640, width, height, border), None);
        assert_eq!(edge_hit_test(0, 0, 0, height, border), None);
        assert_eq!(edge_hit_test(0, 0, width, height, 0), None);
    }

    #[test]
    fn physical_bounds_clamps_to_monitor_work_area() {
        let bounds = main_size_bounds(false);
        assert_eq!(
            physical_bounds(bounds, 96, 1.0, (1920, 1040)),
            ((300, 480), (760, 1040))
        );
        assert_eq!(
            physical_bounds(bounds, 144, 1.0, (2560, 1400)),
            ((450, 720), (1140, 1400))
        );
        assert_eq!(
            physical_bounds(bounds, 192, 1.0, (400, 400)),
            ((400, 400), (400, 400))
        );
    }

    #[test]
    fn logical_from_physical_round_trips_across_dpi_and_scale() {
        let cases = [
            (main_size_bounds(false), (400, 640)),
            (PARTY_SIZE_BOUNDS, (360, 420)),
            (LOG_SIZE_BOUNDS, (480, 600)),
        ];
        for (bounds, (logical_width, logical_height)) in cases {
            for dpi in [96_u32, 144, 192] {
                for scale in [0.8_f32, 1.0, 1.5] {
                    let factor = effective_scale(dpi, scale);
                    let phys_width = to_physical(logical_width, factor);
                    let phys_height = to_physical(logical_height, factor);
                    assert_eq!(
                        logical_from_physical(phys_width, phys_height, dpi, scale, bounds),
                        (logical_width, logical_height)
                    );
                }
            }
        }
        let main_bounds = main_size_bounds(false);
        assert_eq!(
            logical_from_physical(50, 50, 96, 1.0, main_bounds),
            (main_bounds.min_width, main_bounds.min_height)
        );
        assert_eq!(
            logical_from_physical(5000, 5000, 96, 1.0, main_bounds),
            (main_bounds.max_width, main_bounds.max_height)
        );
    }

    #[test]
    fn fractional_dpi_never_exceeds_work_area() {
        let bounds = main_size_bounds(false);
        let work_height = 1040;
        let ((_, _), (max_width, max_height)) =
            physical_bounds(bounds, 96, 1.3, (1920, work_height));
        assert_eq!(max_height, work_height);
        let (logical_width, logical_height) =
            logical_from_physical(max_width, max_height, 96, 1.3, bounds);
        let factor = effective_scale(96, 1.3);
        assert!(to_physical(logical_width, factor) <= max_width);
        assert!(to_physical(logical_height, factor) <= work_height);
        assert_eq!(logical_height, 799);

        for (dpi, scale, work_px) in [(144_u32, 1.0_f32, 1039_i32), (192, 1.0, 1041)] {
            let ((_, _), (bound_w, bound_h)) = physical_bounds(bounds, dpi, scale, (1920, work_px));
            let (out_w, out_h) = logical_from_physical(bound_w, bound_h, dpi, scale, bounds);
            let scaled = effective_scale(dpi, scale);
            assert!(to_physical(out_w, scaled) <= bound_w);
            assert!(to_physical(out_h, scaled) <= work_px);
        }
    }

    #[test]
    fn tight_work_area_with_music_fits_without_clipping() {
        let bounds = main_size_bounds(true);
        let default_size = (
            crate::hud::render::LOGICAL_WIDTH,
            crate::hud::render::main_logical_height(true),
        );
        for (dpi, work) in [
            (96_u32, (1280_i32, 680_i32)),
            (144, (1280, 680)),
            (144, (1366, 728)),
            (168, (1920, 1040)),
        ] {
            let scale = crate::hud::app::fit_scale(dpi, default_size, work);
            let factor = effective_scale(dpi, scale);
            let ((min_w, min_h), (max_w, max_h)) = physical_bounds(bounds, dpi, scale, work);
            assert!(min_w <= max_w && min_h <= max_h);
            assert!(max_w <= work.0 && max_h <= work.1);

            let (out_min_w, out_min_h) = logical_from_physical(min_w, min_h, dpi, scale, bounds);
            assert!(to_physical(out_min_w, factor) <= work.0);
            assert!(to_physical(out_min_h, factor) <= work.1);

            let (out_max_w, out_max_h) = logical_from_physical(max_w, max_h, dpi, scale, bounds);
            assert!(to_physical(out_max_w, factor) <= max_w);
            assert!(to_physical(out_max_h, factor) <= work.1);
        }
    }
}
