mod check;
mod external;
mod findings;
mod generated;
mod history;
mod law;
mod read_as;
mod reading;
mod relative_ref;
mod structure;
mod terms;
mod text;

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum, builder::PossibleValuesParser};
use serde::Serialize;

use law::Law;
use read_as::{Clause, Confidence, Counts, Warning};

const EXIT_USAGE: u8 = 252;
const EXIT_INPUT: u8 = 254;
const EXIT_FOUND: u8 = 1;

#[derive(Clone, Copy, ValueEnum)]
enum Output {
    Json,
    Text,
    Table,
}

#[derive(Parser)]
#[command(
    name = "ritsulint",
    version,
    about = "A linter for Japanese statutes (e-Gov law XML)"
)]
struct Cli {
    #[arg(long, global = true, value_enum, default_value = "json")]
    output: Output,
    #[arg(long, global = true)]
    debug: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// A single law
    Law {
        #[command(subcommand)]
        command: LawCommand,
    },
    /// A directory of laws, as the e-Gov bulk download unpacks it
    Corpus {
        #[command(subcommand)]
        command: CorpusCommand,
    },
    /// The revisions of laws, as the e-Gov API serves them
    History {
        #[command(subcommand)]
        command: HistoryCommand,
    },
}

#[derive(Subcommand)]
enum HistoryCommand {
    /// For each warning of the latest revision of every law, the revision it is given since
    ListOrigins {
        /// A directory with one `<revision>/<revision>.xml` for every revision of the laws
        #[arg(long)]
        xml_dir: PathBuf,
        /// The date as YYYYMMDD; revisions enforced after it are left out
        #[arg(long)]
        as_of: String,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Origins {
    origins: Vec<history::Origin>,
}

fn is_valid_calendar_date(s: &str) -> bool {
    if s.len() != 8 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        s[0..4].parse::<u32>(),
        s[4..6].parse::<u32>(),
        s[6..8].parse::<u32>(),
    ) else {
        return false;
    };
    if year == 0 || !(1..=12).contains(&month) || day == 0 {
        return false;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => unreachable!(),
    };
    day <= max_day
}

/// Parses an e-Gov revision directory name `<law_id>_<YYYYMMDD>_<amendment_id>`.
/// Returns `(law_id, date)` when all three fields are non-empty and `date` is a valid calendar
/// date. When multiple revisions of the same law share an enforcement date, callers compare the
/// full directory name lexicographically so `<amendment_id>` breaks ties deterministically (for
/// example, a later amendment number or any amendment ID after `000000000000000` wins).
fn parse_revision_name(name: &str) -> Option<(&str, &str)> {
    let mut parts = name.splitn(3, '_');
    let law_id = parts.next().filter(|s| !s.is_empty())?;
    let date = parts.next().filter(|d| is_valid_calendar_date(d))?;
    let _amendment = parts.next().filter(|s| !s.is_empty())?;
    Some((law_id, date))
}

fn all_revisions(xml_dir: &Path, as_of: &str) -> Result<BTreeMap<String, Vec<PathBuf>>, String> {
    let mut keyed: Vec<(String, String, String)> = Vec::new();
    let entries = fs::read_dir(xml_dir).map_err(|e| format!("{}: {e}", xml_dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        if !entry.path().is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if let Some((law, date)) = parse_revision_name(&name)
            && date <= as_of
        {
            keyed.push((law.to_string(), date.to_string(), name));
        }
    }
    keyed.sort();
    let mut out: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for (law, _, name) in keyed {
        out.entry(law)
            .or_default()
            .push(xml_dir.join(&name).join(format!("{name}.xml")));
    }
    Ok(out)
}

fn valid_date(as_of: &str) -> Result<(), (u8, String)> {
    if !is_valid_calendar_date(as_of) {
        return Err((
            EXIT_USAGE,
            format!("--as-of takes a date as YYYYMMDD ({as_of} is not one)"),
        ));
    }
    Ok(())
}

const RULES: [&str; 13] = [
    read_as::RULE,
    external::RULE,
    reading::RULE,
    relative_ref::RULE,
    relative_ref::UNIT_RULE,
    structure::NUMBER_RULE,
    structure::TOC_RULE,
    text::TERM_RULE,
    text::BRACKET_RULE,
    text::SPELLING_RULE,
    terms::UNUSED_RULE,
    terms::NEAR_RULE,
    terms::SCOPE_RULE,
];

#[derive(Args)]
struct CheckOptions {
    /// Report only this rule (repeat to include several)
    #[arg(long = "rule", value_parser = PossibleValuesParser::new(RULES))]
    rules: Vec<String>,
    /// Report warnings at this confidence or higher
    #[arg(long, value_enum)]
    min_confidence: Option<Confidence>,
    /// Exit with status 1 if any reported warnings remain
    #[arg(long)]
    fail_on_warnings: bool,
}

impl CheckOptions {
    fn includes(&self, warning: &Warning) -> bool {
        (self.rules.is_empty() || self.rules.contains(&warning.rule))
            && self
                .min_confidence
                .is_none_or(|min| warning.confidence >= min)
    }
}

#[derive(Subcommand)]
enum LawCommand {
    /// Check one law XML file
    CheckLaw {
        #[arg(long)]
        xml_file: PathBuf,
        #[command(flatten)]
        options: CheckOptions,
    },
}

#[derive(Subcommand)]
enum CorpusCommand {
    /// Check the revision of every law in force on a date
    CheckCorpus {
        #[arg(long)]
        xml_dir: PathBuf,
        /// The date as YYYYMMDD; of each law, the latest revision enforced on or before it
        #[arg(long)]
        as_of: String,
        #[command(flatten)]
        options: CheckOptions,
    },
    /// Write the Lean certificates for the high-confidence read-as warnings
    WriteFindings {
        #[arg(long)]
        xml_dir: PathBuf,
        /// The date as YYYYMMDD; of each law, the latest revision enforced on or before it
        #[arg(long)]
        as_of: String,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Report {
    laws: u64,
    /// Laws whose main provisions are paragraphs without articles.
    laws_without_articles: u64,
    unreadable: Vec<String>,
    counts: Counts,
    /// The read-as clauses that name another law and were looked up there, and how many matched.
    external_checked: u64,
    external_matched: u64,
    /// The provisions read under several read-as clauses.
    readings: reading::Counts,
    /// Warnings by rule.
    rules: BTreeMap<String, u64>,
    warnings: Vec<Warning>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    clauses: Vec<Clause>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    reading_groups: Vec<reading::Group>,
}

fn revision_files(xml_dir: &Path, as_of: &str) -> Result<Vec<PathBuf>, String> {
    let mut latest: BTreeMap<String, String> = BTreeMap::new();
    let entries = fs::read_dir(xml_dir).map_err(|e| format!("{}: {e}", xml_dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        if !entry.path().is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let Some((law, date)) = parse_revision_name(&name) else {
            continue;
        };
        if date > as_of {
            continue;
        }
        // Comparing full `<law_id>_<YYYYMMDD>_<amendment_id>` names orders first by date and then
        // deterministically breaks same-day ties by `<amendment_id>`.
        let slot = latest.entry(law.to_string()).or_default();
        if *slot < name {
            *slot = name;
        }
    }
    Ok(latest
        .into_values()
        .map(|rev| xml_dir.join(&rev).join(format!("{rev}.xml")))
        .collect())
}

const MAX_UNREADABLE_PREVIEW: usize = 5;

fn warn_unreadable(unreadable: &[String]) {
    if unreadable.is_empty() {
        return;
    }
    eprintln!(
        "ritsulint: warning: failed to read {} law XML file(s):",
        unreadable.len()
    );
    for entry in unreadable.iter().take(MAX_UNREADABLE_PREVIEW) {
        eprintln!("  {entry}");
    }
    if unreadable.len() > MAX_UNREADABLE_PREVIEW {
        eprintln!(
            "  ... and {} more",
            unreadable.len() - MAX_UNREADABLE_PREVIEW
        );
    }
}

fn write_stdout(
    f: impl FnOnce(&mut BufWriter<io::StdoutLock<'_>>) -> io::Result<()>,
) -> Result<(), (u8, String)> {
    let stdout = io::stdout();
    let mut writer = BufWriter::new(stdout.lock());
    if let Err(e) = f(&mut writer).and_then(|()| writer.flush()) {
        if e.kind() == io::ErrorKind::BrokenPipe {
            return Ok(());
        }
        return Err((EXIT_INPUT, format!("failed to write stdout: {e}")));
    }
    Ok(())
}

fn escape_table_cell(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '|' => out.push_str("\\|"),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push(' ');
            }
            '\n' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out
}

fn check_files(files: &[PathBuf], debug: bool, corpus: bool) -> Report {
    let mut report = Report {
        laws: 0,
        laws_without_articles: 0,
        unreadable: Vec::new(),
        counts: Counts::default(),
        external_checked: 0,
        external_matched: 0,
        readings: reading::Counts::default(),
        rules: BTreeMap::new(),
        warnings: Vec::new(),
        clauses: Vec::new(),
        reading_groups: Vec::new(),
    };
    let mut index = external::Index::default();
    let mut pending = Vec::new();
    for file in files {
        match Law::from_file(file) {
            Ok(law) => {
                report.laws += 1;
                if law.articles.iter().all(|a| a.num.is_empty()) {
                    report.laws_without_articles += 1;
                }
                let findings = check::law(&law);
                report.counts.add(&findings.counts);
                report.readings.add(&findings.readings);
                report.warnings.extend(findings.warnings);
                if debug {
                    report.clauses.extend(findings.clauses);
                    report.reading_groups.extend(findings.reading_groups);
                }
                if corpus {
                    pending.extend(external::collect(&law));
                    index.add(&law, file.clone());
                }
            }
            Err(e) => report.unreadable.push(e.to_string()),
        }
    }
    if corpus {
        let (counts, warnings) = external::check(&pending, &index, |id| {
            index.files.get(id).and_then(|f| Law::from_file(f).ok())
        });
        report.external_checked = counts.checked;
        report.external_matched = counts.matched;
        report.warnings.extend(warnings);
    }
    report
}

fn write_report(report: &Report, output: Output, out: &mut impl Write) -> io::Result<()> {
    match output {
        Output::Json => writeln!(
            out,
            "{}",
            serde_json::to_string_pretty(report).expect("the report serializes")
        )?,
        Output::Text => {
            for w in &report.warnings {
                writeln!(
                    out,
                    "{}\t{}\t{}\t{}\t{}/{}\t{}\t{}\t{}",
                    w.id,
                    w.rule,
                    w.status,
                    w.law_id,
                    w.source.article,
                    w.source.paragraph,
                    w.scope,
                    w.quoted,
                    w.nearest
                )?;
            }
        }
        Output::Table => {
            writeln!(
                out,
                "| Id | Status | Law | Source | Scope | Quoted | Nearest |"
            )?;
            writeln!(out, "|---|---|---|---|---|---|---|")?;
            for w in &report.warnings {
                writeln!(
                    out,
                    "| {} | {} | {} ({}) | {}/{} | {} | {} | {} |",
                    escape_table_cell(&w.id),
                    escape_table_cell(&w.status),
                    escape_table_cell(&w.law_title),
                    escape_table_cell(&w.law_id),
                    escape_table_cell(&w.source.article),
                    w.source.paragraph,
                    escape_table_cell(&w.scope),
                    escape_table_cell(&w.quoted),
                    escape_table_cell(&w.nearest)
                )?;
            }
        }
    }
    Ok(())
}

fn print_report(report: &Report, output: Output) -> Result<(), (u8, String)> {
    write_stdout(|out| write_report(report, output, out))
}

fn run(cli: Cli) -> Result<u8, (u8, String)> {
    if let Command::History {
        command: HistoryCommand::ListOrigins { xml_dir, as_of },
    } = &cli.command
    {
        valid_date(as_of)?;
        let files = all_revisions(xml_dir, as_of).map_err(|e| (EXIT_INPUT, e))?;
        let (readable, unreadable, origins) = history::origins(&files);
        if readable == 0 {
            let detail = unreadable
                .first()
                .cloned()
                .unwrap_or_else(|| "no law XML found".to_string());
            return Err((EXIT_INPUT, detail));
        }
        warn_unreadable(&unreadable);
        let origins = Origins { origins };
        write_stdout(|out| {
            writeln!(
                out,
                "{}",
                serde_json::to_string_pretty(&origins).expect("the origins serialize")
            )
        })?;
        return Ok(0);
    }
    if let Command::Corpus {
        command: CorpusCommand::WriteFindings { xml_dir, as_of },
    } = &cli.command
    {
        valid_date(as_of)?;
        let files = revision_files(xml_dir, as_of).map_err(|e| (EXIT_INPUT, e))?;
        let mut readable = 0u64;
        let mut unreadable = Vec::new();
        let mut body = String::new();
        for file in &files {
            match Law::from_file(file) {
                Ok(law) => {
                    readable += 1;
                    let (_, warnings, _) = read_as::check(&law);
                    body.push_str(&findings::certificates(&law, &warnings));
                }
                Err(e) => unreadable.push(e.to_string()),
            }
        }
        if readable == 0 {
            let detail = unreadable
                .first()
                .cloned()
                .unwrap_or_else(|| "no law XML found".to_string());
            return Err((EXIT_INPUT, detail));
        }
        warn_unreadable(&unreadable);
        write_stdout(|out| write!(out, "{}{}{}", findings::HEADER, body, findings::FOOTER))?;
        return Ok(0);
    }
    let corpus = matches!(cli.command, Command::Corpus { .. });
    let (files, options) = match cli.command {
        Command::Law {
            command: LawCommand::CheckLaw { xml_file, options },
        } => (vec![xml_file], options),
        Command::Corpus {
            command:
                CorpusCommand::CheckCorpus {
                    xml_dir,
                    as_of,
                    options,
                },
        } => {
            valid_date(&as_of)?;
            (
                revision_files(&xml_dir, &as_of).map_err(|e| (EXIT_INPUT, e))?,
                options,
            )
        }
        Command::History { .. }
        | Command::Corpus {
            command: CorpusCommand::WriteFindings { .. },
        } => unreachable!("handled above"),
    };
    let mut report = check_files(&files, cli.debug, corpus);
    if report.laws == 0 {
        let detail = report
            .unreadable
            .first()
            .cloned()
            .unwrap_or_else(|| "no law XML found".to_string());
        return Err((EXIT_INPUT, detail));
    }
    if corpus {
        warn_unreadable(&report.unreadable);
    }
    report.warnings.retain(|w| options.includes(w));
    for w in &report.warnings {
        *report.rules.entry(w.rule.clone()).or_default() += 1;
    }
    print_report(&report, cli.output)?;
    Ok(if options.fail_on_warnings && !report.warnings.is_empty() {
        EXIT_FOUND
    } else {
        0
    })
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            let _ = e.print();
            return ExitCode::from(if e.use_stderr() { EXIT_USAGE } else { 0 });
        }
    };
    match run(cli) {
        Ok(code) => ExitCode::from(code),
        Err((code, message)) => {
            eprintln!("ritsulint: {message}");
            ExitCode::from(code)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir()
                .join(format!("ritsulint-main-{name}-{}-{n}", std::process::id()));
            fs::create_dir_all(&dir).expect("temp dir is created");
            Self(dir)
        }

        fn add_revision_dir(&self, rev: &str) -> PathBuf {
            let sub = self.0.join(rev);
            fs::create_dir_all(&sub).expect("revision dir is created");
            sub.join(format!("{rev}.xml"))
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn revision_files_picks_latest_on_or_before_as_of() {
        let dir = TempDir::new("revision-files");
        dir.add_revision_dir("100AC0000000001_20240101_000000000000000");
        dir.add_revision_dir("100AC0000000001_20250401_507AC0000000001");
        let expected_a = dir.add_revision_dir("100AC0000000001_20250401_507AC0000000002");
        dir.add_revision_dir("100AC0000000001_20270401_509AC0000000001");
        let expected_b = dir.add_revision_dir("200AC0000000002_20261117_000000000000000");
        fs::create_dir_all(dir.0.join("not-a-revision")).expect("ignored dir is created");
        fs::create_dir_all(dir.0.join("a_b_c")).expect("malformed date dir is created");
        fs::create_dir_all(dir.0.join("100AC0000000001_20261399_508AC0000000001"))
            .expect("invalid calendar date dir is created");
        fs::write(
            dir.0.join("300AC0000000003_20250101_000000000000000"),
            "not a directory",
        )
        .expect("plain file is created");

        let found = revision_files(&dir.0, "20261117").expect("revision_files succeeds");
        assert_eq!(found, vec![expected_a, expected_b]);
    }

    #[test]
    fn all_revisions_returns_sorted_revisions_up_to_as_of() {
        let dir = TempDir::new("all-revisions");
        let a1 = dir.add_revision_dir("100AC0000000001_20240101_000000000000000");
        let a2 = dir.add_revision_dir("100AC0000000001_20250401_507AC0000000001");
        let a3 = dir.add_revision_dir("100AC0000000001_20250401_507AC0000000002");
        dir.add_revision_dir("100AC0000000001_20270401_509AC0000000001");
        let b1 = dir.add_revision_dir("200AC0000000002_20261117_000000000000000");
        fs::create_dir_all(dir.0.join("100AC0000000001_20260229_508AC0000000001"))
            .expect("invalid leap day dir is created");
        fs::write(
            dir.0.join("200AC0000000002_20261118_508AC0000000001"),
            "plain file",
        )
        .expect("plain file is created");

        let found = all_revisions(&dir.0, "20261117").expect("all_revisions succeeds");
        assert_eq!(
            found,
            BTreeMap::from([
                ("100AC0000000001".to_string(), vec![a1, a2, a3]),
                ("200AC0000000002".to_string(), vec![b1]),
            ])
        );
    }

    #[test]
    fn valid_date_validates_calendar_dates() {
        assert!(valid_date("20261117").is_ok());
        assert!(valid_date("20240229").is_ok());
        assert!(valid_date("20000229").is_ok());
        for bad in [
            "2026111",
            "2026-11-17",
            "",
            "20260229",
            "19000229",
            "20261301",
            "20260010",
            "20260431",
            "00000000",
        ] {
            assert_eq!(valid_date(bad).unwrap_err().0, EXIT_USAGE, "date: {bad}");
        }
    }

    #[test]
    fn run_returns_exit_input_for_empty_directory() {
        let dir = TempDir::new("empty-corpus");
        let path_str = dir.0.to_str().expect("temp path is UTF-8");
        for args in [
            vec![
                "ritsulint",
                "corpus",
                "check-corpus",
                "--xml-dir",
                path_str,
                "--as-of",
                "20261117",
            ],
            vec![
                "ritsulint",
                "corpus",
                "write-findings",
                "--xml-dir",
                path_str,
                "--as-of",
                "20261117",
            ],
            vec![
                "ritsulint",
                "history",
                "list-origins",
                "--xml-dir",
                path_str,
                "--as-of",
                "20261117",
            ],
        ] {
            let cli = Cli::try_parse_from(args).expect("cli args parse");
            assert_eq!(run(cli).unwrap_err().0, EXIT_INPUT);
        }
    }

    #[test]
    fn table_output_escapes_pipes_and_newlines() {
        let report = Report {
            laws: 1,
            laws_without_articles: 0,
            unreadable: Vec::new(),
            counts: Counts::default(),
            external_checked: 0,
            external_matched: 0,
            readings: reading::Counts::default(),
            rules: BTreeMap::new(),
            warnings: vec![Warning {
                id: "id-1".to_string(),
                rule: read_as::RULE.to_string(),
                status: "absent".to_string(),
                law_id: "100AC0000000001".to_string(),
                law_revision_id: "100AC0000000001_20260101_000000000000000".to_string(),
                law_title: "法|題名".to_string(),
                source: read_as::Provision {
                    article: "1".to_string(),
                    paragraph: 1,
                },
                scope: "第一条\n第二項".to_string(),
                targets: Vec::new(),
                quoted: "甲|乙\r\n丙".to_string(),
                replacement: "丁".to_string(),
                nearest: "甲|戊".to_string(),
                similarity: 0.0,
                confidence: Confidence::High,
                context: String::new(),
                actual: String::new(),
                target_law_id: String::new(),
                target_law_title: String::new(),
            }],
            clauses: Vec::new(),
            reading_groups: Vec::new(),
        };
        let mut buf = Vec::new();
        write_report(&report, Output::Table, &mut buf).expect("table writes");
        let rendered = String::from_utf8(buf).expect("UTF-8 table");
        let lines: Vec<&str> = rendered.lines().collect();
        assert_eq!(lines.len(), 3);
        let unescaped_pipes = |line: &str| {
            let mut count = 0usize;
            let mut escaped = false;
            for ch in line.chars() {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '|' {
                    count += 1;
                }
            }
            count
        };
        assert_eq!(unescaped_pipes(lines[0]), 8);
        assert_eq!(unescaped_pipes(lines[2]), 8);
        assert!(lines[2].contains("甲\\|乙 丙"));
        assert!(lines[2].contains("第一条 第二項"));
    }

    #[test]
    fn run_returns_exit_found_when_fail_on_warnings_is_set() {
        let dir = TempDir::new("fail-on-warnings");
        let path = dir.0.join("999AC0000000001_20260101_000000000000000.xml");
        let xml = concat!(
            "<Law><LawBody><LawTitle>テスト法</LawTitle><MainProvision>",
            "<Article Num=\"1\"><Paragraph Num=\"1\"><ParagraphSentence><Sentence>期間は、三十日とする。</Sentence></ParagraphSentence></Paragraph></Article>",
            "<Article Num=\"2\"><Paragraph Num=\"1\"><ParagraphSentence><Sentence>この場合において、第一条中「二十日」とあるのは「十日」と読み替える。</Sentence></ParagraphSentence></Paragraph></Article>",
            "</MainProvision></LawBody></Law>"
        );
        fs::write(&path, xml).expect("fixture law is written");

        let path_str = path.to_str().expect("temp path is UTF-8");
        let ok_cli = Cli::try_parse_from(["ritsulint", "law", "check-law", "--xml-file", path_str])
            .expect("cli args parse");
        assert_eq!(run(ok_cli), Ok(0));

        let fail_cli = Cli::try_parse_from([
            "ritsulint",
            "law",
            "check-law",
            "--xml-file",
            path_str,
            "--fail-on-warnings",
        ])
        .expect("cli args parse");
        assert_eq!(run(fail_cli), Ok(EXIT_FOUND));
    }
}
