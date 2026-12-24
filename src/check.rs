use crate::law::Law;
use crate::read_as::{self, Clause, Counts, Rule, Warning};
use crate::{reading, relative_ref, structure, terms, text};

/// What the checks found in one law.
#[derive(Debug, Default)]
pub struct LocalFindings {
    pub counts: Counts,
    pub readings: reading::Counts,
    pub warnings: Vec<Warning>,
    pub clauses: Vec<Clause>,
    pub reading_groups: Vec<reading::Group>,
}

/// A check that reads one law without looking at other laws. [`CHECKS`] lists every one.
pub trait Check: Sync {
    /// The rules this check gives warnings of.
    fn rules(&self) -> &'static [Rule];
    /// Reads the law and adds what it finds.
    fn run(&self, law: &Law, findings: &mut LocalFindings);
}

/// The read-as clauses, and the provisions read under them.
struct ReadAs;

impl Check for ReadAs {
    fn rules(&self) -> &'static [Rule] {
        &[read_as::RULE, reading::RULE]
    }

    fn run(&self, law: &Law, findings: &mut LocalFindings) {
        let (counts, quotations, clauses) = read_as::check(law);
        let (readings, overlaps, groups) = reading::check(law, &clauses);
        findings.counts.add(&counts);
        findings.readings.add(&readings);
        findings.warnings.extend(overlaps);
        findings.warnings.extend(quotations);
        findings.clauses.extend(clauses);
        findings.reading_groups.extend(groups);
    }
}

/// A check that gives warnings only.
struct Plain {
    rules: &'static [Rule],
    check: fn(&Law) -> Vec<Warning>,
}

impl Check for Plain {
    fn rules(&self) -> &'static [Rule] {
        self.rules
    }

    fn run(&self, law: &Law, findings: &mut LocalFindings) {
        findings.warnings.extend((self.check)(law));
    }
}

/// Every check of one law, in the order of the report. `read-as-quote-external` is not among
/// them, since it needs the other laws.
pub static CHECKS: [&dyn Check; 5] = [
    &ReadAs,
    &Plain {
        rules: &[relative_ref::RULE, relative_ref::UNIT_RULE],
        check: relative_ref::check,
    },
    &Plain {
        rules: &[structure::NUMBER_RULE, structure::TOC_RULE],
        check: structure::check,
    },
    &Plain {
        rules: &[terms::NEAR_RULE, terms::UNUSED_RULE, terms::SCOPE_RULE],
        check: terms::check,
    },
    &Plain {
        rules: &[text::BRACKET_RULE, text::TERM_RULE, text::SPELLING_RULE],
        check: text::check,
    },
];

/// Runs every check of [`CHECKS`] on a law.
pub fn law(law: &Law) -> LocalFindings {
    let mut findings = LocalFindings::default();
    for check in CHECKS {
        check.run(law, &mut findings);
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_belongs_to_one_check() {
        let mut listed: Vec<&str> = CHECKS
            .iter()
            .flat_map(|c| c.rules())
            .chain([&crate::external::RULE])
            .map(|r| r.as_str())
            .collect();
        listed.sort_unstable();
        let mut all: Vec<&str> = Rule::ALL.iter().map(|r| r.as_str()).collect();
        all.sort_unstable();
        assert_eq!(listed, all);
    }

    #[test]
    fn a_paragraph_without_a_number_and_a_repeated_number_give_distinct_ids() {
        let clause = "この場合において、第一条中「二十日」とあるのは「十日」と読み替える。";
        let paragraph = |num: &str| {
            format!(
                "<Paragraph{num}><ParagraphSentence>{clause}）</ParagraphSentence></Paragraph><Paragraph{num}><ParagraphSentence>前項の届出を（する。</ParagraphSentence></Paragraph>"
            )
        };
        let xml = format!(
            "<Law><LawBody><LawTitle>テスト法</LawTitle><MainProvision><Article Num=\"1\"><Paragraph Num=\"1\"><ParagraphSentence>期間は、三十日とする。</ParagraphSentence></Paragraph></Article><Article Num=\"2\">{0}{0}{1}{1}</Article></MainProvision></LawBody></Law>",
            paragraph(""),
            paragraph(" Num=\"3\"")
        );
        let law_xml = Law::from_xml(&xml, "999AC0000000001").expect("the fixture parses");
        assert!(law_xml.articles[1].paragraph(0).is_none());
        let warnings = law(&law_xml).warnings;
        let count = |rule: Rule| warnings.iter().filter(|w| w.rule == rule).count();
        assert_eq!(count(Rule::ReadAsQuote), 4);
        assert_eq!(count(Rule::Brackets), 4);
        assert_eq!(count(Rule::Numbering), 3);
        let ids: std::collections::HashSet<&str> = warnings.iter().map(|w| w.id.as_str()).collect();
        assert_eq!(ids.len(), warnings.len());
    }
}
