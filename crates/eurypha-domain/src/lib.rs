//! Core domain models for Eurypha.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;

use eurypha_display::is_display_calibration_valid;
use eurypha_optics_analytic::far_point_correct_probability;
use eurypha_protocol::{
    AssessmentReportV1Alpha1, BaselineAcuityBlockV1Alpha1, FarPointBlockV1Alpha1,
    MODEL_VERSION_SPEC, REPORT_PROTOCOL_VERSION, StimulusKindV1Alpha1, TRIAL_LOG_PROTOCOL_VERSION,
    TrialLogV1Alpha1, stable_model_version_hash,
};
use eurypha_qc::{QcContext, evaluate_qc};
use eurypha_solver::solve_grid_posterior;

const GRID_MIN_DIOPTERS: f64 = -8.0;
const GRID_MAX_DIOPTERS: f64 = 2.0;
const GRID_STEP_DIOPTERS: f64 = 0.25;
const MIN_BASELINE_TRIALS: usize = 8;
const MIN_BASELINE_ACCURACY: f64 = 0.75;
const MIN_FAR_POINT_TRIALS: usize = 5;
const MIN_FAR_POINT_DISTANCES: usize = 2;
const ACCOMMODATION_PRIOR: [(f64, f64); 3] = [(-0.5, 0.2), (0.0, 0.6), (0.5, 0.2)];

