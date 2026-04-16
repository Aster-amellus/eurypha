//! Stable protocol types and schemas for Eurypha.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

pub const TRIAL_LOG_PROTOCOL_VERSION: &str = "trial_log/v1alpha1";
pub const REPORT_PROTOCOL_VERSION: &str = "assessment_report/v1alpha1";
pub const MODEL_VERSION_SPEC: &str = "eurypha-mvp-se-grid-v1alpha1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StimulusKindV1Alpha1 {
    #[serde(rename = "tumbling_e_4afc")]
    TumblingE4afc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenOrientationV1Alpha1 {
    Portrait,
    Landscape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LuminanceModeV1Alpha1 {
    LockedHigh,
    LockedMedium,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssessmentStatusV1Alpha1 {
    Ok,
    Indeterminate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityFlagV1Alpha1 {
    MissingDisplayCalibration,
    TaskUnderstandingFailed,
    InsufficientFarPointData,
    PosteriorBimodal,
    WideCredibleInterval,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisplayCalibrationV1Alpha1 {
    pub pitch_x_mm: f64,
    pub pitch_y_mm: f64,
    pub active_width_px: u32,
    pub active_height_px: u32,
    pub zoom_factor: f64,
    pub orientation: ScreenOrientationV1Alpha1,
    pub luminance_mode: LuminanceModeV1Alpha1,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BaselineAcuityTrialV1Alpha1 {
    pub correct: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BaselineAcuityBlockV1Alpha1 {
    pub stimulus: StimulusKindV1Alpha1,
    pub trials: Vec<BaselineAcuityTrialV1Alpha1>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FarPointTrialV1Alpha1 {
    pub viewing_distance_m: f64,
    pub correct: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FarPointBlockV1Alpha1 {
    pub stimulus: StimulusKindV1Alpha1,
    pub trials: Vec<FarPointTrialV1Alpha1>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TrialBlockV1Alpha1 {
    BaselineAcuity(BaselineAcuityBlockV1Alpha1),
    FarPoint(FarPointBlockV1Alpha1),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrialLogV1Alpha1 {
    pub protocol_version: String,
    pub eye: String,
    pub display_calibration: Option<DisplayCalibrationV1Alpha1>,
    pub blocks: Vec<TrialBlockV1Alpha1>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssessmentReportV1Alpha1 {
    pub protocol_version: String,
    pub status: AssessmentStatusV1Alpha1,
    pub estimate_map_diopters: Option<f64>,
    pub estimate_mean_diopters: Option<f64>,
    pub credible_interval_95_diopters: Option<[f64; 2]>,
    pub posterior_entropy: Option<f64>,
    pub quality_flags: Vec<QualityFlagV1Alpha1>,
    pub sensor_uncertainty_summary: String,
    pub model_version_hash: String,
}

impl TrialLogV1Alpha1 {
    pub fn from_json_str(input: &str) -> serde_json::Result<Self> {
        serde_json::from_str(input)
    }

    pub fn to_json_pretty(&self) -> serde_json::Result<String> {
        serde_json::to_string_pretty(self)
    }

    pub fn baseline_block(&self) -> Result<Option<&BaselineAcuityBlockV1Alpha1>, String> {
        let mut blocks = self.blocks.iter().filter_map(|block| match block {
            TrialBlockV1Alpha1::BaselineAcuity(block) => Some(block),
            TrialBlockV1Alpha1::FarPoint(_) => None,
        });
        let first = blocks.next();
        if blocks.next().is_some() {
            return Err("trial log contains multiple baseline_acuity blocks".to_string());
        }
        Ok(first)
    }

    pub fn far_point_block(&self) -> Result<Option<&FarPointBlockV1Alpha1>, String> {
        let mut blocks = self.blocks.iter().filter_map(|block| match block {
            TrialBlockV1Alpha1::BaselineAcuity(_) => None,
            TrialBlockV1Alpha1::FarPoint(block) => Some(block),
        });
        let first = blocks.next();
        if blocks.next().is_some() {
            return Err("trial log contains multiple far_point blocks".to_string());
        }
        Ok(first)
    }
}

impl AssessmentReportV1Alpha1 {
    pub fn to_json_pretty(&self) -> serde_json::Result<String> {
        serde_json::to_string_pretty(self)
    }
}

pub fn stable_model_version_hash() -> String {
    const OFFSET: u64 = 0xcbf29ce484222325;
    const PRIME: u64 = 0x100000001b3;

    let mut hash = OFFSET;
    for byte in MODEL_VERSION_SPEC.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(PRIME);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_trial_log_json() {
        let log = TrialLogV1Alpha1 {
            protocol_version: TRIAL_LOG_PROTOCOL_VERSION.to_string(),
            eye: "right".to_string(),
            display_calibration: Some(DisplayCalibrationV1Alpha1 {
                pitch_x_mm: 0.25,
                pitch_y_mm: 0.25,
                active_width_px: 2560,
                active_height_px: 1664,
                zoom_factor: 1.0,
                orientation: ScreenOrientationV1Alpha1::Landscape,
                luminance_mode: LuminanceModeV1Alpha1::LockedMedium,
            }),
            blocks: vec![
                TrialBlockV1Alpha1::BaselineAcuity(BaselineAcuityBlockV1Alpha1 {
                    stimulus: StimulusKindV1Alpha1::TumblingE4afc,
                    trials: vec![BaselineAcuityTrialV1Alpha1 { correct: true }; 8],
                }),
                TrialBlockV1Alpha1::FarPoint(FarPointBlockV1Alpha1 {
                    stimulus: StimulusKindV1Alpha1::TumblingE4afc,
                    trials: vec![FarPointTrialV1Alpha1 {
                        viewing_distance_m: 0.5,
                        correct: true,
                    }],
                }),
            ],
        };

        let json = log.to_json_pretty().expect("serialize");
        let reparsed = TrialLogV1Alpha1::from_json_str(&json).expect("parse");
        assert_eq!(reparsed, log);
    }

    #[test]
    fn stable_hash_is_deterministic() {
        assert_eq!(stable_model_version_hash(), stable_model_version_hash());
        assert_eq!(stable_model_version_hash().len(), 16);
    }

    #[test]
    fn repeated_baseline_blocks_are_rejected() {
        let log = TrialLogV1Alpha1 {
            protocol_version: TRIAL_LOG_PROTOCOL_VERSION.to_string(),
            eye: "right".to_string(),
            display_calibration: None,
            blocks: vec![
                TrialBlockV1Alpha1::BaselineAcuity(BaselineAcuityBlockV1Alpha1 {
                    stimulus: StimulusKindV1Alpha1::TumblingE4afc,
                    trials: vec![BaselineAcuityTrialV1Alpha1 { correct: true }; 8],
                }),
                TrialBlockV1Alpha1::BaselineAcuity(BaselineAcuityBlockV1Alpha1 {
                    stimulus: StimulusKindV1Alpha1::TumblingE4afc,
                    trials: vec![BaselineAcuityTrialV1Alpha1 { correct: true }; 8],
                }),
            ],
        };

        let error = log.baseline_block().expect_err("duplicate block must fail");
        assert!(error.contains("multiple baseline_acuity blocks"));
    }

    #[test]
    fn repeated_far_point_blocks_are_rejected() {
        let log = TrialLogV1Alpha1 {
            protocol_version: TRIAL_LOG_PROTOCOL_VERSION.to_string(),
            eye: "right".to_string(),
            display_calibration: None,
            blocks: vec![
                TrialBlockV1Alpha1::FarPoint(FarPointBlockV1Alpha1 {
                    stimulus: StimulusKindV1Alpha1::TumblingE4afc,
                    trials: vec![FarPointTrialV1Alpha1 {
                        viewing_distance_m: 0.5,
                        correct: true,
                    }],
                }),
                TrialBlockV1Alpha1::FarPoint(FarPointBlockV1Alpha1 {
                    stimulus: StimulusKindV1Alpha1::TumblingE4afc,
                    trials: vec![FarPointTrialV1Alpha1 {
                        viewing_distance_m: 0.55,
                        correct: false,
                    }],
                }),
            ],
        };

        let error = log.far_point_block().expect_err("duplicate block must fail");
        assert!(error.contains("multiple far_point blocks"));
    }
}
