use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::LazyLock;

use regex::Regex;

use crate::generated::ritsulint_api as core;
use crate::law::Law;
use crate::read_as::{
    Confidence, Provision, Status, Warning, nearest, similarity, status_of, warning_id,
};

pub const RULE: &str = "read-as-quote-external";

const N: &str = "[一二三四五六七八九十百千]+";

static LAW_NUM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        "(?:明治|大正|昭和|平成|令和)[元一二三四五六七八九十]+年[^（）。「」、]{{1,25}}?第{N}号"
    ))
    .expect("the pattern is valid")
});

static ABBREVIATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        "（((?:明治|大正|昭和|平成|令和)[元一二三四五六七八九十]+年[^（）。「」、]{{1,25}}?第{N}号)。[^（）「」]{{0,40}}?以下(この[^「」、。]{{1,12}}において)?(?:単に)?「([^「」]{{1,30}})」という。[^（）]*）"
    ))
    .expect("the pattern is valid")
});

static CLAUSE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        "(同条|[^「」。、（）]{{1,60}}?)(（[^（）]*(?:（[^（）]*）[^（）]*)*）)?(?:第({N}(?:の{N})*)条)?(?:第({N})項)?中「([^「」]{{2,300}})」とあるのは"
    ))
    .expect("the pattern is valid")
});

const SAME_LAW: [&str; 4] = ["同法", "同令", "同規則", "同省令"];
const GLUE: [&str; 6] = ["する", "及び", "又は", "並びに", "おいて", "かかわらず"];
const NOT_CURRENT: [&str; 8] = [
    "旧",
    "改正前",
    "改正後",
    "廃止前",
    "新法",
    "新令",
    "新規則",
    "読み替え",
];
const TRANSITIONAL: [&str; 9] = [
    "復帰に伴う",
    "に対処するため",
    "施行法",
    "暫定措置",
    "の一部を改正する",
    "年度における",
    "整備",
    "経過措置",
    "解散",
];

/// A read-as clause that names a provision of another law, before the law is looked up.
pub struct Pending {
    law_id: String,
    law_revision_id: String,
    law_title: String,
    source: Provision,
    name: String,
    law_num: Option<String>,
    same: bool,
    article: Option<String>,
    paragraph: u64,
    scope: String,
    quoted: String,
    abbreviations: Rc<HashMap<String, String>>,
    group: usize,
}

fn article_key(text: &str) -> Option<String> {
    let parts: Vec<String> = text
        .split('の')
        .map(|p| u64::try_from(core::kansuji(p)).unwrap_or(0))
        .map(|n| n.to_string())
        .collect();
    (!parts.iter().any(|p| p == "0")).then(|| parts.join("_"))
}

/// The clauses of a law that write the name of a law, a law number or an abbreviation right
/// before the article they quote from.
pub fn collect(law: &Law) -> Vec<Pending> {
    let mut abbreviations: HashMap<String, HashSet<String>> = HashMap::new();
    for article in &law.articles {
        for m in ABBREVIATION.captures_iter(&article.text) {
            if m.get(2).is_none() {
                abbreviations
                    .entry(m[3].to_string())
                    .or_default()
                    .insert(m[1].to_string());
            }
        }
    }
    let abbreviations: Rc<HashMap<String, String>> = Rc::new(
        abbreviations
            .into_iter()
            .filter(|(_, nums)| nums.len() == 1)
            .filter_map(|(name, nums)| Some((name, nums.into_iter().next()?)))
            .collect(),
    );
    let mut out = Vec::new();
    let mut group = 0;
    for article in &law.articles {
        for paragraph in &article.paragraphs {
            if !paragraph.text.contains("とあるのは") {
                continue;
            }
            group += 1;
            for m in CLAUSE.captures_iter(&paragraph.text) {
                let name = m[1].to_string();
                let whole = m.get(0).map_or("", |x| x.as_str());
                out.push(Pending {
                    law_id: law.law_id.clone(),
                    law_revision_id: law.revision_id.clone(),
                    law_title: law.title.clone(),
                    source: Provision {
                        article: article.num.clone(),
                        paragraph: paragraph.num,
                    },
                    same: name == "同条" || SAME_LAW.iter().any(|s| name.ends_with(s)),
                    law_num: m
                        .get(2)
                        .and_then(|p| LAW_NUM.find(p.as_str()))
                        .map(|x| x.as_str().to_string()),
                    article: m.get(3).and_then(|a| article_key(a.as_str())),
                    paragraph: m
                        .get(4)
                        .map_or(0, |p| u64::try_from(core::kansuji(p.as_str())).unwrap_or(0)),
                    scope: whole.split("中「").next().unwrap_or("").to_string(),
                    quoted: m[5].to_string(),
                    abbreviations: Rc::clone(&abbreviations),
                    name,
                    group,
                });
            }
        }
    }
    out
}

