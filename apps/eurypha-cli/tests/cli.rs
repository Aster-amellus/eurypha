use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use eurypha_protocol::AssessmentReportV1Alpha1;

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn analyze_outputs_report_json() {
    let fixture = workspace_root().join("fixtures/smoke/baseline-far-point-ok-trial-log.json");
    let output = Command::new(env!("CARGO_BIN_EXE_eurypha-cli"))
        .arg("analyze")
        .arg(&fixture)
        .output()
        .expect("run analyze");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let report: AssessmentReportV1Alpha1 =
        serde_json::from_slice(&output.stdout).expect("parse report");
    assert!(report.estimate_map_diopters.is_some());
    assert_eq!(report.status, eurypha_protocol::AssessmentStatusV1Alpha1::Ok);
}

#[test]
fn invalid_input_returns_non_zero() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("eurypha-invalid-{unique}.json"));
    fs::write(&path, "not json").expect("write invalid json");

    let output = Command::new(env!("CARGO_BIN_EXE_eurypha-cli"))
        .arg("analyze")
        .arg(&path)
        .output()
        .expect("run analyze");

    assert!(!output.status.success());
    let _ = fs::remove_file(path);
}

#[test]
fn smoke_demo_passes() {
    let output = Command::new(env!("CARGO_BIN_EXE_eurypha-cli"))
        .arg("smoke-demo")
        .output()
        .expect("run smoke demo");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}
