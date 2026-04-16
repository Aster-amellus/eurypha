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
) -> f64 {
    let vergence_demand = 1.0 / viewing_distance_m.max(0.05);
    let residual_defocus =
        spherical_equivalent_diopters + vergence_demand - accommodation_bias_diopters;
    let blur = residual_defocus.abs();
    let activation = (BLUR_THRESHOLD_DIOPTERS - blur) / LOGISTIC_WIDTH_DIOPTERS;
    let logistic = 1.0 / (1.0 + (-activation).exp());
    GUESS_RATE + PERFORMANCE_RANGE * logistic
}

#[cfg(test)]
mod tests {
    use super::far_point_correct_probability;

    #[test]
    fn probability_peaks_near_far_point() {
        let at_far_point = far_point_correct_probability(-2.0, 0.0, 0.5);
        let away_from_far_point = far_point_correct_probability(-2.0, 0.0, 1.0);
        assert!(at_far_point > away_from_far_point);
    }

    #[test]
    fn larger_blur_reduces_probability() {
        let low_blur = far_point_correct_probability(-1.0, 0.0, 1.0);
        let high_blur = far_point_correct_probability(-3.0, 0.0, 1.0);
        assert!(low_blur > high_blur);
    }
}