#[derive(Debug, Clone, PartialEq)]
pub struct BaselineSummary {
    pub trial_count: usize,
    pub accuracy: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FarPointSummary {
    pub trial_count: usize,
    pub distinct_distances: usize,
    pub has_sufficient_data: bool,
}

pub fn analyze_trial_log(log: &TrialLogV1Alpha1) -> Result<AssessmentReportV1Alpha1, String> {
    if log.protocol_version != TRIAL_LOG_PROTOCOL_VERSION {
        return Err(format!(
            "unsupported protocol version: expected {TRIAL_LOG_PROTOCOL_VERSION}, got {}",
            log.protocol_version
        ));
    }

    let baseline_block = log.baseline_block()?;
    let far_point_block = log.far_point_block()?;
    let baseline = evaluate_baseline(baseline_block);
    let far_point = evaluate_far_point(far_point_block)?;
    let has_valid_display_calibration =
        is_display_calibration_valid(log.display_calibration.as_ref());
    let should_compute_estimate =
        has_valid_display_calibration && baseline.passed && far_point.has_sufficient_data;

    let posterior = if should_compute_estimate {
        let far_point_block = far_point_block
            .ok_or_else(|| "missing far-point block after validation".to_string())?;
        Some(run_solver(far_point_block)?)
    } else {
        None
    };

    let context = QcContext {
        has_valid_display_calibration,
        baseline_passed: baseline.passed,
        far_point_has_sufficient_data: far_point.has_sufficient_data,
        posterior_is_bimodal: posterior
            .as_ref()
            .map(|posterior| posterior.is_bimodal)
            .unwrap_or(false),
        credible_interval_width_diopters: posterior.as_ref().map(|posterior| {
            posterior.credible_interval_95_diopters[1] - posterior.credible_interval_95_diopters[0]
        }),
    };
    let (status, quality_flags) = evaluate_qc(&context);

    Ok(AssessmentReportV1Alpha1 {
        protocol_version: REPORT_PROTOCOL_VERSION.to_string(),
        status,
        estimate_map_diopters: posterior
            .as_ref()
            .map(|posterior| round_two(posterior.estimate_map_diopters)),
        estimate_mean_diopters: posterior
            .as_ref()
            .map(|posterior| round_two(posterior.estimate_mean_diopters)),
        credible_interval_95_diopters: posterior.as_ref().map(|posterior| {
            [
                round_two(posterior.credible_interval_95_diopters[0]),
                round_two(posterior.credible_interval_95_diopters[1]),
            ]
        }),
        posterior_entropy: posterior
            .as_ref()
            .map(|posterior| round_three(posterior.posterior_entropy)),
        quality_flags,
        sensor_uncertainty_summary: sensor_uncertainty_summary(
            has_valid_display_calibration,
            &baseline,
            &far_point,
        ),
        model_version_hash: stable_model_version_hash(),
    })
}

pub fn evaluate_baseline(block: Option<&BaselineAcuityBlockV1Alpha1>) -> BaselineSummary {
    let Some(block) = block else {
        return BaselineSummary {
            trial_count: 0,
            accuracy: 0.0,
            passed: false,
        };
    };
    validate_stimulus(block.stimulus).expect("baseline stimulus must be supported");

    let trial_count = block.trials.len();
    let correct_count = block.trials.iter().filter(|trial| trial.correct).count();
    let accuracy = if trial_count == 0 {
        0.0
    } else {
        correct_count as f64 / trial_count as f64
    };
    BaselineSummary {
        trial_count,
        accuracy,
        passed: trial_count >= MIN_BASELINE_TRIALS && accuracy >= MIN_BASELINE_ACCURACY,
    }
}

pub fn evaluate_far_point(block: Option<&FarPointBlockV1Alpha1>) -> Result<FarPointSummary, String> {
    let Some(block) = block else {
        return Ok(FarPointSummary {
            trial_count: 0,
            distinct_distances: 0,
            has_sufficient_data: false,
        });
    };
    validate_stimulus(block.stimulus).expect("far-point stimulus must be supported");
    validate_far_point_trials(block)?;

    let trial_count = block.trials.len();
    let distinct_distances = block
        .trials
        .iter()
        .map(|trial| (trial.viewing_distance_m * 1000.0).round() as i64)
        .collect::<BTreeSet<_>>()
        .len();
    Ok(FarPointSummary {
        trial_count,
        distinct_distances,
        has_sufficient_data: trial_count >= MIN_FAR_POINT_TRIALS
            && distinct_distances >= MIN_FAR_POINT_DISTANCES,
    })
}

fn run_solver(
    block: &FarPointBlockV1Alpha1,
) -> Result<eurypha_solver::GridPosteriorSummary, String> {
    let grid = diopter_grid();
    let log_weights = grid
        .iter()
        .map(|grid_diopters| -> Result<f64, String> {
            Ok(ACCOMMODATION_PRIOR
                .iter()
                .map(
                    |(accommodation_bias_diopters, prior_weight)| -> Result<f64, String> {
                        let trial_log_likelihood = block
                            .trials
                            .iter()
                            .try_fold(0.0, |accumulator, trial| {
                                let probability = far_point_correct_probability(
                                    *grid_diopters,
                                    *accommodation_bias_diopters,
                                    trial.viewing_distance_m,
                                )
                                .map_err(|error| {
                                    format!(
                                        "invalid far-point trial at distance {} m: {error}",
                                        trial.viewing_distance_m
                                    )
                                })?
                                .clamp(1e-6, 1.0 - 1e-6);
                                let likelihood = if trial.correct {
                                    probability.ln()
                                } else {
                                    (1.0 - probability).ln()
                                };
                                Ok::<f64, String>(accumulator + likelihood)
                            })?;
                        Ok(prior_weight.ln() + trial_log_likelihood)
                    },
                )
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .reduce(logsumexp_pair)
                .unwrap_or(f64::NEG_INFINITY))
        })
        .collect::<Result<Vec<_>, _>>()?;
    solve_grid_posterior(&grid, &log_weights)
}

fn validate_stimulus(stimulus: StimulusKindV1Alpha1) -> Result<(), String> {
    match stimulus {
        StimulusKindV1Alpha1::TumblingE4afc => Ok(()),
    }
}

fn validate_far_point_trials(block: &FarPointBlockV1Alpha1) -> Result<(), String> {
    for (index, trial) in block.trials.iter().enumerate() {
        if !trial.viewing_distance_m.is_finite() || trial.viewing_distance_m <= 0.0 {
            return Err(format!(
                "far_point trial {index} has non-positive or non-finite viewing_distance_m: {}",
                trial.viewing_distance_m
            ));
        }
    }
    Ok(())
}

fn diopter_grid() -> Vec<f64> {
    let steps = ((GRID_MAX_DIOPTERS - GRID_MIN_DIOPTERS) / GRID_STEP_DIOPTERS).round() as usize;
    (0..=steps)
        .map(|index| GRID_MIN_DIOPTERS + index as f64 * GRID_STEP_DIOPTERS)
        .collect()
}

fn logsumexp_pair(left: f64, right: f64) -> f64 {
    if left.is_infinite() && left.is_sign_negative() {
        return right;
    }
    if right.is_infinite() && right.is_sign_negative() {
        return left;
    }
    let max = left.max(right);
    max + ((left - max).exp() + (right - max).exp()).ln()
}

fn round_two(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn round_three(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

fn sensor_uncertainty_summary(
    has_valid_display_calibration: bool,
    baseline: &BaselineSummary,
    far_point: &FarPointSummary,
) -> String {
    format!(
        "manual_display_calibration={}; no_live_sensors=true; baseline_trials={}; far_point_trials={}; distinct_far_point_distances={}; model={}",
        has_valid_display_calibration,
        baseline.trial_count,
        far_point.trial_count,
        far_point.distinct_distances,
        MODEL_VERSION_SPEC,
    )
}

pub fn demo_fixture_paths() -> (std::path::PathBuf, std::path::PathBuf) {
    let workspace_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root");
    (
        workspace_root.join("fixtures/smoke/baseline-far-point-ok-trial-log.json"),
        workspace_root.join("fixtures/smoke/baseline-far-point-ok-report.json"),
    )
}

pub fn load_demo_trial_log() -> Result<TrialLogV1Alpha1, String> {
    let (trial_log_path, _) = demo_fixture_paths();
    let input = std::fs::read_to_string(&trial_log_path)
        .map_err(|error| format!("failed to read {}: {error}", trial_log_path.display()))?;
    TrialLogV1Alpha1::from_json_str(&input)
        .map_err(|error| format!("failed to parse {}: {error}", trial_log_path.display()))
}

pub fn load_demo_report() -> Result<AssessmentReportV1Alpha1, String> {
    let (_, report_path) = demo_fixture_paths();
    let input = std::fs::read_to_string(&report_path)
        .map_err(|error| format!("failed to read {}: {error}", report_path.display()))?;
    serde_json::from_str(&input)
        .map_err(|error| format!("failed to parse {}: {error}", report_path.display()))
}

#[cfg(test)]
mod tests {
    use super::{analyze_trial_log, evaluate_baseline, evaluate_far_point};
    use eurypha_protocol::{
        BaselineAcuityBlockV1Alpha1, BaselineAcuityTrialV1Alpha1, DisplayCalibrationV1Alpha1,
        FarPointBlockV1Alpha1, FarPointTrialV1Alpha1, LuminanceModeV1Alpha1, QualityFlagV1Alpha1,
        ScreenOrientationV1Alpha1, StimulusKindV1Alpha1, TRIAL_LOG_PROTOCOL_VERSION,
        TrialBlockV1Alpha1, TrialLogV1Alpha1,
    };

    fn calibration() -> DisplayCalibrationV1Alpha1 {
        DisplayCalibrationV1Alpha1 {
            pitch_x_mm: 0.25,
            pitch_y_mm: 0.25,
            active_width_px: 2560,
            active_height_px: 1664,
            zoom_factor: 1.0,
            orientation: ScreenOrientationV1Alpha1::Landscape,
            luminance_mode: LuminanceModeV1Alpha1::LockedMedium,
        }
    }

    #[test]
    fn baseline_requires_accuracy_and_trial_count() {
        let failing = BaselineAcuityBlockV1Alpha1 {
            stimulus: StimulusKindV1Alpha1::TumblingE4afc,
            trials: vec![
                BaselineAcuityTrialV1Alpha1 { correct: true },
                BaselineAcuityTrialV1Alpha1 { correct: true },
                BaselineAcuityTrialV1Alpha1 { correct: true },
                BaselineAcuityTrialV1Alpha1 { correct: true },
                BaselineAcuityTrialV1Alpha1 { correct: true },
                BaselineAcuityTrialV1Alpha1 { correct: false },
                BaselineAcuityTrialV1Alpha1 { correct: false },
                BaselineAcuityTrialV1Alpha1 { correct: false },
            ],
        };
        assert!(!evaluate_baseline(Some(&failing)).passed);
    }

    #[test]
    fn far_point_requires_multiple_distances() {
        let block = FarPointBlockV1Alpha1 {
            stimulus: StimulusKindV1Alpha1::TumblingE4afc,
            trials: vec![
                FarPointTrialV1Alpha1 {
                    viewing_distance_m: 0.5,
                    correct: true,
                };
                5
            ],
        };
        assert!(
            !evaluate_far_point(Some(&block))
                .expect("valid far-point block")
                .has_sufficient_data
        );
    }

    #[test]
    fn analysis_returns_indeterminate_when_calibration_missing() {
        let log = TrialLogV1Alpha1 {
            protocol_version: TRIAL_LOG_PROTOCOL_VERSION.to_string(),
            eye: "right".to_string(),
            display_calibration: None,
            blocks: vec![
                TrialBlockV1Alpha1::BaselineAcuity(BaselineAcuityBlockV1Alpha1 {
                    stimulus: StimulusKindV1Alpha1::TumblingE4afc,
                    trials: vec![BaselineAcuityTrialV1Alpha1 { correct: true }; 8],
                }),
                TrialBlockV1Alpha1::FarPoint(FarPointBlockV1Alpha1 {
                    stimulus: StimulusKindV1Alpha1::TumblingE4afc,
                    trials: vec![
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.45,
                            correct: true,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.50,
                            correct: true,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.55,
                            correct: true,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.60,
                            correct: false,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.65,
                            correct: false,
                        },
                    ],
                }),
            ],
        };

        let report = analyze_trial_log(&log).expect("report");
        assert!(report.estimate_map_diopters.is_none());
        assert!(
            report
                .quality_flags
                .contains(&QualityFlagV1Alpha1::MissingDisplayCalibration)
        );
    }

    #[test]
    fn analysis_returns_estimate_for_valid_fixture_shape() {
        let log = TrialLogV1Alpha1 {
            protocol_version: TRIAL_LOG_PROTOCOL_VERSION.to_string(),
            eye: "right".to_string(),
            display_calibration: Some(calibration()),
            blocks: vec![
                TrialBlockV1Alpha1::BaselineAcuity(BaselineAcuityBlockV1Alpha1 {
                    stimulus: StimulusKindV1Alpha1::TumblingE4afc,
                    trials: vec![
                        BaselineAcuityTrialV1Alpha1 { correct: true },
                        BaselineAcuityTrialV1Alpha1 { correct: true },
                        BaselineAcuityTrialV1Alpha1 { correct: true },
                        BaselineAcuityTrialV1Alpha1 { correct: true },
                        BaselineAcuityTrialV1Alpha1 { correct: true },
                        BaselineAcuityTrialV1Alpha1 { correct: true },
                        BaselineAcuityTrialV1Alpha1 { correct: false },
                        BaselineAcuityTrialV1Alpha1 { correct: true },
                    ],
                }),
                TrialBlockV1Alpha1::FarPoint(FarPointBlockV1Alpha1 {
                    stimulus: StimulusKindV1Alpha1::TumblingE4afc,
                    trials: vec![
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.40,
                            correct: false,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.45,
                            correct: true,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.50,
                            correct: true,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.55,
                            correct: true,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.70,
                            correct: false,
                        },
                    ],
                }),
            ],
        };

        let report = analyze_trial_log(&log).expect("report");
        assert!(report.estimate_map_diopters.is_some());
        assert!(report.credible_interval_95_diopters.is_some());
    }

    #[test]
    fn analysis_rejects_invalid_far_point_distance() {
        let log = TrialLogV1Alpha1 {
            protocol_version: TRIAL_LOG_PROTOCOL_VERSION.to_string(),
            eye: "right".to_string(),
            display_calibration: Some(calibration()),
            blocks: vec![
                TrialBlockV1Alpha1::BaselineAcuity(BaselineAcuityBlockV1Alpha1 {
                    stimulus: StimulusKindV1Alpha1::TumblingE4afc,
                    trials: vec![BaselineAcuityTrialV1Alpha1 { correct: true }; 8],
                }),
                TrialBlockV1Alpha1::FarPoint(FarPointBlockV1Alpha1 {
                    stimulus: StimulusKindV1Alpha1::TumblingE4afc,
                    trials: vec![
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.45,
                            correct: true,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.0,
                            correct: false,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.55,
                            correct: true,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.60,
                            correct: false,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.65,
                            correct: false,
                        },
                    ],
                }),
            ],
        };

        let error = analyze_trial_log(&log).expect_err("invalid distance must fail");
        assert!(error.contains("non-positive or non-finite viewing_distance_m"));
    }