/// The titles and law numbers of the corpus, each to the law that alone has it.
#[derive(Default)]
pub struct Index {
    titles: HashMap<String, Vec<String>>,
    numbers: HashMap<String, Vec<String>>,
    pub files: HashMap<String, PathBuf>,
}

impl Index {
    pub fn add(&mut self, law: &Law, file: PathBuf) {
        self.titles
            .entry(law.title.clone())
            .or_default()
            .push(law.law_id.clone());
        self.numbers
            .entry(law.law_num.clone())
            .or_default()
            .push(law.law_id.clone());
        self.files.insert(law.law_id.clone(), file);
    }

    fn by_number(&self, number: &str) -> Option<&String> {
        self.numbers.get(number).filter(|l| l.len() == 1)?.first()
    }

    fn by_title(&self, name: &str) -> Option<&String> {
        let chars: Vec<char> = name.chars().collect();
        (0..chars.len().saturating_sub(1)).find_map(|i| {
            let tail: String = chars[i..].iter().collect();
            let head: String = chars[..i].iter().collect();
            let whole = i == 0 || GLUE.iter().any(|g| head.ends_with(g));
            self.titles
                .get(&tail)
                .filter(|l| l.len() == 1 && whole)?
                .first()
        })
    }

    fn resolve(&self, p: &Pending) -> Option<&String> {
        if NOT_CURRENT.iter().any(|w| p.name.contains(w)) {
            return None;
        }
        if let Some(found) = p.law_num.as_deref().and_then(|n| self.by_number(n)) {
            return Some(found);
        }
        if let Some(found) = self.by_title(&p.name) {
            return Some(found);
        }
        p.abbreviations
            .iter()
            .find(|(a, _)| {
                p.name == **a || GLUE.iter().any(|g| p.name.ends_with(&format!("{g}{a}")))
            })
            .and_then(|(_, number)| self.by_number(number))
    }
}

#[derive(Default)]
pub struct Counts {
    pub checked: u64,
    pub matched: u64,
}

