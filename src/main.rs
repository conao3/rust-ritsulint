use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};
use serde::Serialize;

use ritsulint::law::{Law, LawError};
use ritsulint::read_as::{self, Clause, Confidence, Counts, Rule, Warning};
use ritsulint::{check, external, findings, history, reading};

const EXIT_USAGE: u8 = 252;
const EXIT_INPUT: u8 = 254;
const EXIT_FOUND: u8 = 1;

#[derive(Clone, Copy, ValueEnum)]
enum Output {
    Json,
    Text,
    Table,
    /// The data file of the site (`corpus check-corpus` only)
    SiteJson,
}

#[derive(Parser)]
#[command(
    name = "ritsulint",
    version,
    about = "A linter for Japanese statutes (e-Gov law XML)"
)]
struct Cli {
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
    /// The revisions that could not be read. An origin of their laws may be of an earlier revision.
    unreadable: Vec<String>,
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

/// Whether a text has the form of an e-Gov law ID: the era and year in three digits, the kind of
/// law in capitals and the number, which can hold a capital (`326CO0000000319`,
/// `322M4000094A001`, `321CONSTITUTION`).
fn is_law_id(s: &str) -> bool {
    let Some((year, rest)) = s.split_at_checked(3) else {
        return false;
    };
    year.bytes().all(|b| b.is_ascii_digit())
        && rest.starts_with(|c: char| c.is_ascii_uppercase())
        && rest
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_uppercase())
}

/// The law and revision IDs given on the command line for a file, in place of its name.
struct Identity {
    law_id: Option<String>,
    revision_id: Option<String>,
}

impl Identity {
    fn new(
        file: &Path,
        law_id: Option<String>,
        revision_id: Option<String>,
    ) -> Result<Self, (u8, String)> {
        if let Some(id) = law_id.as_deref().filter(|id| !is_law_id(id)) {
            return Err((
                EXIT_USAGE,
                format!("--law-id takes a law ID ({id} is not one)"),
            ));
        }
        let Some(revision) = revision_id.as_deref() else {
            let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let named = is_law_id(stem.split('_').next().unwrap_or(""));
            if law_id.is_none() && !named {
                eprintln!(
                    "ritsulint: warning: the file name does not start with a law ID, so the warning IDs differ from those of corpus check-corpus; give --law-id or --revision-id"
                );
            }
            return Ok(Self {
                law_id,
                revision_id,
            });
        };
        let Some((of, _)) = parse_revision_name(revision).filter(|(id, _)| is_law_id(id)) else {
            return Err((
                EXIT_USAGE,
                format!(
                    "--revision-id takes <law id>_<YYYYMMDD>_<amendment id> ({revision} is not one)"
                ),
            ));
        };
        if law_id.as_deref().is_some_and(|id| id != of) {
            return Err((
                EXIT_USAGE,
                format!("--revision-id {revision} is not a revision of --law-id"),
            ));
        }
        Ok(Self {
            law_id: Some(of.to_string()),
            revision_id,
        })
    }

    fn load(&self, file: &Path) -> Result<Law, LawError> {
        let mut law = Law::from_file(file)?;
        if let Some(id) = &self.law_id {
            law.law_id.clone_from(id);
        }
        if let Some(id) = &self.revision_id {
            law.revision_id.clone_from(id);
        }
        Ok(law)
    }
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

#[derive(Args)]
struct CheckOptions {
    /// Report only this rule (repeat to include several)
    #[arg(long = "rule", value_enum)]
    rules: Vec<Rule>,
    /// Report warnings at this confidence or higher
    #[arg(long, value_enum)]
    min_confidence: Option<Confidence>,
    /// Exit with status 1 if any reported warnings remain
    #[arg(long)]
    fail_on_warnings: bool,
    /// The format of the report
    #[arg(long, value_enum, default_value = "json")]
    output: Output,
    /// Add every read-as clause to the JSON report
    #[arg(long)]
    debug: bool,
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
        /// The law ID (326CO0000000319), for a file whose name does not give it
        #[arg(long)]
        law_id: Option<String>,
        /// The revision ID (<law id>_<YYYYMMDD>_<amendment id>), for a file whose name is not it
        #[arg(long)]
        revision_id: Option<String>,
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

/// The warnings as `site/data/warnings.json` has them.
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct SiteReport<'a> {
    generator: Generator,
    as_of: String,
    laws: u64,
    laws_without_articles: u64,
    counts: &'a Counts,
    external_checked: u64,
    readings: &'a reading::Counts,
    warnings: Vec<SiteWarning<'a>>,
}

/// The crate that gave the warnings.
#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Generator {
    version: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct SiteWarning<'a> {
    id: &'a str,
    rule: Rule,
    status: read_as::Status,
    law_id: &'a str,
    law_title: &'a str,
    source: &'a read_as::Provision,
    scope: &'a str,
    targets: &'a [read_as::Provision],
    quoted: &'a str,
    nearest: &'a str,
    confidence: Confidence,
    #[serde(skip_serializing_if = "str::is_empty")]
    context: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    actual: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    target_law_id: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    target_law_title: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    replacement: Option<&'a str>,
}

