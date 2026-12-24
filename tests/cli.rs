use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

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

struct TempCorpus(PathBuf);
impl TempCorpus {
    fn new(name: &str) -> Self {
        static C: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ritsulint-cli-{name}-{}-{}",
            std::process::id(),
            C.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn write_rev(&self, rev: &str, xml: &str) {
        let sub = self.0.join(rev);
        fs::create_dir_all(&sub).unwrap();
        fs::write(sub.join(format!("{rev}.xml")), xml).unwrap();
    }
    fn s(&self) -> &str {
        self.0.to_str().unwrap()
    }
}
impl Drop for TempCorpus {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn corpus_and_history_and_error_paths_work_end_to_end() {
    let c = TempCorpus::new("corpus");
    c.write_rev("100AC0000000001_20250101_000000000000000", "<Law><LawNum>令和七年法律第一号</LawNum><LawBody><LawTitle>基準法</LawTitle><MainProvision><Article Num=\"1\"><Paragraph Num=\"1\"><ParagraphSentence><Sentence>期間は、三十日とする。</Sentence></ParagraphSentence></Paragraph></Article></MainProvision></LawBody></Law>");
    c.write_rev("100AC0000000001_20280101_510AC0000000001", "<Law><LawNum>令和七年法律第一号</LawNum><LawBody><LawTitle>基準法</LawTitle><MainProvision><Article Num=\"1\"><Paragraph Num=\"1\"><ParagraphSentence><Sentence>期間は、二十日とする。</Sentence></ParagraphSentence></Paragraph></Article></MainProvision></LawBody></Law>");
    c.write_rev("200AC0000000002_20260101_000000000000000", "<Law><LawNum>令和八年法律第二号</LawNum><LawBody><LawTitle>手続法</LawTitle><MainProvision><Article Num=\"1\"><Paragraph Num=\"1\"><ParagraphSentence><Sentence>基準法第一条中「二十日」とあるのは「十日」と読み替える。</Sentence></ParagraphSentence></Paragraph></Article><Article Num=\"2\"><Paragraph Num=\"1\"><ParagraphSentence><Sentence>この場合において、第一条中「三十日」とあるのは「五日」と読み替える。</Sentence></ParagraphSentence></Paragraph></Article></MainProvision></LawBody></Law>");
    c.write_rev("300AC0000000003_20260101_000000000000000", "<Law><broken");