/// Looks up the provision each clause names in the law it names and reports the clauses whose
/// quoted words are not there. `load` reads a law of the corpus by its ID.
pub fn check(
    pending: &[Pending],
    index: &Index,
    mut load: impl FnMut(&str) -> Option<Law>,
) -> (Counts, Vec<Warning>) {
    let mut laws: HashMap<String, Option<Law>> = HashMap::new();
    let mut counts = Counts::default();
    let mut out: Vec<Warning> = Vec::new();
    let mut last: Option<(usize, String, String, Option<String>)> = None;
    for p in pending {
        let previous = last
            .as_ref()
            .filter(|(g, l, _, _)| *g == p.group && l == &p.law_id)
            .cloned();
        let (target_law, article) = if p.name == "同条" {
            match previous {
                Some((_, _, law, Some(article))) => (law, article),
                _ => {
                    last = None;
                    continue;
                }
            }
        } else if p.same {
            match (previous, &p.article) {
                (Some((_, _, law, _)), Some(article)) => (law, article.clone()),
                _ => {
                    last = None;
                    continue;
                }
            }
        } else {
            match (index.resolve(p), &p.article) {
                (Some(law), Some(article)) => (law.clone(), article.clone()),
                _ => {
                    last = None;
                    continue;
                }
            }
        };
        last = Some((
            p.group,
            p.law_id.clone(),
            target_law.clone(),
            Some(article.clone()),
        ));
        if target_law == p.law_id {
            continue;
        }
        let Some(law) = laws
            .entry(target_law.clone())
            .or_insert_with(|| load(&target_law))
            .as_ref()
        else {
            continue;
        };
        let target = Provision {
            article,
            paragraph: p.paragraph,
        };
        counts.checked += 1;
        let status = status_of(law, &target, &p.quoted);
        if matches!(status, Status::Present | Status::PresentWithoutParentheses) {
            counts.matched += 1;
            continue;
        }
        let near = law
            .article(&target.article)
            .map(|a| nearest(&a.text, &p.quoted))
            .unwrap_or_default();
        let targets = vec![target];
        let occurrence = out
            .iter()
            .filter(|w| {
                w.law_id == p.law_id
                    && w.source == p.source
                    && w.scope == p.scope
                    && w.quoted == p.quoted
            })
            .count();
        out.push(Warning {
            id: warning_id(
                RULE,
                &p.law_id,
                &p.source,
                &format!("{}\u{1f}{}", p.scope, target_law),
                &targets,
                &p.quoted,
                occurrence,
            ),
            rule: RULE.to_string(),
            status: status.name().to_string(),
            law_id: p.law_id.clone(),
            law_revision_id: p.law_revision_id.clone(),
            law_title: p.law_title.clone(),
            source: p.source.clone(),
            scope: p.scope.clone(),
            targets,
            quoted: p.quoted.clone(),
            replacement: String::new(),
            similarity: similarity(&p.quoted, &near),
            nearest: near,
            confidence: if TRANSITIONAL.iter().any(|w| p.law_title.contains(w)) {
                Confidence::Low
            } else {
                Confidence::Medium
            },
            context: String::new(),
            actual: String::new(),
            target_law_id: law.law_id.clone(),
            target_law_title: law.title.clone(),
        });
    }
    (counts, out)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn law_xml(title: &str, law_num: &str, body: &str) -> String {
        format!(
            "<Law><LawNum>{law_num}</LawNum><LawBody><LawTitle>{title}</LawTitle><MainProvision>{body}</MainProvision></LawBody></Law>"
        )
    }

    fn run_check(
        source: (&str, &str, &str, &str),
        targets: &[(&str, &str, &str, &str)],
    ) -> (Counts, Vec<Warning>) {
        let source_xml = law_xml(source.1, source.2, source.3);
        let source_law = Law::from_xml(&source_xml, source.0).expect("source fixture parses");
        let mut index = Index::default();
        index.add(&source_law, PathBuf::new());
        let mut stored: HashMap<String, (String, String)> = HashMap::new();
        for &(rev, title, law_num, body) in targets {
            let xml = law_xml(title, law_num, body);
            let law = Law::from_xml(&xml, rev).expect("target fixture parses");
            let id = law.law_id.clone();
            index.add(&law, PathBuf::new());
            stored.insert(id, (rev.to_string(), xml));
        }
        let pending = collect(&source_law);
        check(&pending, &index, |id| {
            stored
                .get(id)
                .and_then(|(rev, xml)| Law::from_xml(xml, rev).ok())
        })
    }

    #[test]
    fn resolves_target_by_title_and_reports_absent_quote() {
        let target_body = article("1", &["<Sentence>期間は、三十日とする。</Sentence>"]);
        let source_body = article(
            "1",
            &[
                "<Sentence>この場合において、対象法第一条中「二十日」とあるのは「十日」と読み替える。</Sentence>",
            ],
        );
        let (counts, warnings) = run_check(
            (
                "200AC0000000002_20260101_000000000000000",
                "参照法",
                "令和二年法律第二号",
                &source_body,
            ),
            &[(
                "100AC0000000001_20260101_000000000000000",
                "対象法",
                "令和元年法律第一号",
                &target_body,
            )],
        );
        assert_eq!(counts.checked, 1);
        assert_eq!(counts.matched, 0);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].rule, RULE);
        assert_eq!(warnings[0].status, "absent");
        assert_eq!(warnings[0].confidence, Confidence::Medium);
        assert_eq!(warnings[0].target_law_id, "100AC0000000001");
        assert_eq!(warnings[0].target_law_title, "対象法");
        assert_eq!(warnings[0].quoted, "二十日");
    }

    #[test]
    fn resolves_target_by_law_number_in_parentheses() {
        let target_body = article("2", &["<Sentence>届出をする。</Sentence>"]);
        let source_body = article(
            "1",
            &[
                "<Sentence>この場合において、別名法（昭和六十年法律第十号）第二条中「申請」とあるのは「届出」と読み替える。</Sentence>",
            ],
        );
        let (counts, warnings) = run_check(
            (
                "200AC0000000002_20260101_000000000000000",
                "参照法",
                "令和二年法律第二号",
                &source_body,
            ),
            &[(
                "100AC0000000001_20260101_000000000000000",
                "本来の名称法",
                "昭和六十年法律第十号",
                &target_body,
            )],
        );
        assert_eq!(counts.checked, 1);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].target_law_id, "100AC0000000001");
        assert_eq!(warnings[0].quoted, "申請");
    }

    #[test]
    fn resolves_target_by_defined_abbreviation() {
        let target_body = article("3", &["<Sentence>許可を受ける。</Sentence>"]);
        let source_body = article(
            "1",
            &[
                "<Sentence>基本法（平成十年法律第五号。以下「基法」という。）の規定による。</Sentence>",
            ],
        ) + &article(
            "2",
            &[
                "<Sentence>この場合において、基法第三条中「認可」とあるのは「許可」と読み替える。</Sentence>",
            ],
        );
        let (counts, warnings) = run_check(
            (
                "200AC0000000002_20260101_000000000000000",
                "参照法",
                "令和二年法律第二号",
                &source_body,
            ),
            &[(
                "100AC0000000001_20260101_000000000000000",
                "基本法",
                "平成十年法律第五号",
                &target_body,
            )],
        );
        assert_eq!(counts.checked, 1);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].target_law_id, "100AC0000000001");
        assert_eq!(warnings[0].quoted, "認可");
    }

    #[test]
    fn carries_over_target_law_and_article_for_same_law_and_same_article() {
        let target_body = article(
            "1",
            &[
                "<Sentence>期間は、三十日とする。</Sentence>",
                "<Sentence>届書を提出する。</Sentence>",
            ],
        ) + &article("2", &["<Sentence>許可を受ける。</Sentence>"]);
        let source_body = article(
            "1",
            &[
                "<Sentence>この場合において、対象法第一条第一項中「三十日」とあるのは「十日」と、同条第二項中「申請書」とあるのは「届書」と、同法第二条中「認可」とあるのは「許可」と読み替える。</Sentence>",
            ],
        );
        let (counts, warnings) = run_check(
            (
                "200AC0000000002_20260101_000000000000000",
                "参照法",
                "令和二年法律第二号",
                &source_body,
            ),
            &[(
                "100AC0000000001_20260101_000000000000000",
                "対象法",
                "令和元年法律第一号",
                &target_body,
            )],
        );
        assert_eq!(counts.checked, 3);
        assert_eq!(counts.matched, 1);
        assert_eq!(warnings.len(), 2);
        assert_eq!(warnings[0].quoted, "申請書");
        assert_eq!(
            warnings[0].targets,
            vec![Provision {
                article: "1".to_string(),
                paragraph: 2,
            }]
        );
        assert_eq!(warnings[1].quoted, "認可");
        assert_eq!(
            warnings[1].targets,
            vec![Provision {
                article: "2".to_string(),
                paragraph: 0,
            }]
        );
    }

    #[test]
    fn skips_not_current_law_names() {
        let target_body = article("1", &["<Sentence>期間は、三十日とする。</Sentence>"]);
        let source_body = article(
            "1",
            &[
                "<Sentence>この場合において、旧対象法第一条中「二十日」とあるのは「十日」と読み替える。</Sentence>",
            ],
        );
        let (counts, warnings) = run_check(
            (
                "200AC0000000002_20260101_000000000000000",
                "参照法",
                "令和二年法律第二号",
                &source_body,
            ),
            &[(
                "100AC0000000001_20260101_000000000000000",
                "対象法",
                "令和元年法律第一号",
                &target_body,
            )],
        );
        assert_eq!(counts.checked, 0);
        assert!(warnings.is_empty());
    }

    #[test]
    fn marks_transitional_law_title_as_low_confidence() {
        let target_body = article("1", &["<Sentence>期間は、三十日とする。</Sentence>"]);
        let source_body = article(
            "1",
            &[
                "<Sentence>この場合において、対象法第一条中「二十日」とあるのは「十日」と読み替える。</Sentence>",
            ],
        );
        let (counts, warnings) = run_check(
            (
                "200AC0000000002_20260101_000000000000000",
                "対象法施行法",
                "令和二年法律第二号",
                &source_body,
            ),
            &[(
                "100AC0000000001_20260101_000000000000000",
                "対象法",
                "令和元年法律第一号",
                &target_body,
            )],
        );
        assert_eq!(counts.checked, 1);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].confidence, Confidence::Low);
    }
}
