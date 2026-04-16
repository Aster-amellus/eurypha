#![forbid(unsafe_code)]

use std::{env, fs, process};

use eurypha_domain::{analyze_trial_log, load_demo_report, load_demo_trial_log};
use eurypha_protocol::TrialLogV1Alpha1;

fn main() {
    if let Err(error) = run(env::args().skip(1).collect()) {
        eprintln!("{error}");
        process::exit(1);
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    match args.as_slice() {
        [command, path] if command == "analyze" => analyze_path(path),
        [command] if command == "smoke-demo" => smoke_demo(),
        _ => Err("usage: eurypha-cli analyze <trial-log.json> | smoke-demo".to_string()),
    }
}

fn analyze_path(path: &str) -> Result<(), String> {
    let input =
        fs::read_to_string(path).map_err(|error| format!("failed to read {path}: {error}"))?;
    let trial_log = TrialLogV1Alpha1::from_json_str(&input)
        .map_err(|error| format!("failed to parse {path}: {error}"))?;
    let report = analyze_trial_log(&trial_log)?;
    let output = report
        .to_json_pretty()
        .map_err(|error| format!("failed to serialize report: {error}"))?;
    println!("{output}");
    Ok(())
}

fn smoke_demo() -> Result<(), String> {
    let trial_log = load_demo_trial_log()?;
    let expected = load_demo_report()?;
    let actual = analyze_trial_log(&trial_log)?;
    if actual != expected {
        let expected_json = expected
            .to_json_pretty()
            .map_err(|error| format!("failed to serialize expected report: {error}"))?;
        let actual_json = actual
            .to_json_pretty()
            .map_err(|error| format!("failed to serialize actual report: {error}"))?;
        return Err(format!(
            "smoke demo mismatch\nexpected:\n{expected_json}\nactual:\n{actual_json}"
        ));
    }

    println!("smoke demo passed");
    Ok(())
}
