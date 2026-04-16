#![forbid(unsafe_code)]

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{self},
};

use eurypha_domain::{analyze_trial_log, load_demo_report, load_demo_trial_log};
use eurypha_protocol::{AssessmentReportV1Alpha1, AssessmentStatusV1Alpha1, QualityFlagV1Alpha1, TrialLogV1Alpha1};

fn main() {
    if let Err(error) = run(env::args().skip(1).collect()) {
        eprintln!("{error}");
        process::exit(1);
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    match args.as_slice() {
        [] => run_desktop(),
        [command] if command == "smoke" => smoke(),
        _ => Err("usage: eurypha-web-lab [smoke]".to_string()),
    }
}

fn run_desktop() -> Result<(), String> {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            positive_demo_report,
            positive_demo_trial_log_json,
            qc_demo_report,
            qc_demo_trial_log_json,
            analyze_trial_log_json,
        ])
        .run(tauri::generate_context!())
        .map_err(|error| format!("failed to run tauri app: {error}"))
}

fn smoke() -> Result<(), String> {
    let assets = frontend_assets()?;
    assert_smoke(assets.index_html.contains("data-tauri-drag-region"), "custom drag region")?;
    assert_smoke(
        assets.index_html.contains("./styles.css") && assets.index_html.contains("./app.js"),
        "frontend asset references",
    )?;
    assert_smoke(
        assets.app_js.contains("window.__TAURI__?.core") && assets.app_js.contains("positive_demo_report"),
        "tauri invoke shell",
    )?;
    assert_smoke(
        assets.styles_css.contains("--surface-strong") && assets.styles_css.contains(".hero-card"),
        "modern desktop styling",
    )?;

    let positive_report = positive_demo_report()?;
    assert_smoke(positive_report.status == AssessmentStatusV1Alpha1::Ok, "positive demo status")?;
    assert_smoke(
        positive_report.quality_flags.is_empty(),
        "positive demo quality flags",
    )?;

    let qc_report = qc_demo_report()?;
    assert_smoke(
        qc_report.status == AssessmentStatusV1Alpha1::Indeterminate,
        "qc demo status",
    )?;
    assert_smoke(
        qc_report
            .quality_flags
            .contains(&QualityFlagV1Alpha1::WideCredibleInterval),
        "qc demo wide interval flag",
    )?;

    let analyzed_positive = analyze_trial_log_json(positive_demo_trial_log_json()?)?;
    assert_smoke(analyzed_positive == positive_report, "positive analyze command")?;

    let analyzed_qc = analyze_trial_log_json(qc_demo_trial_log_json()?)?;
    assert_smoke(analyzed_qc == qc_report, "qc analyze command")?;

    println!("tauri smoke passed");
    Ok(())
}

fn assert_smoke(condition: bool, label: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(format!("smoke assertion failed: {label}"))
    }
}

#[derive(Debug)]
struct FrontendAssets {
    index_html: String,
    app_js: String,
    styles_css: String,
}

fn frontend_assets() -> Result<FrontendAssets, String> {
    let frontend_root = app_root().join("frontend");
    Ok(FrontendAssets {
        index_html: fs::read_to_string(frontend_root.join("index.html")).map_err(|error| {
            format!(
                "failed to read {}: {error}",
                frontend_root.join("index.html").display()
            )
        })?,
        app_js: fs::read_to_string(frontend_root.join("app.js")).map_err(|error| {
            format!("failed to read {}: {error}", frontend_root.join("app.js").display())
        })?,
        styles_css: fs::read_to_string(frontend_root.join("styles.css")).map_err(|error| {
            format!(
                "failed to read {}: {error}",
                frontend_root.join("styles.css").display()
            )
        })?,
    })
}

fn app_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn qc_fixture_paths() -> (PathBuf, PathBuf) {
    let workspace_root = workspace_root();
    (
        workspace_root.join("fixtures/smoke/baseline-far-point-trial-log.json"),
        workspace_root.join("fixtures/smoke/baseline-far-point-report.json"),
    )
}

fn load_qc_demo_trial_log() -> Result<TrialLogV1Alpha1, String> {
    let (trial_log_path, _) = qc_fixture_paths();
    let input = fs::read_to_string(&trial_log_path)
        .map_err(|error| format!("failed to read {}: {error}", trial_log_path.display()))?;
    TrialLogV1Alpha1::from_json_str(&input)
        .map_err(|error| format!("failed to parse {}: {error}", trial_log_path.display()))
}

fn load_qc_demo_report() -> Result<AssessmentReportV1Alpha1, String> {
    let (_, report_path) = qc_fixture_paths();
    let input = fs::read_to_string(&report_path)
        .map_err(|error| format!("failed to read {}: {error}", report_path.display()))?;
    serde_json::from_str(&input)
        .map_err(|error| format!("failed to parse {}: {error}", report_path.display()))
}

#[tauri::command]
fn positive_demo_report() -> Result<AssessmentReportV1Alpha1, String> {
    load_demo_report()
}

#[tauri::command]
fn positive_demo_trial_log_json() -> Result<String, String> {
    let trial_log = load_demo_trial_log()?;
    trial_log
        .to_json_pretty()
        .map_err(|error| format!("failed to serialize positive demo trial log: {error}"))
}

#[tauri::command]
fn qc_demo_report() -> Result<AssessmentReportV1Alpha1, String> {
    load_qc_demo_report()
}

#[tauri::command]
fn qc_demo_trial_log_json() -> Result<String, String> {
    let trial_log = load_qc_demo_trial_log()?;
    trial_log
        .to_json_pretty()
        .map_err(|error| format!("failed to serialize qc demo trial log: {error}"))
}

#[tauri::command]
fn analyze_trial_log_json(trial_log_json: String) -> Result<AssessmentReportV1Alpha1, String> {
    let trial_log = TrialLogV1Alpha1::from_json_str(&trial_log_json)
        .map_err(|error| format!("failed to parse trial log: {error}"))?;
    analyze_trial_log(&trial_log)
}

#[cfg(test)]
mod tests {
    use super::{
        analyze_trial_log_json, frontend_assets, positive_demo_report, positive_demo_trial_log_json,
        qc_demo_report, qc_demo_trial_log_json, smoke,
    };
    use eurypha_protocol::{AssessmentStatusV1Alpha1, QualityFlagV1Alpha1};

    #[test]
    fn smoke_passes() {
        smoke().expect("smoke should pass");
    }

    #[test]
    fn positive_demo_round_trip_is_ok() {
        let report = analyze_trial_log_json(positive_demo_trial_log_json().expect("demo json"))
            .expect("analyze");
        assert_eq!(report, positive_demo_report().expect("positive report"));
        assert_eq!(report.status, AssessmentStatusV1Alpha1::Ok);
    }

    #[test]
    fn qc_demo_round_trip_is_indeterminate() {
        let report =
            analyze_trial_log_json(qc_demo_trial_log_json().expect("qc json")).expect("analyze");
        assert_eq!(report, qc_demo_report().expect("qc report"));
        assert_eq!(report.status, AssessmentStatusV1Alpha1::Indeterminate);
        assert!(
            report
                .quality_flags
                .contains(&QualityFlagV1Alpha1::WideCredibleInterval)
        );
    }

    #[test]
    fn frontend_assets_reference_tauri_shell() {
        let assets = frontend_assets().expect("frontend assets");
        assert!(assets.index_html.contains("data-tauri-drag-region"));
        assert!(assets.index_html.contains("./app.js"));
        assert!(assets.app_js.contains("window.__TAURI__?.core"));
        assert!(assets.styles_css.contains(".hero-card"));
    }
}
