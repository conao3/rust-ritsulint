use std::collections::HashMap;
use std::fmt;

use clap::{ValueEnum, builder::PossibleValue};
use leanfran::Nat;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::generated::ritsulint_api as core;
use crate::law::{Article, Law, ParagraphRef};

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum Rule {
    ReadAsQuote,
    ReadAsQuoteExternal,
    ReadAsOverlap,
    RelativeRef,
    MissingUnit,
    Numbering,
    TocRange,
    ReferencedTerm,
    Brackets,
    Spelling,
    UnusedDefinition,
    NearTerm,
    DefinitionScope,
}

impl Rule {
    pub const ALL: [Self; 13] = [
        Self::ReadAsQuote,
        Self::ReadAsQuoteExternal,
        Self::ReadAsOverlap,
        Self::RelativeRef,
        Self::MissingUnit,
        Self::Numbering,
        Self::TocRange,
        Self::ReferencedTerm,
        Self::Brackets,
        Self::Spelling,
        Self::UnusedDefinition,
        Self::NearTerm,
        Self::DefinitionScope,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReadAsQuote => "read-as-quote",
            Self::ReadAsQuoteExternal => "read-as-quote-external",
            Self::ReadAsOverlap => "read-as-overlap",
            Self::RelativeRef => "relative-ref",
            Self::MissingUnit => "missing-unit",
            Self::Numbering => "numbering",
            Self::TocRange => "toc-range",
            Self::ReferencedTerm => "referenced-term",
            Self::Brackets => "brackets",
            Self::Spelling => "spelling",
            Self::UnusedDefinition => "unused-definition",
            Self::NearTerm => "near-term",
            Self::DefinitionScope => "definition-scope",
        }
    }
}

const _: () = {
    let mut seen = [false; Rule::ALL.len()];
    let mut i = 0;
    while i < Rule::ALL.len() {
        let idx = match Rule::ALL[i] {
            Rule::ReadAsQuote => 0,
            Rule::ReadAsQuoteExternal => 1,
            Rule::ReadAsOverlap => 2,
            Rule::RelativeRef => 3,
            Rule::MissingUnit => 4,
            Rule::Numbering => 5,
            Rule::TocRange => 6,
            Rule::ReferencedTerm => 7,
            Rule::Brackets => 8,
            Rule::Spelling => 9,
            Rule::UnusedDefinition => 10,
            Rule::NearTerm => 11,
            Rule::DefinitionScope => 12,
        };
        assert!(!seen[idx]);
        seen[idx] = true;
        i += 1;
    }
};

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl ValueEnum for Rule {
    fn value_variants<'a>() -> &'a [Self] {
        &Self::ALL
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        Some(PossibleValue::new(self.as_str()))
    }
}

pub const RULE: Rule = Rule::ReadAsQuote;

#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct Provision {
    pub article: String,
    pub paragraph: u64,
}

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Low,
    Medium,
    High,
}

impl fmt::Display for Confidence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        })
    }
}

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    Present,
    #[serde(rename = "present")]
    PresentWithoutParentheses,
    OtherParagraph,
    Absent,
    NoParagraph,
    NoArticle,
    Direction,
    MissingUnit,
    NoItem,
    DuplicateParagraph,
    DuplicateItem,
    ItemGap,
    TocMalformed,
    TocRange,
    Unpaired,
    TermAbsent,
    MixedKana,
    NearTerm,
    UnusedDefinition,
    DefinitionScope,
}

