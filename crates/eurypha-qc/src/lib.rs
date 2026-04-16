//! Quality control and indeterminate rules for Eurypha.
#![forbid(unsafe_code)]

use eurypha_protocol::{AssessmentStatusV1Alpha1, QualityFlagV1Alpha1};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct QcContext {
    pub has_valid_display_calibration: bool,
    pub baseline_passed: bool,
    pub far_point_has_sufficient_data: bool,
    pub posterior_is_bimodal: bool,
    pub credible_interval_width_diopters: Option<f64>,
}

pub fn evaluate_qc(context: &QcContext) -> (AssessmentStatusV1Alpha1, Vec<QualityFlagV1Alpha1>) {
    let mut flags = Vec::new();

    if !context.has_valid_display_calibration {
        flags.push(QualityFlagV1Alpha1::MissingDisplayCalibration);
    }
    if !context.baseline_passed {
        flags.push(QualityFlagV1Alpha1::TaskUnderstandingFailed);
    }
    if !context.far_point_has_sufficient_data {
        flags.push(QualityFlagV1Alpha1::InsufficientFarPointData);
    }
    if context.posterior_is_bimodal {
        flags.push(QualityFlagV1Alpha1::PosteriorBimodal);
    }
    if context
        .credible_interval_width_diopters
        .is_some_and(|width| width > 1.5)
    {
        flags.push(QualityFlagV1Alpha1::WideCredibleInterval);
    }

    let status = if flags.is_empty() {
        AssessmentStatusV1Alpha1::Ok
    } else {
        AssessmentStatusV1Alpha1::Indeterminate
    };
    (status, flags)
}

#[cfg(test)]
mod tests {
    use super::{QcContext, evaluate_qc};
    use eurypha_protocol::{AssessmentStatusV1Alpha1, QualityFlagV1Alpha1};

    #[test]
    fn returns_ok_for_clean_context() {
        let context = QcContext {
            has_valid_display_calibration: true,
            baseline_passed: true,
            far_point_has_sufficient_data: true,
            posterior_is_bimodal: false,
            credible_interval_width_diopters: Some(1.0),
        };
        let (status, flags) = evaluate_qc(&context);
        assert_eq!(status, AssessmentStatusV1Alpha1::Ok);
        assert!(flags.is_empty());
    }

    #[test]
    fn adds_expected_flags() {
        let context = QcContext {
            has_valid_display_calibration: false,
            baseline_passed: false,
            far_point_has_sufficient_data: false,
            posterior_is_bimodal: true,
            credible_interval_width_diopters: Some(2.0),
        };
        let (status, flags) = evaluate_qc(&context);
        assert_eq!(status, AssessmentStatusV1Alpha1::Indeterminate);
        assert!(flags.contains(&QualityFlagV1Alpha1::MissingDisplayCalibration));
        assert!(flags.contains(&QualityFlagV1Alpha1::TaskUnderstandingFailed));
        assert!(flags.contains(&QualityFlagV1Alpha1::InsufficientFarPointData));
        assert!(flags.contains(&QualityFlagV1Alpha1::PosteriorBimodal));
        assert!(flags.contains(&QualityFlagV1Alpha1::WideCredibleInterval));
    }
}
