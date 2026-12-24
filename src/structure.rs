use std::collections::HashSet;

use crate::generated::ritsulint_api as core;
use crate::law::Law;
use crate::read_as::{Confidence, Provision, Rule, Status, Warning, WarningIds};

pub const NUMBER_RULE: Rule = Rule::Numbering;
pub const TOC_RULE: Rule = Rule::TocRange;

type Key = Vec<u64>;

/// The first and last number that the `Num` attribute of an article or item stands for
/// (`1:3` for `第一号から第三号まで`).
fn key(num: &str) -> Option<(Key, Key)> {
    let part = |s: &str| {
        s.split('_')
            .map(|x| x.parse().ok())
            .collect::<Option<Key>>()
    };
    let mut ends = num.split(':');
    let lo = part(ends.next()?)?;
    let hi = ends.next().and_then(part).unwrap_or_else(|| lo.clone());
    Some((lo, hi))
}

/// How many provisions a `Num` attribute stands for: 3 for `1:3` and `2_2:2_4`, 1 for `2_2`.
pub(crate) fn width(num: &str) -> u64 {
    let Some((lo, hi)) = key(num) else {
        return 1;
    };
    let at = lo.iter().zip(&hi).take_while(|(a, b)| a == b).count();
    match (lo.get(at), hi.get(at)) {
        (Some(a), Some(b)) => b.saturating_sub(*a).saturating_add(1),
        _ => 1,
    }
}

fn kansuji(text: &str) -> Option<u64> {
    let n = u64::try_from(core::kansuji(text)).ok()?;
    (n > 0).then_some(n)
}

fn is_kansuji(c: char) -> bool {
    "一二三四五六七八九十百千".contains(c)
}

/// The articles a range of the table of contents writes (`第三条―第七条の二`), in order.
fn articles_in(range: &str) -> Vec<Key> {
    let chars: Vec<char> = range.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '第' {
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < chars.len() && is_kansuji(chars[j]) {
            j += 1;
        }
        let head: String = chars[i + 1..j].iter().collect();
        match (kansuji(&head), chars.get(j)) {
            (Some(n), Some('条')) => {
                let mut found = vec![n];
                j += 1;
                while matches!(chars.get(j), Some('の' | 'ノ')) {
                    let mut k = j + 1;
                    while k < chars.len() && is_kansuji(chars[k]) {
                        k += 1;
                    }
                    let branch: String = chars[j + 1..k].iter().collect();
                    match kansuji(&branch) {
                        Some(b) => {
                            found.push(b);
                            j = k;
                        }
                        None => break,
                    }
                }
                out.push(found);
                i = j;
            }
            _ => i += 1,
        }
    }
    out
}

fn show(key: &Key) -> String {
    key.iter()
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join("_")
}

struct Found {
    rule: Rule,
    status: Status,
    source: Provision,
    quoted: String,
    context: String,
    actual: String,
}

