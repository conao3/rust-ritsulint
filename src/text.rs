use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

use crate::generated::ritsulint_api as core;
use crate::law::Law;
use crate::read_as::{Confidence, Provision, Rule, Status, Warning, WarningIds, plain};
use crate::relative_ref::deleted;

pub const BRACKET_RULE: Rule = Rule::Brackets;
pub const SPELLING_RULE: Rule = Rule::Spelling;
pub const TERM_RULE: Rule = Rule::ReferencedTerm;

static ARTICLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("(^|[^法令則程範約款）号])第([一二三四五六七八九十百千]+)条((?:の[一二三四五六七八九十百千]+)*)")
        .expect("the pattern is valid")
});

/// The article `同条` stands for: the last article the text before it names without the name of
/// a law, as the `Num` attribute.
fn same_article(before: &str) -> Option<String> {
    let last = ARTICLE.captures_iter(before).last()?;
    let end = last.get(0)?.end();
    if before[end..].contains('条') {
        return None;
    }
    let mut key = u64::try_from(core::kansuji(&last[2])).ok()?.to_string();
    for branch in last[3].split('の').filter(|b| !b.is_empty()) {
        key.push('_');
        key.push_str(&u64::try_from(core::kansuji(branch)).ok()?.to_string());
    }
    Some(key)
}

static KATAKANA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("[ァ-ヶー]{4,}").expect("the pattern is valid"));

static REFERENCED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        "(前条|次条|同条)?(前項|第([一二三四五六七八九十百]+)項)に規定する([\\p{Han}ァ-ヶー]{2,20})",
    )
    .expect("the pattern is valid")
});

fn large(c: char) -> char {
    match c {
        'ッ' => 'ツ',
        'ャ' => 'ヤ',
        'ュ' => 'ユ',
        'ョ' => 'ヨ',
        'ァ' => 'ア',
        'ィ' => 'イ',
        'ゥ' => 'ウ',
        'ェ' => 'エ',
        'ォ' => 'オ',
        c => c,
    }
}

/// The first bracket of a text that has no partner, as its description and its position in
/// characters: a quotation mark, or a parenthesis outside quotations. A quotation may hold half
/// of a pair of parentheses.
fn unpaired(chars: &[char]) -> Option<(String, usize)> {
    let mut open: Vec<usize> = Vec::new();
    for (i, c) in chars.iter().enumerate() {
        match c {
            '「' => open.push(i),
            '」' if open.pop().is_none() => return Some(("」 without 「".to_string(), i)),
            _ => {}
        }
    }
    if let Some(&i) = open.first() {
        return Some(("「 not closed".to_string(), i));
    }
    let mut quotes = 0usize;
    for (i, c) in chars.iter().enumerate() {
        match c {
            '「' => quotes += 1,
            '」' => quotes -= 1,
            '（' if quotes == 0 => open.push(i),
            '）' if quotes == 0 && open.pop().is_none() => {
                return Some(("） without （".to_string(), i));
            }
            _ => {}
        }
    }
    open.first().map(|&i| ("（ not closed".to_string(), i))
}

const SUFFIXES: [&str; 12] = [
    "以外", "以内", "以上", "以下", "内", "外", "等", "中", "後", "前", "時", "分",
];
const GENERIC: [&str; 24] = [
    "手続", "場合", "事項", "措置", "規定", "方法", "基準", "要件", "期間", "期限", "金額", "書類",
    "行為", "事由", "区分", "割合", "事務", "業務", "権限", "範囲", "条件", "事業", "職員", "機関",
];

/// The words around the part of a text that starts at the byte `start`.
fn snippet(text: &str, start: usize, part: &str) -> String {
    let before: Vec<char> = text[..start].chars().collect();
    let head = before[before.len().saturating_sub(20)..].iter();
    head.copied()
        .chain(text[start..].chars().take(part.chars().count() + 20))
        .collect()
}

