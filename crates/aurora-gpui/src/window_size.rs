//! Logical content limits shared by native tracking and saved preferences.
pub const MIN_WIDTH: f32 = 600.;
pub const MIN_HEIGHT: f32 = 500.;
pub const MAX_WIDTH: f32 = 800.;
pub const MAX_HEIGHT: f32 = 1000.;
pub const DEFAULT_WIDTH: f32 = 650.;
pub const DEFAULT_HEIGHT: f32 = 700.;

pub fn clamp(width: f32, height: f32) -> (f32, f32) {
    (
        if width.is_finite() {
            width.clamp(MIN_WIDTH, MAX_WIDTH)
        } else {
            DEFAULT_WIDTH
        },
        if height.is_finite() {
            height.clamp(MIN_HEIGHT, MAX_HEIGHT)
        } else {
            DEFAULT_HEIGHT
        },
    )
}

#[derive(Debug, PartialEq, Eq)]
pub struct TrackingLimits {
    pub min: [i32; 2],
    pub max: [i32; 2],
}

/// Win32 track sizes are physical outer dimensions. Use the current DPI and
/// actual non-client margins rather than treating logical content pixels as
/// native window pixels.
pub fn tracking_limits(dpi: u32, frame: [i32; 2]) -> TrackingLimits {
    let dpi = if dpi == 0 { 96 } else { dpi };
    let physical = |logical: f32, extra: i32| {
        ((logical as u64 * u64::from(dpi)).div_ceil(96) + extra.max(0) as u64).min(i32::MAX as u64)
            as i32
    };
    TrackingLimits {
        min: [
            physical(MIN_WIDTH, frame[0]),
            physical(MIN_HEIGHT, frame[1]),
        ],
        max: [
            physical(MAX_WIDTH, frame[0]),
            physical(MAX_HEIGHT, frame[1]),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracking_bounds_scale_content_and_include_native_margins() {
        for (dpi, frame, min, max) in [
            (96, [0, 0], [600, 500], [800, 1000]),
            (120, [16, 9], [766, 634], [1016, 1259]),
            (144, [24, 14], [924, 764], [1224, 1514]),
            (192, [32, 18], [1232, 1018], [1632, 2018]),
        ] {
            assert_eq!(tracking_limits(dpi, frame), TrackingLimits { min, max });
        }
    }

    #[test]
    fn normal_sizes_are_preserved_and_out_of_range_sizes_restore_within_limits() {
        assert_eq!(clamp(730., 810.), (730., 810.));
        assert_eq!(clamp(200., 300.), (600., 500.));
        assert_eq!(clamp(2000., 1800.), (800., 1000.));
        assert_eq!(clamp(f32::NAN, f32::INFINITY), (650., 700.));
    }
}
