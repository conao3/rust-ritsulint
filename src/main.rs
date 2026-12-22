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

fn all_revisions(xml_dir: &Path, as_of: &str) -> Result<BTreeMap<String, Vec<PathBuf>>, String> {
    let mut names: Vec<String> = Vec::new();
    let entries = fs::read_dir(xml_dir).map_err(|e| format!("{}: {e}", xml_dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        names.push(entry.file_name().to_string_lossy().to_string());
    }
    let mut keyed: Vec<(String, String, String)> = names
        .into_iter()
        .filter_map(|name| {
            let mut parts = name.split('_');
            let (law, date) = (parts.next()?.to_string(), parts.next()?.to_string());
            parts.next()?;
            (date.as_str() <= as_of).then_some((law, date, name))
        })
        .collect();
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
    if as_of.len() != 8 || !as_of.chars().all(|c| c.is_ascii_digit()) {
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
        let name = entry.file_name().to_string_lossy().to_string();
        let mut parts = name.split('_');
        let (Some(law), Some(date), Some(_)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        if date > as_of {
            continue;
        }
        let slot = latest.entry(law.to_string()).or_default();
        if *slot < name {
            *slot = name.clone();
        }
    }
    Ok(latest
        .into_values()
        .map(|rev| xml_dir.join(&rev).join(format!("{rev}.xml")))
        .collect())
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

fn print_report(report: &Report, output: Output) {
    match output {
        Output::Json => println!(
            "{}",
            serde_json::to_string_pretty(report).expect("the report serializes")
        ),
        Output::Text => {
            for w in &report.warnings {
                println!(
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
                );
            }
        }
        Output::Table => {
            println!("| Id | Status | Law | Source | Scope | Quoted | Nearest |");
            println!("|---|---|---|---|---|---|---|");
            for w in &report.warnings {
                println!(
                    "| {} | {} | {} ({}) | {}/{} | {} | {} | {} |",
                    w.id,
                    w.status,
                    w.law_title,
                    w.law_id,
                    w.source.article,
                    w.source.paragraph,
                    w.scope,
                    w.quoted,
                    w.nearest
                );
            }
        }
    }
}

fn run(cli: Cli) -> Result<u8, (u8, String)> {
    if let Command::History {
        command: HistoryCommand::ListOrigins { xml_dir, as_of },
    } = &cli.command
    {
        valid_date(as_of)?;
        let files = all_revisions(xml_dir, as_of).map_err(|e| (EXIT_INPUT, e))?;
        let origins = Origins {
            origins: history::origins(&files),
        };
        println!(
            "{}",
            serde_json::to_string_pretty(&origins).expect("the origins serialize")
        );
        return Ok(0);
    }
    if let Command::Corpus {
        command: CorpusCommand::WriteFindings { xml_dir, as_of },
    } = &cli.command
    {
        valid_date(as_of)?;
        let files = revision_files(xml_dir, as_of).map_err(|e| (EXIT_INPUT, e))?;
        print!("{}", findings::HEADER);
        for file in &files {
            if let Ok(law) = Law::from_file(file) {
                let (_, warnings, _) = read_as::check(&law);
                print!("{}", findings::certificates(&law, &warnings));
            }
        }
        print!("{}", findings::FOOTER);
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
    report.warnings.retain(|w| options.includes(w));
    for w in &report.warnings {
        *report.rules.entry(w.rule.clone()).or_default() += 1;
    }
    print_report(&report, cli.output);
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
        let expected_a = dir.add_revision_dir("100AC0000000001_20250401_507AC0000000001");
        dir.add_revision_dir("100AC0000000001_20270401_509AC0000000001");
        let expected_b = dir.add_revision_dir("200AC0000000002_20261117_000000000000000");
        fs::create_dir_all(dir.0.join("not-a-revision")).expect("ignored dir is created");

        let found = revision_files(&dir.0, "20261117").expect("revision_files succeeds");
        assert_eq!(found, vec![expected_a, expected_b]);
    }

    #[test]
    fn all_revisions_returns_sorted_revisions_up_to_as_of() {
        let dir = TempDir::new("all-revisions");
        let a1 = dir.add_revision_dir("100AC0000000001_20240101_000000000000000");
        let a2 = dir.add_revision_dir("100AC0000000001_20250401_507AC0000000001");
        dir.add_revision_dir("100AC0000000001_20270401_509AC0000000001");
        let b1 = dir.add_revision_dir("200AC0000000002_20261117_000000000000000");

        let found = all_revisions(&dir.0, "20261117").expect("all_revisions succeeds");
        assert_eq!(
            found,
            BTreeMap::from([
                ("100AC0000000001".to_string(), vec![a1, a2]),
                ("200AC0000000002".to_string(), vec![b1]),
            ])
        );
    }

    #[test]
    fn valid_date_rejects_malformed_dates() {
        assert!(valid_date("20261117").is_ok());
        assert_eq!(valid_date("2026111").unwrap_err().0, EXIT_USAGE);
        assert_eq!(valid_date("2026-11-17").unwrap_err().0, EXIT_USAGE);
        assert_eq!(valid_date("").unwrap_err().0, EXIT_USAGE);
    }

    #[test]
    fn run_returns_exit_input_for_empty_directory() {
        let dir = TempDir::new("empty-corpus");
        let cli = Cli::try_parse_from([
            "ritsulint",
            "corpus",
            "check-corpus",
            "--xml-dir",
            dir.0.to_str().expect("temp path is UTF-8"),
            "--as-of",
            "20261117",
        ])
        .expect("cli args parse");
        assert_eq!(run(cli).unwrap_err().0, EXIT_INPUT);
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