    let out = Command::new(env!("CARGO_BIN_EXE_ritsulint"))
        .args([
            "corpus",
            "check-corpus",
            "--xml-dir",
            c.s(),
            "--as-of",
            "20261117",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(254));
    assert!(String::from_utf8_lossy(&out.stderr).contains("failed to read 1 law XML"));
    let rep = report(&out);
    assert_eq!(rep["Laws"], 2);
    assert_eq!(rep["Unreadable"].as_array().unwrap().len(), 1);
    assert!(
        rep["Warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["Rule"] == "read-as-quote-external")
    );

    let wf = Command::new(env!("CARGO_BIN_EXE_ritsulint"))
        .args([
            "corpus",
            "write-findings",
            "--xml-dir",
            c.s(),
            "--as-of",
            "20261117",
        ])
        .output()
        .unwrap();
    assert_eq!(wf.status.code(), Some(254));
    assert!(String::from_utf8_lossy(&wf.stdout).contains("theorem finding_"));

    let empty = TempCorpus::new("empty");
    let e_wf = Command::new(env!("CARGO_BIN_EXE_ritsulint"))
        .args([
            "corpus",
            "write-findings",
            "--xml-dir",
            empty.s(),
            "--as-of",
            "20261117",
        ])
        .output()
        .unwrap();
    assert_eq!(e_wf.status.code(), Some(254));
    assert!(e_wf.stdout.is_empty());

    let h = TempCorpus::new("hist");
    h.write_rev("100AC0000000001_20240101_000000000000000", "<Law><LawBody><LawTitle>テスト法</LawTitle><MainProvision><Article Num=\"1\"><Paragraph Num=\"1\"><ParagraphSentence><Sentence>期間は、二十日とする。変更の登録の日から起算する。</Sentence></ParagraphSentence></Paragraph></Article><Article Num=\"2\"><Paragraph Num=\"1\"><ParagraphSentence><Sentence>この場合において、第一条中「二十日」とあるのは「十日」と読み替える。</Sentence></ParagraphSentence></Paragraph></Article></MainProvision></LawBody></Law>");
    h.write_rev("100AC0000000001_20250101_507AC0000000001", "<Law><broken");
    h.write_rev("100AC0000000001_20260101_508AC0000000001", "<Law><LawBody><LawTitle>テスト法</LawTitle><MainProvision><Article Num=\"1\"><Paragraph Num=\"1\"><ParagraphSentence><Sentence>期間は、三十日とする。変更の登録の日から起算する。</Sentence></ParagraphSentence></Paragraph></Article><Article Num=\"2\"><Paragraph Num=\"1\"><ParagraphSentence><Sentence>この場合において、第一条中「二十日」とあるのは「十日」と読み替える。</Sentence></ParagraphSentence></Paragraph></Article><Article Num=\"3\"><Paragraph Num=\"1\"><ParagraphSentence><Sentence>この場合において、第一条中「変更の登録」とあるのは「指定の変更」と、「登録の日」とあるのは「指定の日」と読み替える。</Sentence></ParagraphSentence></Paragraph></Article></MainProvision></LawBody></Law>");
    let ho = Command::new(env!("CARGO_BIN_EXE_ritsulint"))
        .args([
            "history",
            "list-origins",
            "--xml-dir",
            h.s(),
            "--as-of",
            "20261117",
        ])
        .output()
        .unwrap();
    assert_eq!(ho.status.code(), Some(254));
    assert!(String::from_utf8_lossy(&ho.stderr).contains("failed to read 1 law XML"));
    let hj: Value = serde_json::from_slice(&ho.stdout).unwrap();
    assert_eq!(hj["Unreadable"].as_array().unwrap().len(), 1);
    let arr = hj["Origins"].as_array().unwrap();
    assert!(arr.iter().any(|o| o["Kind"] == "target-changed"));
    assert!(arr.iter().any(|o| o["Kind"] == "introduced"));

    let e_ho = Command::new(env!("CARGO_BIN_EXE_ritsulint"))
        .args([
            "history",
            "list-origins",
            "--xml-dir",
            empty.s(),
            "--as-of",
            "20261117",
        ])
        .output()
        .unwrap();
    assert_eq!(e_ho.status.code(), Some(254));
    assert!(e_ho.stdout.is_empty());

    let broken_law = empty.0.join("broken.xml");
    fs::write(&broken_law, "<Law><broken").unwrap();
    let non_law = empty.0.join("a.xml");
    fs::write(&non_law, "<a/>").unwrap();
    for bad in [empty.0.join("missing.xml"), broken_law, non_law] {
        let bo = Command::new(env!("CARGO_BIN_EXE_ritsulint"))
            .args(["law", "check-law", "--xml-file", bad.to_str().unwrap()])
            .output()
            .unwrap();
        assert_eq!(bo.status.code(), Some(254));
    }
    let bdate = Command::new(env!("CARGO_BIN_EXE_ritsulint"))
        .args([
            "corpus",
            "check-corpus",
            "--xml-dir",
            empty.s(),
            "--as-of",
            "20260229",
        ])
        .output()
        .unwrap();
    assert_eq!(bdate.status.code(), Some(252));

    let mut child = Command::new(env!("CARGO_BIN_EXE_ritsulint"))
        .args([
            "law",
            "check-law",
            "--xml-file",
            FIXTURE,
            "--output",
            "table",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let closed = child.wait_with_output().unwrap();
    assert_eq!(closed.status.code(), Some(0));
    assert!(!String::from_utf8_lossy(&closed.stderr).contains("panicked"));
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ritsulint"))
        .args(args)
        .output()
        .expect("ritsulint runs")
}

#[test]
fn text_and_table_show_every_rule_and_a_summary() {
    let text = check(&["--output", "text"]);
    assert!(text.status.success());
    let stdout = String::from_utf8(text.stdout).unwrap();
    let rows: Vec<Vec<&str>> = stdout.lines().map(|l| l.split('\t').collect()).collect();
    assert_eq!(rows.len(), 3);
    for row in &rows {
        assert_eq!(row.len(), 9);
        assert!(!row[5].is_empty(), "{row:?}");
        assert!(["high", "medium", "low"].contains(&row[8]));
    }
    assert!(
        String::from_utf8_lossy(&text.stderr)
            .contains("ritsulint: 3 warning(s) in 1 law(s) read: 1 high, 1 medium, 1 low")
    );
    let table = check(&["--output", "table"]);
    let stdout = String::from_utf8(table.stdout).unwrap();
    assert!(stdout.starts_with("| Id | Rule | Status | Confidence |"));
    assert!(stdout.contains("| missing-unit | missing-unit | high |"));
    let json = check(&[]);
    assert!(!String::from_utf8_lossy(&json.stderr).contains("warning(s)"));
}

#[test]
fn report_options_belong_to_the_check_commands() {
    let dir = TempCorpus::new("options");
    let at = ["--xml-dir", dir.s(), "--as-of", "20261117"];
    for command in [["history", "list-origins"], ["corpus", "write-findings"]] {
        for option in [&["--output", "json"][..], &["--debug"][..]] {
            let output = run(&[&command[..], &at[..], option].concat());
            assert_eq!(output.status.code(), Some(252), "{command:?} {option:?}");
            assert!(output.stdout.is_empty());
        }
    }
    let output = check(&["--output", "site-json"]);
    assert_eq!(output.status.code(), Some(252));
}

#[test]
fn ids_given_for_a_file_make_its_warning_ids_those_of_the_corpus() {
    let revision = "999AC0000000001_20260101_000000000000000";
    let corpus = TempCorpus::new("identity");
    let xml = fs::read_to_string(FIXTURE).unwrap();
    corpus.write_rev(revision, &xml);
    let site = run(&[
        "corpus",
        "check-corpus",
        "--xml-dir",
        corpus.s(),
        "--as-of",
        "20261117",
        "--output",
        "site-json",
    ]);
    assert!(site.status.success());
    let site = report(&site);
    assert_eq!(site["AsOf"], "2026-11-17");
    assert_eq!(site["Generator"]["Version"], env!("CARGO_PKG_VERSION"));
    let ids = |report: &Value| -> Vec<String> {
        let warnings = report["Warnings"].as_array().unwrap().iter();
        warnings
            .map(|w| w["Id"].as_str().unwrap().to_string())
            .collect()
    };
    for option in [["--law-id", "999AC0000000001"], ["--revision-id", revision]] {
        let output = check(&option);
        assert!(output.stderr.is_empty());
        assert_eq!(ids(&report(&output)), ids(&site));
    }
    let named = report(&check(&["--revision-id", revision]));
    assert_eq!(named["Warnings"][0]["LawRevisionId"], revision);

    let unnamed = check(&[]);
    assert!(unnamed.status.success());
    assert!(String::from_utf8_lossy(&unnamed.stderr).contains("--law-id"));
    assert_ne!(ids(&report(&unnamed)), ids(&site));
    for wrong in [
        &["--law-id", "law"][..],
        &["--revision-id", "999AC0000000001"][..],
        &["--law-id", "999AC0000000002", "--revision-id", revision][..],
    ] {
        assert_eq!(check(wrong).status.code(), Some(252), "{wrong:?}");
    }
}
