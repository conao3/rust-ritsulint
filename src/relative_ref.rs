use crate::generated::ritsulint_api as core;
use crate::law::{Article, Law, Paragraph};
use crate::read_as::{Confidence, Provision, Rule, Status, Warning, WarningIds};
use crate::structure::width;

pub const RULE: Rule = Rule::RelativeRef;
pub const UNIT_RULE: Rule = Rule::MissingUnit;

const APPENDIX_WORDS: [&str; 9] = [
    "別表", "様式", "附則", "別記", "付録", "別図", "別紙", "付表", "告示",
];

/// Whether an article stands for deleted provisions.
pub(crate) fn deleted(article: &Article) -> bool {
    article.num.contains(':') || article.text.ends_with("削除")
}

fn item_base(num: &str) -> Option<(u64, u64)> {
    let part = |s: &str| s.split('_').next()?.parse::<u64>().ok();
    let mut ends = num.split(':');
    let lo = part(ends.next()?)?;
    let hi = ends.next().and_then(part).unwrap_or(lo);
    Some((lo, hi))
}

fn has_item(paragraph: &Paragraph, n: u64) -> bool {
    paragraph
        .items
        .iter()
        .filter_map(|i| item_base(&i.num))
        .any(|(lo, hi)| lo <= n && n <= hi)
}

fn shape(article: &Article) -> String {
    format!("{}: {} paragraphs", article.num, article.paragraphs.len())
}

fn snippet(chars: &[char], offset: usize, length: usize) -> String {
    let clamped = offset.min(chars.len());
    let from = clamped.saturating_sub(25);
    let to = clamped
        .saturating_add(length)
        .saturating_add(25)
        .min(chars.len());
    chars[from..to].iter().collect()
}

fn in_appendix(prefix: &[char]) -> bool {
    let from = prefix.len().saturating_sub(14);
    let tail: String = prefix[from..].iter().collect();
    let tail = tail.rsplit(['、', '。']).next().unwrap_or("");
    APPENDIX_WORDS.iter().any(|w| tail.contains(w))
}

struct Found {
    rule: Rule,
    status: Status,
    confidence: Confidence,
    target: Option<Provision>,
    quoted: String,
    context: String,
    actual: String,
}

fn nat(n: &leanfran::Nat) -> usize {
    usize::try_from(n.clone()).unwrap_or(usize::MAX)
}

fn paragraph_refs(
    law: &Law,
    index: usize,
    article: &Article,
    position: usize,
    paragraph: &Paragraph,
    out: &mut Vec<Found>,
) {
    let text = core::unquote(&paragraph.prose);
    let chars: Vec<char> = text.chars().collect();
    for r in core::relative_refs(&text) {
        let (offset, length, count) = (nat(&r.offset), nat(&r.length), nat(&r.count) as u64);
        let start = offset.min(chars.len());
        let end = start.saturating_add(length).min(chars.len());
        let prefix = &chars[..start];
        let quoted: String = chars[start..end].iter().collect();
        let context = snippet(&chars, start, length);
        let mut push = |rule, status, confidence, target, actual| {
            out.push(Found {
                rule,
                status,
                confidence,
                target,
                quoted: quoted.clone(),
                context: context.clone(),
                actual,
            });
        };
        if r.kind == "missing-unit" {
            if !in_appendix(prefix) {
                push(
                    UNIT_RULE,
                    Status::MissingUnit,
                    Confidence::High,
                    None,
                    String::new(),
                );
            }
            continue;
        }
        if prefix.ends_with(&['準', '用', 'す', 'る']) {
            continue;
        }
        match r.kind.as_str() {
            "prev-article-paragraph" | "next-article-paragraph" => {
                let other = if r.kind == "prev-article-paragraph" {
                    index.checked_sub(1).and_then(|i| law.articles.get(i))
                } else {
                    law.articles.get(index + 1)
                };
                if let Some(other) = other
                    && !deleted(other)
                    && other.paragraph(count).is_none()
                {
                    let target = Provision {
                        article: other.num.clone(),
                        paragraph: count,
                    };
                    push(
                        RULE,
                        Status::NoParagraph,
                        Confidence::High,
                        Some(target),
                        shape(other),
                    );
                }
            }
            "prev-paragraph-item" => {
                if let Some(before) = position
                    .checked_sub(1)
                    .and_then(|i| article.paragraphs.get(i))
                    && !before.items.is_empty()
                    && !has_item(before, count)
                {
                    let target = Provision {
                        article: article.num.clone(),
                        paragraph: before.number(),
                    };
                    let actual = format!(
                        "{}/{}: {} items",
                        article.num,
                        before.number(),
                        before.items.len()
                    );
                    push(RULE, Status::NoItem, Confidence::High, Some(target), actual);
                }
            }
            "prev-paragraphs" => {
                if (position as u64) < count {
                    let confidence = if position == 0 {
                        Confidence::Low
                    } else {
                        Confidence::High
                    };
                    push(RULE, Status::NoParagraph, confidence, None, shape(article));
                }
            }
            "next-paragraph" if position + 1 >= article.paragraphs.len() => {
                push(
                    RULE,
                    Status::NoParagraph,
                    Confidence::High,
                    None,
                    shape(article),
                );
            }
            _ => {}
        }
    }
}

