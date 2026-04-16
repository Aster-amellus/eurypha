//! Analytic runtime optics models for Eurypha.
#![forbid(unsafe_code)]

const GUESS_RATE: f64 = 0.25;
const PERFORMANCE_RANGE: f64 = 0.75;
const BLUR_THRESHOLD_DIOPTERS: f64 = 0.25;
const LOGISTIC_WIDTH_DIOPTERS: f64 = 0.08;

pub fn far_point_correct_probability(
    spherical_equivalent_diopters: f64,
    accommodation_bias_diopters: f64,
    viewing_distance_m: f64,
) -> Result<f64, String> {
    if !viewing_distance_m.is_finite() || viewing_distance_m <= 0.0 {
        return Err(format!(
            "viewing distance must be positive and finite, got {viewing_distance_m}"
        ));
    }

    let vergence_demand = 1.0 / viewing_distance_m;
    let residual_defocus =
        spherical_equivalent_diopters + vergence_demand - accommodation_bias_diopters;
    let blur = residual_defocus.abs();
    let activation = (BLUR_THRESHOLD_DIOPTERS - blur) / LOGISTIC_WIDTH_DIOPTERS;
    let logistic = 1.0 / (1.0 + (-activation).exp());
    Ok(GUESS_RATE + PERFORMANCE_RANGE * logistic)
}

#[cfg(test)]
mod tests {
    use super::far_point_correct_probability;

    #[test]
    fn probability_peaks_near_far_point() {
        let at_far_point = far_point_correct_probability(-2.0, 0.0, 0.5).expect("valid");
        let away_from_far_point = far_point_correct_probability(-2.0, 0.0, 1.0).expect("valid");
        assert!(at_far_point > away_from_far_point);
    }

    #[test]
    fn larger_blur_reduces_probability() {
        let low_blur = far_point_correct_probability(-1.0, 0.0, 1.0).expect("valid");
        let high_blur = far_point_correct_probability(-3.0, 0.0, 1.0).expect("valid");
        assert!(low_blur > high_blur);
    }

    #[test]
    fn invalid_distance_is_rejected() {
        let error = far_point_correct_probability(-2.0, 0.0, 0.0).expect_err("must fail");
        assert!(error.contains("viewing distance must be positive and finite"));
    }
}
