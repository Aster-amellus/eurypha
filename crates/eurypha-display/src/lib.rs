//! Display geometry and stimulus geometry for Eurypha.
#![forbid(unsafe_code)]

use eurypha_protocol::DisplayCalibrationV1Alpha1;

pub fn is_display_calibration_valid(calibration: Option<&DisplayCalibrationV1Alpha1>) -> bool {
    let Some(calibration) = calibration else {
        return false;
    };

    calibration.pitch_x_mm > 0.0
        && calibration.pitch_y_mm > 0.0
        && calibration.active_width_px > 0
        && calibration.active_height_px > 0
        && calibration.zoom_factor > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use eurypha_protocol::{
        DisplayCalibrationV1Alpha1, LuminanceModeV1Alpha1, ScreenOrientationV1Alpha1,
    };

    fn sample_calibration() -> DisplayCalibrationV1Alpha1 {
        DisplayCalibrationV1Alpha1 {
            pitch_x_mm: 0.27,
            pitch_y_mm: 0.27,
            active_width_px: 2560,
            active_height_px: 1664,
            zoom_factor: 1.0,
            orientation: ScreenOrientationV1Alpha1::Landscape,
            luminance_mode: LuminanceModeV1Alpha1::LockedMedium,
        }
    }

    #[test]
    fn rejects_missing_calibration() {
        assert!(!is_display_calibration_valid(None));
    }

    #[test]
    fn rejects_zero_pitch() {
        let mut calibration = sample_calibration();
        calibration.pitch_x_mm = 0.0;
        assert!(!is_display_calibration_valid(Some(&calibration)));
    }

    #[test]
    fn accepts_manual_calibration() {
        let calibration = sample_calibration();
        assert!(is_display_calibration_valid(Some(&calibration)));
    }
}