fn item_refs(article: &Article, paragraph: &Paragraph, out: &mut Vec<Found>) {
    // An element can stand for several items (`Num="1:3"`), so the items before one are counted by
    // what the elements stand for, not by the elements.
    let mut before = 0u64;
    for (position, item) in paragraph.items.iter().enumerate() {
        let items_before = before;
        before = before.saturating_add(width(&item.num));
        let text = core::unquote(&item.sentence);
        let chars: Vec<char> = text.chars().collect();
        for r in core::relative_refs(&text) {
            let (offset, length, count) = (nat(&r.offset), nat(&r.length), nat(&r.count) as u64);
            let missing = match r.kind.as_str() {
                "prev-items" => items_before < count,
                "next-item" => position + 1 >= paragraph.items.len(),
                _ => false,
            };
            if missing {
                let start = offset.min(chars.len());
                let end = start.saturating_add(length).min(chars.len());
                out.push(Found {
                    rule: RULE,
                    status: Status::NoItem,
                    confidence: if position == 0 {
                        Confidence::Low
                    } else {
                        Confidence::High
                    },
                    target: None,
                    quoted: chars[start..end].iter().collect(),
                    context: snippet(&chars, start, length),
                    actual: format!(
                        "{}/{}: {} items, item {} of them",
                        article.num,
                        paragraph.number(),
                        paragraph.items.len(),
                        position + 1
                    ),
                });
            }
        }
    }
}