/// Paragraph and item numbers that occur twice or skip a number, and ranges of the table of
/// contents that leave out an article of the chapter or section they stand for.
pub fn check(law: &Law) -> Vec<Warning> {
    let mut found = Vec::new();
    for article in &law.articles {
        let mut seen = HashSet::new();
        for paragraph in &article.paragraphs {
            let source = Provision {
                article: article.num.clone(),
                paragraph: paragraph.number(),
            };
            if let Some(num) = paragraph.num
                && !seen.insert(num)
            {
                found.push(Found {
                    rule: NUMBER_RULE,
                    status: Status::DuplicateParagraph,
                    source: source.clone(),
                    quoted: num.to_string(),
                    context: paragraph.prose.chars().take(60).collect(),
                    actual: String::new(),
                });
            }
            let mut items = HashSet::new();
            let mut before: Option<Key> = None;
            for item in &paragraph.items {
                if !item.num.is_empty() && !items.insert(item.num.as_str()) {
                    found.push(Found {
                        rule: NUMBER_RULE,
                        status: Status::DuplicateItem,
                        source: source.clone(),
                        quoted: item.num.clone(),
                        context: item.sentence.chars().take(60).collect(),
                        actual: String::new(),
                    });
                }
                let Some((lo, hi)) = key(&item.num) else {
                    continue;
                };
                if let Some(prev) = &before
                    && lo[0] > prev[0] + 1
                {
                    found.push(Found {
                        rule: NUMBER_RULE,
                        status: Status::ItemGap,
                        source: source.clone(),
                        quoted: item.num.clone(),
                        context: item.sentence.chars().take(60).collect(),
                        actual: format!("after item {}", show(prev)),
                    });
                }
                before = Some(match before {
                    Some(prev) if prev > hi => prev,
                    _ => hi,
                });
            }
        }
    }
    for entry in &law.toc {
        let Some((first, last)) = &entry.body else {
            continue;
        };
        let (Some((first, _)), Some((_, last))) = (key(first), key(last)) else {
            continue;
        };
        let written = articles_in(&entry.range);
        let (Some(from), Some(to)) = (written.first(), written.last()) else {
            continue;
        };
        if &first < from || &last > to {
            let malformed = written.len() == 1 && entry.range.contains('―');
            found.push(Found {
                rule: TOC_RULE,
                status: if malformed {
                    Status::TocMalformed
                } else {
                    Status::TocRange
                },
                source: Provision {
                    article: show(&first),
                    paragraph: 0,
                },
                quoted: entry.range.clone(),
                context: entry.label.clone(),
                actual: format!("{}..{}", show(&first), show(&last)),
            });
        }
    }
    let mut out: Vec<Warning> = Vec::new();
    let mut ids = WarningIds::default();
    for f in found {
        out.push(Warning {
            id: ids.next(
                f.rule,
                &law.law_id,
                &f.source,
                f.status.as_str(),
                &[],
                &f.quoted,
            ),
            rule: f.rule,
            status: f.status,
            law_id: law.law_id.clone(),
            law_revision_id: law.revision_id.clone(),
            law_title: law.title.clone(),
            source: f.source,
            scope: String::new(),
            targets: Vec::new(),
            quoted: f.quoted,
            replacement: String::new(),
            nearest: String::new(),
            similarity: 0.0,
            confidence: if f.status == Status::ItemGap {
                Confidence::Medium
            } else {
                Confidence::High
            },
            context: f.context,
            actual: f.actual,
            target_law_id: String::new(),
            target_law_title: String::new(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn law(toc: &str, body: &str) -> Law {
        let xml = format!(
            "<Law><LawNum>令和八年法律第一号</LawNum><LawBody><LawTitle>テスト法</LawTitle>{toc}<MainProvision>{body}</MainProvision></LawBody></Law>"
        );
        Law::from_xml(&xml, "999AC0000000001_20260101_000000000000000").expect("the fixture parses")
    }

    fn article(num: &str) -> String {
        format!(
            "<Article Num=\"{num}\"><Paragraph Num=\"1\"><ParagraphSentence>本文</ParagraphSentence></Paragraph></Article>"
        )
    }

    #[test]
    fn range_of_the_table_of_contents_that_leaves_out_the_last_article_is_reported() {
        let toc = "<TOC><TOCChapter Num=\"1\"><ChapterTitle>第一章　総則</ChapterTitle><ArticleRange>（第一条―第二条の二）</ArticleRange></TOCChapter></TOC>";
        let body = format!(
            "<Chapter Num=\"1\">{}{}{}{}</Chapter>",
            article("1"),
            article("2"),
            article("2_2"),
            article("2_3")
        );
        let found = check(&law(toc, &body));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].status, Status::TocRange);
        assert_eq!(found[0].actual, "1..2_3");
    }

    #[test]
    fn range_that_covers_the_chapter_gives_no_warning() {
        let toc = "<TOC><TOCChapter Num=\"1\"><ChapterTitle>第一章　総則</ChapterTitle><ArticleRange>（第一条・第二条ノ二）</ArticleRange></TOCChapter></TOC>";
        let body = format!(
            "<Chapter Num=\"1\">{}{}</Chapter>",
            article("1"),
            article("2_2")
        );
        assert!(check(&law(toc, &body)).is_empty());
    }

    #[test]
    fn item_number_written_twice_is_reported() {
        let body = "<Article Num=\"1\"><Paragraph Num=\"1\"><ParagraphSentence>次のとおりとする。</ParagraphSentence><Item Num=\"1\"><ItemSentence>甲</ItemSentence></Item><Item Num=\"2\"><ItemSentence>乙</ItemSentence></Item><Item Num=\"2\"><ItemSentence>丙</ItemSentence></Item><Item Num=\"4\"><ItemSentence>丁</ItemSentence></Item></Paragraph></Article>";
        let statuses: Vec<Status> = check(&law("", body))
            .into_iter()
            .map(|w| w.status)
            .collect();
        assert_eq!(statuses, [Status::DuplicateItem, Status::ItemGap]);
    }
}