impl<'a> SiteReport<'a> {
    /// `as_of` is a valid date as YYYYMMDD.
    fn new(report: &'a Report, as_of: &str) -> Self {
        Self {
            generator: Generator {
                version: env!("CARGO_PKG_VERSION"),
            },
            as_of: format!("{}-{}-{}", &as_of[..4], &as_of[4..6], &as_of[6..]),
            laws: report.laws,
            laws_without_articles: report.laws_without_articles,
            counts: &report.counts,
            external_checked: report.external_checked,
            readings: &report.readings,
            warnings: report
                .warnings
                .iter()
                .map(|w| SiteWarning {
                    id: &w.id,
                    rule: w.rule,
                    status: w.status,
                    law_id: &w.law_id,
                    law_title: &w.law_title,
                    source: &w.source,
                    scope: &w.scope,
                    targets: &w.targets,
                    quoted: &w.quoted,
                    nearest: &w.nearest,
                    confidence: w.confidence,
                    context: &w.context,
                    actual: &w.actual,
                    target_law_id: &w.target_law_id,
                    target_law_title: &w.target_law_title,
                    replacement: (w.rule == reading::RULE).then_some(w.replacement.as_str()),
                })
                .collect(),
        }
    }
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

/// A value on one line of the text report, where tabs separate the columns.
fn text_field(s: &str) -> String {
    s.replace(['\t', '\r', '\n'], " ")
}

/// What a warning is about and what the law has, in two columns: the words before `中` and the
/// nearest text for the rules on quoted words, the words around and what stands there for others.
fn described(w: &Warning) -> (&str, &str) {
    match w.rule {
        Rule::ReadAsQuote | Rule::ReadAsQuoteExternal => (&w.scope, &w.nearest),
        _ => (&w.context, &w.actual),
    }
}

/// One line on the warnings of a report, for the formats that do not hold the counts.
fn summary(report: &Report) -> String {
    let count = |c: Confidence| report.warnings.iter().filter(|w| w.confidence == c).count();
    format!(
        "{} warning(s) in {} law(s) read: {} high, {} medium, {} low",
        report.warnings.len(),
        report.laws,
        count(Confidence::High),
        count(Confidence::Medium),
        count(Confidence::Low)
    )
}

fn check_files(
    files: &[PathBuf],
    load: impl Fn(&Path) -> Result<Law, LawError>,
    debug: bool,
    corpus: bool,
) -> Report {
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
        match load(file) {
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

fn write_report(
    report: &Report,
    output: Output,
    as_of: &str,
    out: &mut impl Write,
) -> io::Result<()> {
    match output {
        Output::SiteJson => writeln!(
            out,
            "{}",
            serde_json::to_string(&SiteReport::new(report, as_of)).expect("the report serializes")
        )?,
        Output::Json => writeln!(
            out,
            "{}",
            serde_json::to_string_pretty(report).expect("the report serializes")
        )?,
        Output::Text => {
            for w in &report.warnings {
                let (about, has) = described(w);
                writeln!(
                    out,
                    "{}\t{}\t{}\t{}\t{}/{}\t{}\t{}\t{}\t{}",
                    w.id,
                    w.rule,
                    w.status,
                    text_field(&w.law_id),
                    text_field(&w.source.article),
                    w.source.paragraph,
                    text_field(about),
                    text_field(&w.quoted),
                    text_field(has),
                    w.confidence
                )?;
            }
        }
        Output::Table => {
            writeln!(
                out,
                "| Id | Rule | Status | Confidence | Law | Source | Scope or context | Quoted | Nearest or actual |"
            )?;
            writeln!(out, "|---|---|---|---|---|---|---|---|---|")?;
            for w in &report.warnings {
                let (about, has) = described(w);
                writeln!(
                    out,
                    "| {} | {} | {} | {} | {} ({}) | {}/{} | {} | {} | {} |",
                    escape_table_cell(&w.id),
                    w.rule,
                    w.status,
                    w.confidence,
                    escape_table_cell(&w.law_title),
                    escape_table_cell(&w.law_id),
                    escape_table_cell(&w.source.article),
                    w.source.paragraph,
                    escape_table_cell(about),
                    escape_table_cell(&w.quoted),
                    escape_table_cell(has)
                )?;
            }
        }
    }
    Ok(())
}

/// The exit code of a command that read a directory: that some law could not be read is told
/// apart from success after the report on the others is written.
fn exit_code(unreadable: &[String]) -> u8 {
    if unreadable.is_empty() { 0 } else { EXIT_INPUT }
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
        let code = exit_code(&unreadable);
        let origins = Origins {
            unreadable,
            origins,
        };
        write_stdout(|out| {
            writeln!(
                out,
                "{}",
                serde_json::to_string_pretty(&origins).expect("the origins serialize")
            )
        })?;
        return Ok(code);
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
        return Ok(exit_code(&unreadable));
    }
    let corpus = matches!(cli.command, Command::Corpus { .. });
    let (files, identity, as_of, options) = match cli.command {
        Command::Law {
            command:
                LawCommand::CheckLaw {
                    xml_file,
                    law_id,
                    revision_id,
                    options,
                },
        } => {
            if matches!(options.output, Output::SiteJson) {
                return Err((
                    EXIT_USAGE,
                    "--output site-json is a format of corpus check-corpus".to_string(),
                ));
            }
            let identity = Identity::new(&xml_file, law_id, revision_id)?;
            (vec![xml_file], identity, String::new(), options)
        }
        Command::Corpus {
            command:
                CorpusCommand::CheckCorpus {
                    xml_dir,
                    as_of,
                    options,
                },
        } => {
            valid_date(&as_of)?;
            let files = revision_files(&xml_dir, &as_of).map_err(|e| (EXIT_INPUT, e))?;
            let identity = Identity {
                law_id: None,
                revision_id: None,
            };
            (files, identity, as_of, options)
        }
        Command::History { .. }
        | Command::Corpus {
            command: CorpusCommand::WriteFindings { .. },
        } => unreachable!("handled above"),
    };
    let mut report = check_files(&files, |file| identity.load(file), options.debug, corpus);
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
        *report.rules.entry(w.rule.as_str().to_string()).or_default() += 1;
    }
    write_stdout(|out| write_report(&report, options.output, &as_of, out))?;
    if matches!(options.output, Output::Text | Output::Table) {
        eprintln!("ritsulint: {}", summary(&report));
    }
    let code = exit_code(&report.unreadable);
    Ok(
        if code == 0 && options.fail_on_warnings && !report.warnings.is_empty() {
            EXIT_FOUND
        } else {
            code
        },
    )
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
    fn is_law_id_takes_the_ids_of_e_gov() {
        for id in ["326CO0000000319", "322M4000094A001", "321CONSTITUTION"] {
            assert!(is_law_id(id), "{id}");
        }
        for text in [
            "",
            "law",
            "326",
            "3260000000319",
            "326CO0000000319_20240401",
            "条例1",
        ] {
            assert!(!is_law_id(text), "{text}");
        }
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
                rule: read_as::RULE,
                status: read_as::Status::Absent,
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
        write_report(&report, Output::Table, "", &mut buf).expect("table writes");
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
        assert_eq!(unescaped_pipes(lines[0]), 10);
        assert_eq!(unescaped_pipes(lines[2]), 10);
        assert!(lines[2].contains("| read-as-quote | absent | high |"));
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