/// References by position (`前条第二項`, `次項`, `前三号`) that point at a paragraph or an item
/// the law does not have, and references that lack their unit (`第九十八第二項`). A paragraph
/// with a read-as clause is not read.
pub fn check(law: &Law) -> Vec<Warning> {
    let mut out = Vec::new();
    let mut ids = WarningIds::default();
    for (index, article) in law.articles.iter().enumerate() {
        for (position, paragraph) in article.paragraphs.iter().enumerate() {
            if paragraph.text.contains("とあるのは") {
                continue;
            }
            let mut found = Vec::new();
            paragraph_refs(law, index, article, position, paragraph, &mut found);
            item_refs(article, paragraph, &mut found);
            let source = Provision {
                article: article.num.clone(),
                paragraph: paragraph.number(),
            };
            for f in found {
                let targets: Vec<Provision> = f.target.into_iter().collect();
                out.push(Warning {
                    id: ids.next(
                        f.rule,
                        &law.law_id,
                        &source,
                        f.status.as_str(),
                        &targets,
                        &f.quoted,
                    ),
                    rule: f.rule,
                    status: f.status,
                    law_id: law.law_id.clone(),
                    law_revision_id: law.revision_id.clone(),
                    law_title: law.title.clone(),
                    source: source.clone(),
                    scope: String::new(),
                    targets,
                    quoted: f.quoted,
                    replacement: String::new(),
                    nearest: String::new(),
                    similarity: 0.0,
                    confidence: f.confidence,
                    context: f.context,
                    actual: f.actual,
                    target_law_id: String::new(),
                    target_law_title: String::new(),
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn law(body: &str) -> Law {
        let xml = format!(
            "<Law><LawBody><LawTitle>テスト規則</LawTitle><MainProvision>{body}</MainProvision></LawBody></Law>"
        );
        Law::from_xml(&xml, "999M60000000001_20260101_000000000000000").expect("the fixture parses")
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

    fn found(body: &str) -> Vec<(String, String, Confidence, String)> {
        check(&law(body))
            .into_iter()
            .map(|w| {
                (
                    w.rule.as_str().to_string(),
                    w.status.as_str().to_string(),
                    w.confidence,
                    w.quoted,
                )
            })
            .collect()
    }

    #[test]
    fn reference_to_a_paragraph_the_article_before_lacks_is_reported() {
        let body = [
            article(
                "45",
                &[
                    "申請書を提出しなければならない。",
                    "図面を添付しなければならない。",
                ],
            ),
            article("45_2", &["国土交通省令で定める者は、次のとおりとする。"]),
            article("46", &["前条第二項第一号の図面に明示しなければならない。"]),
        ]
        .concat();
        assert_eq!(
            found(&body),
            [(
                "relative-ref".to_string(),
                "no-paragraph".to_string(),
                Confidence::High,
                "前条第二項".to_string()
            )]
        );
    }

    #[test]
    fn reference_that_the_law_has_gives_no_warning() {
        let body = [
            article("1", &["次条第二項の規定による。", "前項の場合に準用する。"]),
            article(
                "2",
                &["甲とする。", "前項において準用する前条第九項の規定による。"],
            ),
        ]
        .concat();
        assert!(found(&body).is_empty());
    }

    #[test]
    fn next_paragraph_in_the_last_paragraph_is_reported() {
        let body = article(
            "1",
            &["職員（委員を含む。次項において同じ。）は、秘密を漏らしてはならない。"],
        );
        assert_eq!(found(&body)[0].3, "次項");
    }

    #[test]
    fn law_without_articles_is_read_by_its_paragraphs() {
        let body = "<Paragraph Num=\"1\"><ParagraphSentence>法第三条の政令で定める額は、百万円とする。</ParagraphSentence></Paragraph><Paragraph Num=\"2\"><ParagraphSentence>前二項の額は、毎年度改定する。</ParagraphSentence></Paragraph>";
        let law = law(body);
        assert_eq!(law.articles.len(), 1);
        assert_eq!(law.articles[0].num, "");
        let warnings = check(&law);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].quoted, "前二項");
        assert_eq!(warnings[0].source.article, "");
        assert_eq!(warnings[0].source.paragraph, 2);
    }

    #[test]
    fn reference_without_its_unit_is_reported() {
        let body = article(
            "1",
            &["法第九十八第二項第二号の方法は、別表第一第二号に掲げるものとする。"],
        );
        assert_eq!(
            found(&body),
            [(
                "missing-unit".to_string(),
                "missing-unit".to_string(),
                Confidence::High,
                "第九十八第二項".to_string()
            )]
        );
    }

    #[test]
    fn snippet_clamps_saturating_bounds() {
        let chars: Vec<char> = "前二項の規定".chars().collect();
        assert_eq!(snippet(&chars, usize::MAX, usize::MAX), "前二項の規定");
        assert!(snippet(&[], usize::MAX, usize::MAX).is_empty());
    }

    #[test]
    fn an_element_for_several_items_counts_as_that_many() {
        let paragraph = |items: &[(&str, &str)]| {
            let items: String = items
                .iter()
                .map(|(num, text)| {
                    format!("<Item Num=\"{num}\"><ItemSentence>{text}</ItemSentence></Item>")
                })
                .collect();
            format!(
                "<Article Num=\"1\"><Paragraph Num=\"1\"><ParagraphSentence>次のとおりとする。</ParagraphSentence>{items}</Paragraph></Article>"
            )
        };
        let last = "前三号に掲げるもののほか、必要な事項";
        assert!(found(&paragraph(&[("1:3", "削除"), ("4", last)])).is_empty());
        assert!(
            found(&paragraph(&[
                ("1", "甲"),
                ("2", "乙"),
                ("2_2", "丙"),
                ("3", last)
            ]))
            .is_empty()
        );
        assert!(found(&paragraph(&[("1", "甲"), ("1_2:1_3", "削除"), ("2", last)])).is_empty());
        let short = found(&paragraph(&[("1:2", "削除"), ("3", last)]));
        assert_eq!(short.len(), 1);
        assert_eq!(short[0].2, Confidence::High);
    }
}