impl Status {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Present | Self::PresentWithoutParentheses => "present",
            Self::OtherParagraph => "other-paragraph",
            Self::Absent => "absent",
            Self::NoParagraph => "no-paragraph",
            Self::NoArticle => "no-article",
            Self::Direction => "direction",
            Self::MissingUnit => "missing-unit",
            Self::NoItem => "no-item",
            Self::DuplicateParagraph => "duplicate-paragraph",
            Self::DuplicateItem => "duplicate-item",
            Self::ItemGap => "item-gap",
            Self::TocMalformed => "toc-malformed",
            Self::TocRange => "toc-range",
            Self::Unpaired => "unpaired",
            Self::TermAbsent => "term-absent",
            Self::MixedKana => "mixed-kana",
            Self::NearTerm => "near-term",
            Self::UnusedDefinition => "unused-definition",
            Self::DefinitionScope => "definition-scope",
        }
    }

    pub(crate) const fn clause_result(self) -> ClauseResult {
        match self {
            Self::Present | Self::PresentWithoutParentheses => ClauseResult::Present,
            Self::OtherParagraph => ClauseResult::OtherParagraph,
            Self::Absent => ClauseResult::Absent,
            Self::NoParagraph => ClauseResult::NoParagraph,
            Self::NoArticle => ClauseResult::NoArticle,
            _ => ClauseResult::Unsupported,
        }
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ClauseResult {
    Present,
    OtherParagraph,
    Absent,
    NoParagraph,
    NoArticle,
    External,
    Unsupported,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "PascalCase")]