/// The sentence that `before` ends in, from its start. A `。` inside parentheses ends a remark,
/// not the sentence.
fn sentence(before: &str) -> &str {
    let mut depth = 0usize;
    let mut start = 0;
    for (i, c) in before.char_indices() {
        match c {
            '（' => depth += 1,
            '）' => depth = depth.saturating_sub(1),
            '。' if depth == 0 => start = i + c.len_utf8(),
            _ => {}
        }
    }
    &before[start..]
}

/// Brackets that do not pair in a paragraph, katakana words written with both a small and a
/// large kana in one law, and `第N項に規定するX` where the paragraph named has no `X`.
pub fn check(law: &Law) -> Vec<Warning> {
    let mut out = Vec::new();
    let mut ids = WarningIds::default();
    let mut words: BTreeMap<String, BTreeMap<String, (usize, Provision, String)>> = BTreeMap::new();
    for (index, article) in law.articles.iter().enumerate() {
        for (position, paragraph) in article.paragraphs.iter().enumerate() {
            let source = Provision {
                article: article.num.clone(),
                paragraph: paragraph.number(),
            };
            let chars: Vec<char> = paragraph.prose.chars().collect();
            if !paragraph.text.contains("とあるのは")
                && let Some((what, at)) = unpaired(&chars)
            {
                let opening = matches!(chars[at], '「' | '（');
                let (from, to) = if opening {
                    (at, (at + 12).min(chars.len()))
                } else {
                    (at.saturating_sub(11), at + 1)
                };
                out.push(plain(
                    &mut ids,
                    law,
                    BRACKET_RULE,
                    Status::Unpaired,
                    Confidence::Medium,
                    source.clone(),
                    chars[from..to].iter().collect(),
                    chars[from.saturating_sub(40)..(to + 40).min(chars.len())]
                        .iter()
                        .collect(),
                    what,
                ));
            }
            for m in KATAKANA.find_iter(&paragraph.prose) {
                let word = m.as_str();
                let key: String = word.chars().map(large).collect();
                let entry = words
                    .entry(key)
                    .or_default()
                    .entry(word.to_string())
                    .or_insert_with(|| {
                        (
                            0,
                            source.clone(),
                            snippet(&paragraph.prose, m.start(), word),
                        )
                    });
                entry.0 += 1;
            }
            if paragraph.text.contains("とあるのは") {
                continue;
            }
            let prose = core::unquote(&paragraph.prose);
            for m in REFERENCED.captures_iter(&prose) {
                let whole = m.get(0).expect("the match exists");
                let before = &prose[..whole.start()];
                let number = match m.get(3) {
                    Some(n) => u64::try_from(core::kansuji(n.as_str())).unwrap_or(0),
                    None => 0,
                };
                let target = match (m.get(1).map(|x| x.as_str()), number) {
                    (Some("前条"), n) if n > 0 => index
                        .checked_sub(1)
                        .and_then(|i| law.articles.get(i))
                        .filter(|a| !deleted(a))
                        .and_then(|a| a.paragraph(n)),
                    (Some("次条"), n) if n > 0 => law
                        .articles
                        .get(index + 1)
                        .filter(|a| !deleted(a))
                        .and_then(|a| a.paragraph(n)),
                    (Some("同条"), n) if n > 0 => same_article(before)
                        .and_then(|key| law.article(&key))
                        .and_then(|a| a.paragraph(n)),
                    (None, 0) => position
                        .checked_sub(1)
                        .and_then(|i| article.paragraphs.get(i)),
                    (None, n) => {
                        let outside = ["条", "同項", "附則", "別表", "法", "令", "則"]
                            .iter()
                            .any(|w| sentence(before).contains(w));
                        if outside || before.ends_with('び') || before.ends_with('、') {
                            None
                        } else {
                            article.paragraph(n)
                        }
                    }
                    _ => None,
                };
                let Some(target) = target else {
                    continue;
                };
                let mut term = &m[4];
                if let Some(at) = term.find(['第', '又', '及', '若', '並']) {
                    term = &term[..at];
                }
                for lead in ["各", "当該"] {
                    term = term.strip_prefix(lead).unwrap_or(term);
                }
                if let Some(cut) = SUFFIXES.iter().find_map(|x| term.strip_suffix(x)) {
                    term = cut;
                }
                let length = term.chars().count();
                if length < 5
                    || GENERIC.iter().any(|g| term.ends_with(g))
                    || before.ends_with("及び")
                    || before.ends_with("又は")
                {
                    continue;
                }
                let shorter: String = term.chars().take(length - 1).collect();
                let stem: String = term.chars().take(2).collect();
                if target.text.contains(term) || target.text.contains(&shorter) {
                    continue;
                }
                let mut warning = plain(
                    &mut ids,
                    law,
                    TERM_RULE,
                    Status::TermAbsent,
                    if target.text.contains(&stem) {
                        Confidence::Low
                    } else {
                        Confidence::Medium
                    },
                    source.clone(),
                    whole.as_str().to_string(),
                    snippet(&prose, whole.start(), whole.as_str()),
                    target.number().to_string(),
                );
                warning.nearest = target.prose.chars().take(200).collect();
                out.push(warning);
            }
        }
    }
    for forms in words.values().filter(|f| f.len() > 1) {
        let common = forms
            .iter()
            .max_by_key(|(_, (n, _, _))| *n)
            .map(|(w, _)| w.clone())
            .unwrap_or_default();
        for (word, (n, source, context)) in forms {
            if *word != common {
                out.push(plain(
                    &mut ids,
                    law,
                    SPELLING_RULE,
                    Status::MixedKana,
                    Confidence::Medium,
                    source.clone(),
                    word.clone(),
                    context.clone(),
                    format!("{common} ({} times), {word} ({n} times)", forms[&common].0),
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn law(articles: &[&[&str]]) -> Law {
        let body: String = articles
            .iter()
            .enumerate()
            .map(|(i, paragraphs)| {
                let inner: String = paragraphs
                    .iter()
                    .enumerate()
                    .map(|(j, text)| {
                        format!(
                            "<Paragraph Num=\"{}\"><ParagraphSentence>{text}</ParagraphSentence></Paragraph>",
                            j + 1
                        )
                    })
                    .collect();
                format!("<Article Num=\"{}\">{inner}</Article>", i + 1)
            })
            .collect();
        let xml = format!(
            "<Law><LawBody><LawTitle>テスト規則</LawTitle><MainProvision>{body}</MainProvision></LawBody></Law>"
        );
        Law::from_xml(&xml, "999M60000000001_20260101_000000000000000").expect("the fixture parses")
    }

    fn found(articles: &[&[&str]]) -> Vec<(String, String)> {
        check(&law(articles))
            .into_iter()
            .map(|w| (w.rule.as_str().to_string(), w.quoted))
            .collect()
    }

    #[test]
    fn closing_brackets_and_read_as_paragraphs_are_handled() {
        let cp: [&[&str]; 1] = [&["事業者は、届け出なければならない。）"]];
        assert_eq!(found(&cp)[0].0, "brackets");
        let cq: [&[&str]; 1] = [&["事業者は、届け出なければならない。」"]];
        assert_eq!(found(&cq)[0].0, "brackets");
        let ra: [&[&str]; 1] =
            [&["この場合において、（第一条中「甲」とあるのは「乙」と読み替える。"]];
        assert!(found(&ra).is_empty());
    }

    #[test]
    fn referenced_term_covers_relative_articles_exclusions_and_low_confidence_stem() {
        let prev_a: [&[&str]; 2] = [
            &["帳簿を備える。", "書類を保存する。"],
            &["前条第二項に規定する特定個人情報ファイルを提出する。"],
        ];
        assert_eq!(found(&prev_a)[0].0, "referenced-term");
        let next_a: [&[&str]; 2] = [
            &["次条第一項に規定する特定個人情報ファイルを提出する。"],
            &["書類を保存する。"],
        ];
        assert_eq!(found(&next_a)[0].0, "referenced-term");
        let same_a: [&[&str]; 2] = [
            &["帳簿を備える。", "書類を保存する。"],
            &["第一条第一項の規定により、同条第二項に規定する特定個人情報ファイルを提出する。"],
        ];
        assert_eq!(found(&same_a)[0].0, "referenced-term");
        let short_gen: [&[&str]; 1] = [&[
            "書類を保存する。",
            "前項に規定する届出書及び前項に規定する必要な事項を記載する。",
        ]];
        assert!(found(&short_gen).is_empty());
        let stem_w = check(&law(&[&[
            "特定個人情報を保護する。",
            "前項に規定する特定施設設置届出を行う。",
        ]]));
        assert_eq!(stem_w.len(), 1);
        assert_eq!(stem_w[0].confidence, Confidence::Low);
    }

    #[test]
    fn parenthesis_that_is_not_closed_is_reported() {
        let articles: [&[&str]; 1] =
            [&["事業者（外国法人を除く。以下同じ。は、届け出なければならない。"]];
        assert_eq!(
            found(&articles),
            [(
                "brackets".to_string(),
                "（外国法人を除く。以下同".to_string()
            )]
        );
    }

    #[test]
    fn half_a_pair_inside_a_quotation_gives_no_warning() {
        let articles: [&[&str]; 1] = [&["帳簿には「氏名（法人にあっては」の次に名称を記載する。"]];
        assert!(found(&articles).is_empty());
    }

    #[test]
    fn word_written_with_a_small_and_a_large_kana_is_reported() {
        let articles: [&[&str]; 2] = [
            &[
                "インターネットを利用して公表する。",
                "インターネットによる公表は、毎年行う。",
            ],
            &["インターネツトを利用する方法とする。"],
        ];
        assert_eq!(
            found(&articles),
            [("spelling".to_string(), "インターネツト".to_string())]
        );
    }

    #[test]
    fn term_the_named_paragraph_lacks_is_reported() {
        let articles: [&[&str]; 1] = [&[
            "市町村は、特別徴収対象年金給付の支払をする者に通知する。",
            "前項に規定する特別徴収対象被保険者は、届け出なければならない。",
        ]];
        assert_eq!(
            found(&articles),
            [(
                "referenced-term".to_string(),
                "前項に規定する特別徴収対象被保険者".to_string()
            )]
        );
    }

    #[test]
    fn a_repeated_reference_gives_distinct_ids_with_its_own_context() {
        let warnings = check(&law(&[&[
            "書類を保存する。",
            "甲は、前項に規定する特定個人情報ファイルを出す。乙は、前項に規定する特定個人情報ファイルを受け取る。丙は、前項に規定する特定施設設置届出を行う。",
        ]]));
        assert_eq!(warnings.len(), 3);
        assert_ne!(warnings[0].id, warnings[1].id);
        assert!(warnings[0].context.starts_with("甲は"));
        assert!(warnings[1].context.contains("受け取る"));
        // Another reference before it does not change the ID of a warning.
        let alone = check(&law(&[&[
            "書類を保存する。",
            "丙は、前項に規定する特定施設設置届出を行う。",
        ]]));
        assert_eq!(alone[0].id, warnings[2].id);
    }

    #[test]
    fn a_law_named_in_an_earlier_sentence_does_not_hide_a_reference() {
        let first = "書類を保存する。";
        let reference = "第一項に規定する特定個人情報ファイルを提出する。";
        let earlier = format!("会社法の規定による。{reference}");
        assert_eq!(found(&[&[first, &earlier]]).len(), 1);
        let remark = format!("会社法（商法を含む。以下同じ。）{reference}");
        assert!(found(&[&[first, &remark]]).is_empty());
    }

    #[test]
    fn a_deleted_article_is_not_searched_for_a_term() {
        let deleted: [&[&str]; 2] = [
            &["削除"],
            &["前条第一項に規定する特定個人情報ファイルを提出する。"],
        ];
        assert!(found(&deleted).is_empty());
    }
}
