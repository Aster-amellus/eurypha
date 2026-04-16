//! WebAssembly bindings for Eurypha.
#![forbid(unsafe_code)]

use eurypha_protocol::{AssessmentReportV1Alpha1, AssessmentStatusV1Alpha1};
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
pub fn render_report(report_json: &str) -> String {
    match serde_json::from_str::<AssessmentReportV1Alpha1>(report_json) {
        Ok(report) => render_report_html(&report),
        Err(error) => format!(
            "<article><h3>Invalid report</h3><pre>{}</pre></article>",
            escape_html(&error.to_string())
        ),
    }
}

fn render_report_html(report: &AssessmentReportV1Alpha1) -> String {
    let status = match report.status {
        AssessmentStatusV1Alpha1::Ok => "ok",
        AssessmentStatusV1Alpha1::Indeterminate => "indeterminate",
    };
    let estimate_map = report
        .estimate_map_diopters
        .map(|value| format!("{value:.2} D"))
        .unwrap_or_else(|| "n/a".to_string());
    let estimate_mean = report
        .estimate_mean_diopters
        .map(|value| format!("{value:.2} D"))
        .unwrap_or_else(|| "n/a".to_string());
    let credible_interval = report
        .credible_interval_95_diopters
        .map(|interval| format!("[{:.2}, {:.2}] D", interval[0], interval[1]))
        .unwrap_or_else(|| "n/a".to_string());
    let entropy = report
        .posterior_entropy
        .map(|value| format!("{value:.3} bits"))
        .unwrap_or_else(|| "n/a".to_string());
    let quality_flags = if report.quality_flags.is_empty() {
        "<li>none</li>".to_string()
    } else {
        report
            .quality_flags
            .iter()
            .map(|flag| format!("<li>{}</li>", escape_html(&format!("{flag:?}"))))
            .collect::<Vec<_>>()
            .join("")
    };

    format!(
        "<article>\
            <h2>Eurypha MVP Report</h2>\
            <p><strong>Status:</strong> {status}</p>\
            <ul>\
                <li><strong>MAP:</strong> {estimate_map}</li>\
                <li><strong>Mean:</strong> {estimate_mean}</li>\
                <li><strong>95% CI:</strong> {credible_interval}</li>\
                <li><strong>Posterior entropy:</strong> {entropy}</li>\
                <li><strong>Model hash:</strong> {model_hash}</li>\
            </ul>\
            <h3>Quality Flags</h3>\
            <ul>{quality_flags}</ul>\
            <h3>Sensor Uncertainty</h3>\
            <p>{sensor_uncertainty_summary}</p>\
        </article>",
        model_hash = escape_html(&report.model_version_hash),
        sensor_uncertainty_summary = escape_html(&report.sensor_uncertainty_summary),
    )
}

fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::render_report;
    use eurypha_protocol::{
        AssessmentReportV1Alpha1, AssessmentStatusV1Alpha1, REPORT_PROTOCOL_VERSION,
    };

    #[test]
    fn renders_ok_report() {
        let report = AssessmentReportV1Alpha1 {
            protocol_version: REPORT_PROTOCOL_VERSION.to_string(),
            status: AssessmentStatusV1Alpha1::Ok,
            estimate_map_diopters: Some(-2.0),
            estimate_mean_diopters: Some(-1.96),
            credible_interval_95_diopters: Some([-2.5, -1.5]),
            posterior_entropy: Some(1.2),
            quality_flags: Vec::new(),
            sensor_uncertainty_summary: "manual".to_string(),
            model_version_hash: "deadbeef".to_string(),
        };
        let html = render_report(&serde_json::to_string(&report).expect("serialize"));
        assert!(html.contains("Eurypha MVP Report"));
        assert!(html.contains("deadbeef"));
    }
}