pub struct Warning {
    pub id: String,
    pub rule: Rule,
    pub status: Status,
    pub law_id: String,
    pub law_revision_id: String,
    pub law_title: String,
    pub source: Provision,
    pub scope: String,
    pub targets: Vec<Provision>,
    pub quoted: String,
    pub replacement: String,
    pub nearest: String,
    pub similarity: f64,
    pub confidence: Confidence,
    /// The words around the place the warning is about, for rules other than `read-as-quote`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub context: String,
    /// What the law has where the reference points, for rules other than `read-as-quote`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub actual: String,
    /// The law the clause names, for `read-as-quote-external`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub target_law_id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub target_law_title: String,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "PascalCase")]
pub struct Clause {
    pub law_id: String,
    pub source: Provision,
    pub scope: String,
    pub targets: Vec<Provision>,
    pub quoted: String,
    pub replacement: String,
    pub result: ClauseResult,
    /// The paragraph the clause stands in.
    #[serde(skip)]
    pub at: ParagraphRef,
}

#[derive(Debug, Default, Serialize, Clone)]
#[serde(rename_all = "PascalCase")]
pub struct Counts {
    pub clauses: u64,
    pub checked: u64,
    pub matched: u64,
    pub matched_without_parentheses: u64,
    pub external: u64,
    pub unsupported: u64,
    pub table_paragraphs: u64,
    pub warnings: u64,
}

impl Counts {
    pub fn add(&mut self, other: &Counts) {
        self.clauses += other.clauses;
        self.checked += other.checked;
        self.matched += other.matched;
        self.matched_without_parentheses += other.matched_without_parentheses;
        self.external += other.external;
        self.unsupported += other.unsupported;
        self.table_paragraphs += other.table_paragraphs;
        self.warnings += other.warnings;
    }
}

pub(crate) fn status_of(law: &Law, target: &Provision, quoted: &str) -> Status {
    let Some(article) = law.article(&target.article) else {
        return Status::NoArticle;
    };
    let text = if target.paragraph == 0 {
        &article.text
    } else {
        match article.paragraph(target.paragraph) {
            Some(p) => &p.text,
            None => return Status::NoParagraph,
        }
    };
    let quoted = quoted.replace('／', "");
    if quoted.is_empty() {
        return Status::Absent;
    }
    if text.contains(quoted.as_str()) {
        Status::Present
    } else if core::strip_parens(text).contains(quoted.as_str()) {
        Status::PresentWithoutParentheses
    } else if article.text.contains(quoted.as_str()) {
        Status::OtherParagraph
    } else {
        Status::Absent
    }
}

pub(crate) fn nearest(text: &str, quoted: &str) -> String {
    let t: Vec<char> = text.chars().collect();
    let q: Vec<char> = quoted.chars().collect();
    if t.is_empty() || q.is_empty() || t.len() > 40_000 {
        return String::new();
    }
    let mut best = (0usize, 0usize, 0usize);
    let mut prev = vec![0usize; q.len() + 1];
    for i in 1..=t.len() {
        let mut cur = vec![0usize; q.len() + 1];
        for j in 1..=q.len() {
            if t[i - 1] == q[j - 1] {
                cur[j] = prev[j - 1] + 1;
                if cur[j] > best.0 {
                    best = (cur[j], i, j);
                }
            }
        }
        prev = cur;
    }
    if best.0 == 0 {
        return String::new();
    }
    let aligned = (best.1 - best.0).saturating_sub(best.2 - best.0);
    let lead = |s: usize| t[s..].iter().zip(&q).take_while(|(a, b)| a == b).count();
    let start = (aligned.saturating_sub(4)..=aligned)
        .rev()
        .max_by_key(|&s| lead(s))
        .unwrap_or(aligned);
    let end = (start + q.len() + 4 + (aligned - start)).min(t.len());
    t[start..end].iter().collect()
}

pub(crate) fn similarity(quoted: &str, near: &str) -> f64 {
    let q: Vec<char> = quoted.chars().collect();
    let n: Vec<char> = near.chars().take(q.len()).collect();
    if q.is_empty() || n.is_empty() {
        return 0.0;
    }
    let mut prev: Vec<usize> = (0..=n.len()).collect();
    for i in 1..=q.len() {
        let mut cur = vec![i; n.len() + 1];
        for j in 1..=n.len() {
            let cost = usize::from(q[i - 1] != n[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    let ratio = 1.0 - prev[n.len()] as f64 / q.len().max(n.len()) as f64;
    (ratio * 100.0).round() / 100.0
}

const KANSUJI: &str = "一二三四五六七八九十百千";

/// The articles (`第十九条`) that `text` names in a list that starts right after the name of a law
/// or rule or after a closing parenthesis: `犯罪捜査規範第十六条から第十九条まで` gives both.
fn external_articles(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let starts_with = |at: usize, word: &str| {
        let w: Vec<char> = word.chars().collect();
        chars.len() >= at + w.len() && chars[at..at + w.len()] == w[..]
    };
    let mut found = Vec::new();
    let mut i = 0;
    while i + 1 < chars.len() {
        if !("法令則程範約款）".contains(chars[i]) && chars[i + 1] == '第') {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < chars.len() && chars[j] == '第' {
            let mut k = j + 1;
            while k < chars.len() && KANSUJI.contains(chars[k]) {
                k += 1;
            }
            if k == j + 1 || k >= chars.len() || !"条項号".contains(chars[k]) {
                break;
            }
            if chars[k] == '条' {
                found.push(chars[j..=k].iter().collect());
            }
            j = k + 1;
            while j < chars.len() && (chars[j] == 'の' || KANSUJI.contains(chars[j])) {
                j += 1;
            }
            if j < chars.len() && chars[j] == '（' {
                let mut depth = 0usize;
                while j < chars.len() {
                    match chars[j] {
                        '（' => depth += 1,
                        '）' => depth -= 1,
                        _ => {}
                    }
                    j += 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
            for word in ["、", "及び", "並びに", "又は", "若しくは", "から", "まで"]
            {
                if starts_with(j, word) {
                    j += word.chars().count();
                    break;
                }
            }
        }
        i = j.max(i + 1);
    }
    found
}

/// Whether the text before a clause names one of the articles of `scope` as an article of another
/// law or rule, which makes the clause a reference to that law.
fn lead_names_external(lead: &str, scope: &str) -> bool {
    let external = external_articles(lead);
    if external.is_empty() {
        return false;
    }
    let tail = scope.rsplit('、').next().unwrap_or(scope);
    let chars: Vec<char> = tail.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '第' {
            let mut j = i + 1;
            while j < chars.len() && KANSUJI.contains(chars[j]) {
                j += 1;
            }
            if j > i + 1 && j < chars.len() && chars[j] == '条' {
                let article: String = chars[i..=j].iter().collect();
                if external.contains(&article) {
                    return true;
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    false
}

fn names_article(scope: &str) -> bool {
    let tail = scope.rsplit('、').next().unwrap_or(scope);
    let first = tail.split(['及', '並']).next().unwrap_or(tail);
    let chars: Vec<char> = first.chars().collect();
    chars
        .windows(2)
        .any(|w| w[1] == '条' && KANSUJI.contains(w[0]))
}

fn warning_id(
    rule: Rule,
    law_id: &str,
    source: &Provision,
    scope: &str,
    targets: &[Provision],
    quoted: &str,
    occurrence: usize,
) -> String {
    let targets: String = targets
        .iter()
        .map(|t| format!("{}/{};", t.article, t.paragraph))
        .collect();
    let mut h = Sha256::new();
    for part in [
        rule.as_str(),
        law_id,
        &source.article,
        &source.paragraph.to_string(),
        scope,
        &targets,
        quoted,
        &occurrence.to_string(),
    ] {
        h.update(part.as_bytes());
        h.update([0x1f]);
    }
    h.finalize()
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The IDs of the warnings of one law. Warnings that agree in every part of the ID are told apart
/// by the number of equal ones before them in the law, so that paragraphs with the same number, or
/// with none, give distinct IDs.
#[derive(Default)]
pub struct WarningIds {
    given: HashMap<String, usize>,
}

impl WarningIds {
    pub fn next(
        &mut self,
        rule: Rule,
        law_id: &str,
        source: &Provision,
        scope: &str,
        targets: &[Provision],
        quoted: &str,
    ) -> String {
        let first = warning_id(rule, law_id, source, scope, targets, quoted, 0);
        let given = self.given.entry(first.clone()).or_default();
        let occurrence = *given;
        *given += 1;
        if occurrence == 0 {
            first
        } else {
            warning_id(rule, law_id, source, scope, targets, quoted, occurrence)
        }
    }
}

/// A warning of a rule that names no provision: the words it is about, the words around them
/// and what the law has.
#[allow(clippy::too_many_arguments)]
pub fn plain(
    ids: &mut WarningIds,
    law: &Law,
    rule: Rule,
    status: Status,
    confidence: Confidence,
    source: Provision,
    quoted: String,
    context: String,
    actual: String,
) -> Warning {
    Warning {
        id: ids.next(rule, &law.law_id, &source, status.as_str(), &[], &quoted),
        rule,
        status,
        law_id: law.law_id.clone(),
        law_revision_id: law.revision_id.clone(),
        law_title: law.title.clone(),
        source,
        scope: String::new(),
        targets: Vec::new(),
        quoted,
        replacement: String::new(),
        nearest: String::new(),
        similarity: 0.0,
        confidence,
        context,
        actual,
        target_law_id: String::new(),
        target_law_title: String::new(),
    }
}

fn neighbors(law: &Law, index: usize) -> (&str, &str) {
    let prev = if index == 0 {
        ""
    } else {
        &law.articles[index - 1].num
    };
    let next = law.articles.get(index + 1).map_or("", |a| a.num.as_str());
    (prev, next)
}

fn next_clause_offset(text: &str, from: usize, quoted: &str) -> Option<(usize, usize)> {
    let bracketed = format!("「{quoted}」");
    let mut cursor = from;
    while let Some(rel) = text[cursor..].find(&bracketed) {
        let at = cursor + rel;
        let after = at + bracketed.len();
        if let Some(rest) = text.get(after..) {
            if rest.starts_with("とあるのは") {
                return Some((at, after + "とあるのは".len()));
            }
            if rest.starts_with("とあり") {
                return Some((at, after + "とあり".len()));
            }
        }
        cursor = at + '「'.len_utf8();
    }
    text[from..]
        .find(&bracketed)
        .map(|rel| (from + rel, from + rel + bracketed.len()))
}

fn check_article(
    law: &Law,
    index: usize,
    article: &Article,
    counts: &mut Counts,
    ids: &mut WarningIds,
    out: &mut Vec<Warning>,
    clauses: &mut Vec<Clause>,
) {
    let (prev, next) = neighbors(law, index);
    for (position, paragraph) in article.paragraphs.iter().enumerate() {
        if !paragraph.text.contains("とあるのは") {
            continue;
        }
        if paragraph.text.contains("読み替えられる字句")
            || paragraph.text.contains("欄に掲げる字句")
        {
            counts.table_paragraphs += 1;
            continue;
        }
        let source = Provision {
            article: article.num.clone(),
            paragraph: paragraph.number(),
        };
        let at = ParagraphRef {
            article: index,
            paragraph: position,
        };
        let first = out.len();
        let mut external_block = false;
        let mut search_from = 0usize;
        let findings = core::analyze(
            &paragraph.text,
            &article.num,
            prev,
            next,
            Nat::from(paragraph.number()),
        );
        for f in findings {
            counts.clauses += 1;
            let clause_at = next_clause_offset(&paragraph.text, search_from, &f.quoted);
            if let Some((_, next_from)) = clause_at {
                search_from = next_from;
            }
            match f.kind.as_str() {
                "refs" => {}
                kind => {
                    let result = if kind == "external" {
                        counts.external += 1;
                        ClauseResult::External
                    } else {
                        counts.unsupported += 1;
                        ClauseResult::Unsupported
                    };
                    clauses.push(Clause {
                        law_id: law.law_id.clone(),
                        source: source.clone(),
                        scope: f.scope,
                        targets: Vec::new(),
                        quoted: f.quoted,
                        replacement: f.replacement,
                        result,
                        at,
                    });
                    continue;
                }
            }
            let lead = clause_at.map_or("", |(at, _)| &paragraph.text[..at]);
            external_block = external_block || lead_names_external(lead, &f.scope);
            let targets: Vec<Provision> = f
                .targets
                .into_iter()
                .map(|t| Provision {
                    article: t.article,
                    paragraph: u64::try_from(t.paragraph).unwrap_or(0),
                })
                .collect();
            counts.checked += 1;
            let statuses: Vec<Status> = targets
                .iter()
                .map(|t| status_of(law, t, &f.quoted))
                .collect();
            let best = statuses.iter().copied().min().unwrap_or(Status::Absent);
            if article.num.is_empty() && best == Status::NoArticle {
                counts.external += 1;
                clauses.push(Clause {
                    law_id: law.law_id.clone(),
                    source: source.clone(),
                    scope: f.scope,
                    targets: Vec::new(),
                    quoted: f.quoted,
                    replacement: f.replacement,
                    result: ClauseResult::External,
                    at,
                });
                continue;
            }
            clauses.push(Clause {
                law_id: law.law_id.clone(),
                source: source.clone(),
                scope: f.scope.clone(),
                targets: targets.clone(),
                quoted: f.quoted.clone(),
                replacement: f.replacement.clone(),
                result: best.clause_result(),
                at,
            });
            match best {
                Status::Present => {
                    counts.matched += 1;
                    continue;
                }
                Status::PresentWithoutParentheses => {
                    counts.matched_without_parentheses += 1;
                    continue;
                }
                _ => {}
            }
            let near = targets
                .iter()
                .find_map(|t| law.article(&t.article))
                .map(|a| nearest(&a.text, &f.quoted))
                .unwrap_or_default();
            let sim = similarity(&f.quoted, &near);
            let confidence = if (f.after_law_name && sim < 0.75) || external_block {
                Confidence::Low
            } else if names_article(&f.scope) && best != Status::NoArticle {
                Confidence::High
            } else {
                Confidence::Medium
            };
            counts.warnings += 1;
            out.push(Warning {
                id: ids.next(RULE, &law.law_id, &source, &f.scope, &targets, &f.quoted),
                rule: RULE,
                status: best,
                law_id: law.law_id.clone(),
                law_revision_id: law.revision_id.clone(),
                law_title: law.title.clone(),
                source: source.clone(),
                scope: f.scope,
                targets,
                quoted: f.quoted,
                replacement: f.replacement,
                nearest: near,
                similarity: sim,
                confidence,
                context: String::new(),
                actual: String::new(),
                target_law_id: String::new(),
                target_law_title: String::new(),
            });
        }
        let missing = out[first..]
            .iter()
            .filter(|w| w.status == Status::NoArticle)
            .count();
        if missing >= 2 {
            for w in &mut out[first..] {
                w.confidence = Confidence::Low;
            }
        }
    }
}

pub fn check(law: &Law) -> (Counts, Vec<Warning>, Vec<Clause>) {
    let mut counts = Counts::default();
    let mut out = Vec::new();
    let mut clauses = Vec::new();
    let mut ids = WarningIds::default();
    for (index, article) in law.articles.iter().enumerate() {
        check_article(
            law,
            index,
            article,
            &mut counts,
            &mut ids,
            &mut out,
            &mut clauses,
        );
    }
    (counts, out, clauses)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn law(body: &str) -> Law {
        let xml = format!(
            "<Law><LawBody><LawTitle>テスト法</LawTitle><MainProvision>{body}</MainProvision></LawBody></Law>"
        );
        Law::from_xml(&xml, "999AC0000000001_20260101_000000000000000").expect("the fixture parses")
    }

    fn article(num: &str, paragraphs: &[&str]) -> String {
        let body: String = paragraphs
            .iter()
            .enumerate()
            .map(|(i, p)| {
                format!(
                    "<Paragraph Num=\"{}\"><ParagraphSentence>{p}</ParagraphSentence></Paragraph>",
                    i + 1
                )
            })
            .collect();
        format!("<Article Num=\"{num}\">{body}</Article>")
    }

    fn statuses(body: &str) -> Vec<(String, Confidence, String)> {
        check(&law(body))
            .1
            .into_iter()
            .map(|w| (w.status.as_str().to_string(), w.confidence, w.quoted))
            .collect()
    }

    #[test]
    fn quotation_split_over_two_sentences_is_found() {
        let body = article(
            "1",
            &[
                "<Sentence>期間は、三十日以内とする。</Sentence><Sentence>ただし、延長することができる。</Sentence>",
            ],
        ) + &article(
            "2",
            &[
                "<Sentence>前条の規定は、収容に準用する。この場合において、第一条第一項中「三十日以内とする。但し、延長することができる。」とあるのは「必要と認める期間とする。」と読み替えるものとする。</Sentence>",
            ],
        );
        let found = statuses(&body);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, "absent");
        assert_eq!(found[0].1, Confidence::High);
    }

    #[test]
    fn matching_quotation_gives_no_warning() {
        let body = article("1", &["<Sentence>期間は、三十日以内とする。</Sentence>"])
            + &article(
                "2",
                &[
                    "<Sentence>この場合において、前条中「三十日以内」とあるのは「十日以内」と、「期間」とあるのは「日数」と読み替える。</Sentence>",
                ],
            );
        let (counts, warnings, _) = check(&law(&body));
        assert!(warnings.is_empty());
        assert_eq!(counts.matched, 2);
    }

    #[test]
    fn missing_paragraph_is_reported() {
        let body = article(
            "1",
            &["<Sentence>申請書には、写し二通を添える。</Sentence>"],
        ) + &article(
            "2",
            &[
                "<Sentence>この場合において、届出については、第一条第五項中「二通」とあるのは、「一通」と読み替えるものとする。</Sentence>",
            ],
        );
        let found = statuses(&body);
        assert_eq!(
            found,
            vec![(
                "no-paragraph".to_string(),
                Confidence::High,
                "二通".to_string()
            )]
        );
    }

    #[test]
    fn quotation_in_another_paragraph_is_reported() {
        let body = article(
            "1",
            &[
                "<Sentence>届書を提出する。</Sentence>",
                "<Sentence>第四十条の二第一項の届書とみなす。</Sentence>",
            ],
        ) + &article(
            "2",
            &[
                "<Sentence>この場合において、第一条第一項中「第四十条の二第一項」とあるのは「第五十六条の二第一項」と読み替える。</Sentence>",
            ],
        );
        assert_eq!(statuses(&body)[0].0, "other-paragraph");
    }

    #[test]
    fn reference_to_another_rule_is_skipped() {
        let body = article("1", &["<Sentence>所属長は、報告する。</Sentence>"])
            + &article(
                "2",
                &[
                    "<Sentence>この場合において、拳銃規範第一条第一項中「警察官は、」とあるのは「指揮官は、」と、同条第三項中「所属長」とあるのは「指定所属長」とする。</Sentence>",
                ],
            );
        let (counts, warnings, _) = check(&law(&body));
        assert!(warnings.is_empty());
        assert_eq!(counts.external, 2);
    }

    #[test]
    fn abbreviation_defined_inside_the_quoted_words_matches() {
        let body = article(
            "1",
            &[
                "<Sentence>社会福祉士法（昭和六十二年法律第三十号。以下「法」という。）第十条第二項の指定を受ける。</Sentence>",
            ],
        ) + &article(
            "2",
            &[
                "<Sentence>この場合において、第一条第一項中「法第十条第二項」とあるのは「法第三十五条」と読み替える。</Sentence>",
            ],
        );
        let (counts, warnings, _) = check(&law(&body));
        assert!(warnings.is_empty());
        assert_eq!(counts.matched_without_parentheses, 1);
    }

    #[test]
    fn difference_inside_parentheses_is_reported() {
        let body = article(
            "1",
            &[
                "<Sentence>都道府県知事（特定市町村の区域にある場合にあっては、特定市町村の長）に提出する。</Sentence>",
            ],
        ) + &article(
            "2",
            &[
                "<Sentence>この場合において、第一条中「都道府県知事（特定市町村の区域にある場所にあっては、特定市町村の長）」とあるのは「委任都道府県知事」と読み替える。</Sentence>",
            ],
        );
        let found = statuses(&body);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, "absent");
    }

    #[test]
    fn warning_id_does_not_depend_on_the_revision() {
        let body = article("1", &["<Sentence>期間は、三十日とする。</Sentence>"])
            + &article(
                "2",
                &[
                    "<Sentence>この場合において、前条中「二十日」とあるのは「十日」と読み替える。</Sentence>",
                ],
            );
        let xml = format!(
            "<Law><LawBody><LawTitle>テスト法</LawTitle><MainProvision>{body}</MainProvision></LawBody></Law>"
        );
        let a = check(&Law::from_xml(&xml, "999AC0000000001_20260101_000000000000000").unwrap()).1;
        let b = check(&Law::from_xml(&xml, "999AC0000000001_20270401_509AC0000000001").unwrap()).1;
        assert_eq!(a[0].id, b[0].id);
        assert_ne!(a[0].law_revision_id, b[0].law_revision_id);
    }

    #[test]
    fn empty_quotation_does_not_match_provision_text() {
        let body = article("1", &["<Sentence>期間は、三十日とする。</Sentence>"])
            + &article(
                "2",
                &[
                    "<Sentence>この場合において、第一条中「」とあるのは「十日」と、同条中「／」とあるのは「五日」と読み替える。</Sentence>",
                ],
            );
        let (counts, warnings, _) = check(&law(&body));
        assert_eq!(counts.matched, 0);
        assert_eq!(warnings.len(), 2);
        assert!(warnings.iter().all(|w| w.status == Status::Absent));
    }

    #[test]
    fn enum_as_str_matches_serde_kebab_case() {
        for rule in Rule::ALL {
            assert_eq!(
                serde_json::to_value(rule).expect("rule serializes"),
                serde_json::Value::String(rule.as_str().to_string())
            );
        }
        for status in [
            Status::Present,
            Status::PresentWithoutParentheses,
            Status::OtherParagraph,
            Status::Absent,
            Status::NoParagraph,
            Status::NoArticle,
            Status::Direction,
            Status::MissingUnit,
            Status::NoItem,
            Status::DuplicateParagraph,
            Status::DuplicateItem,
            Status::ItemGap,
            Status::TocMalformed,
            Status::TocRange,
            Status::Unpaired,
            Status::TermAbsent,
            Status::MixedKana,
            Status::NearTerm,
            Status::UnusedDefinition,
            Status::DefinitionScope,
        ] {
            assert_eq!(
                serde_json::to_value(status).expect("status serializes"),
                serde_json::Value::String(status.as_str().to_string())
            );
        }
    }

    #[test]
    fn lead_offset_advances_past_earlier_identical_bracketed_words() {
        let body = article("1", &["<Sentence>期間は、三十日とする。</Sentence>"])
            + &article("2", &["<Sentence>期限は、六十日とする。</Sentence>"])
            + &article(
                "3",
                &[
                    "<Sentence>定義（「二十日」という。）を置き、第一条中「三十日」とあるのは「二十日」と読み替える。犯罪捜査規範第二条の規定を準用する。この場合において、第二条中「二十日」とあるのは「十日」と読み替える。</Sentence>",
                ],
            );
        let (_, warnings, _) = check(&law(&body));
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].quoted, "二十日");
        assert_eq!(warnings[0].confidence, Confidence::Low);
    }
}
