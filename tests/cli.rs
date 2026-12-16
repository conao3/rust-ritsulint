use std::process::{Command, Output};

use serde_json::{Value, json};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/filter.xml");

fn check(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ritsulint"))
        .args(["law", "check-law", "--xml-file", FIXTURE])
        .args(args)
        .output()
        .expect("ritsulint runs")
}

fn report(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("the command prints a JSON report")
}

#[test]
fn warning_filters_combine_without_changing_warning_ids_or_diagnostic_counts() {
    let all = check(&["--debug"]);
    assert!(all.status.success());
    let all = report(&all);
    assert_eq!(all["Warnings"].as_array().unwrap().len(), 3);
    assert_eq!(all["Clauses"].as_array().unwrap().len(), 1);
    assert_eq!(all["Clauses"][0]["Result"], "present");

    let selected = check(&[
        "--debug",
        "--rule",
        "relative-ref",
        "--rule",
        "brackets",
        "--min-confidence",
        "medium",
        "--fail-on-warnings",
    ]);
    assert_eq!(selected.status.code(), Some(1));
    let selected = report(&selected);
    assert_eq!(selected["Rules"], json!({"brackets": 1}));
    let bracket = all["Warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|warning| warning["Rule"] == "brackets")
        .unwrap();
    assert_eq!(bracket["Confidence"], "medium");
    assert_eq!(selected["Warnings"], json!([bracket]));
    for key in ["Counts", "Readings", "Clauses", "ReadingGroups"] {
        assert_eq!(selected[key], all[key]);
    }

    let high = check(&["--min-confidence", "high"]);
    assert!(high.status.success());
    assert_eq!(report(&high)["Rules"], json!({"missing-unit": 1}));
}

#[test]
fn excluded_warnings_do_not_fail_the_command() {
    let output = check(&[
        "--rule",
        "brackets",
        "--min-confidence",
        "high",
        "--fail-on-warnings",
    ]);
    assert!(output.status.success());
    let report = report(&output);
    assert_eq!(report["Laws"], 1);
    assert_eq!(report["Rules"], json!({}));
    assert_eq!(report["Warnings"], json!([]));
}

#[test]
fn invalid_filters_are_usage_errors() {
    for filter in [["--rule", "unknown-rule"], ["--min-confidence", "urgent"]] {
        let output = check(&filter);
        assert_eq!(output.status.code(), Some(252));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains(filter[1]));
    }
}