    #[test]
    fn analysis_rejects_repeated_far_point_blocks() {
        let log = TrialLogV1Alpha1 {
            protocol_version: TRIAL_LOG_PROTOCOL_VERSION.to_string(),
            eye: "right".to_string(),
            display_calibration: Some(calibration()),
            blocks: vec![
                TrialBlockV1Alpha1::BaselineAcuity(BaselineAcuityBlockV1Alpha1 {
                    stimulus: StimulusKindV1Alpha1::TumblingE4afc,
                    trials: vec![BaselineAcuityTrialV1Alpha1 { correct: true }; 8],
                }),
                TrialBlockV1Alpha1::FarPoint(FarPointBlockV1Alpha1 {
                    stimulus: StimulusKindV1Alpha1::TumblingE4afc,
                    trials: vec![
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.45,
                            correct: true,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.50,
                            correct: true,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.55,
                            correct: false,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.60,
                            correct: false,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.65,
                            correct: false,
                        },
                    ],
                }),
                TrialBlockV1Alpha1::FarPoint(FarPointBlockV1Alpha1 {
                    stimulus: StimulusKindV1Alpha1::TumblingE4afc,
                    trials: vec![
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.70,
                            correct: false,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.75,
                            correct: false,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.80,
                            correct: false,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.85,
                            correct: false,
                        },
                        FarPointTrialV1Alpha1 {
                            viewing_distance_m: 0.90,
                            correct: false,
                        },
                    ],
                }),
            ],
        };

        let error = analyze_trial_log(&log).expect_err("duplicate block must fail");
        assert!(error.contains("multiple far_point blocks"));
    }
}
