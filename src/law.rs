use std::collections::HashMap;
use std::fs;
use std::num::NonZeroU64;
use std::path::Path;

use roxmltree::{Document, Node};

#[derive(Debug)]
pub struct Item {
    pub num: String,
    pub sentence: String,
}

#[derive(Debug)]
pub struct Paragraph {
    /// The `Num` attribute, or `None` for a paragraph without a number.
    pub num: Option<NonZeroU64>,
    pub text: String,
    /// The text without numbers, titles, captions, tables, figures and forms.
    pub prose: String,
    pub items: Vec<Item>,
}

/// An entry of the table of contents that gives a range of articles, with the first and last
/// article of the part of the main provisions it stands for.
#[derive(Debug)]
pub struct TocEntry {
    pub label: String,
    pub range: String,
    pub body: Option<(String, String)>,
}

/// An article. `num` is empty for the one article that stands for the main provisions of a law
/// that is not divided into articles.
#[derive(Debug)]
pub struct Article {
    pub num: String,
    pub text: String,
    pub paragraphs: Vec<Paragraph>,
}

#[derive(Debug)]
pub struct Law {
    pub law_id: String,
    pub revision_id: String,
    pub title: String,
    pub law_num: String,
    pub toc: Vec<TocEntry>,
    /// The whole text of the law: main and supplementary provisions, tables and forms.
    pub full_text: String,
    pub articles: Vec<Article>,
    index: HashMap<String, usize>,
}

#[derive(Debug)]
pub struct LawError {
    pub path: String,
    pub message: String,
}

impl std::fmt::Display for LawError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

fn collect_text(node: Node, out: &mut String) {
    for child in node.children() {
        if child.is_text() {
            if let Some(t) = child.text() {
                out.extend(t.chars().filter(|c| !c.is_whitespace()));
            }
        } else if child.is_element() && child.tag_name().name() != "Rt" {
            collect_text(child, out);
        }
    }
}

fn text_of(node: Node) -> String {
    let mut out = String::new();
    collect_text(node, &mut out);
    out
}

const NOT_PROSE: [&str; 10] = [
    "Rt",
    "ParagraphNum",
    "ParagraphCaption",
    "ItemTitle",
    "NewProvision",
    "TableStruct",
    "Table",
    "FigStruct",
    "StyleStruct",
    "FormatStruct",
];

fn collect_prose(node: Node, out: &mut String) {
    for child in node.children() {
        if child.is_text() {
            if let Some(t) = child.text() {
                out.extend(t.chars().filter(|c| !c.is_whitespace()));
            }
        } else if child.is_element() {
            let tag = child.tag_name().name();
            let subitem_title = tag.starts_with("Subitem") && tag.ends_with("Title");
            if !subitem_title && !NOT_PROSE.contains(&tag) {
                collect_prose(child, out);
            }
        }
    }
}

fn prose_of(node: Node) -> String {
    let mut out = String::new();
    collect_prose(node, &mut out);
    out
}

/// The paragraphs that are children of an article, or of the main provisions of a law that
/// is not divided into articles.
fn paragraphs_of(node: Node) -> Vec<Paragraph> {
    node.children()
        .filter(|n| n.has_tag_name("Paragraph"))
        .map(|p| Paragraph {
            num: p.attribute("Num").and_then(|n| n.parse().ok()),
            text: text_of(p),
            prose: prose_of(p),
            items: p
                .children()
                .filter(|n| n.has_tag_name("Item"))
                .map(|i| Item {
                    num: i.attribute("Num").unwrap_or_default().to_string(),
                    sentence: i
                        .children()
                        .find(|n| n.has_tag_name("ItemSentence"))
                        .map(prose_of)
                        .unwrap_or_default(),
                })
                .collect(),
        })
        .collect()
}

/// Articles under the law's structural divisions, not articles quoted inside amendments.
fn collect_articles<'a, 'input>(
    node: Node<'a, 'input>,
    recursive: bool,
    out: &mut Vec<Node<'a, 'input>>,
) {
    for child in node.children().filter(Node::is_element) {
        match child.tag_name().name() {
            "Article" => out.push(child),
            "Part" | "Chapter" | "Section" | "Subsection" | "Division" if recursive => {
                collect_articles(child, recursive, out);
            }
            _ => {}
        }
    }
}

fn body_tag(toc_tag: &str) -> Option<&'static str> {
    match toc_tag {
        "TOCPart" => Some("Part"),
        "TOCChapter" => Some("Chapter"),
        "TOCSection" => Some("Section"),
        "TOCSubsection" => Some("Subsection"),
        "TOCDivision" => Some("Division"),
        _ => None,
    }
}

fn collect_toc(toc: Node, body: Option<Node>, out: &mut Vec<TocEntry>) {
    for entry in toc.children().filter(|n| n.is_element()) {
        let Some(tag) = body_tag(entry.tag_name().name()) else {
            continue;
        };
        let found = body.and_then(|b| {
            b.children()
                .find(|n| n.has_tag_name(tag) && n.attribute("Num") == entry.attribute("Num"))
        });
        let nested = entry
            .children()
            .any(|n| n.is_element() && body_tag(n.tag_name().name()).is_some());
        if let Some(range) = entry.children().find(|n| n.has_tag_name("ArticleRange")) {
            let mut articles = Vec::new();
            if let Some(body) = found {
                collect_articles(body, !nested, &mut articles);
            }
            let mut nums = articles.into_iter().filter_map(|n| n.attribute("Num"));
            let first = nums.next();
            let last = nums.next_back().or(first);
            out.push(TocEntry {
                label: entry
                    .children()
                    .find(|n| n.tag_name().name().ends_with("Title"))
                    .map(text_of)
                    .unwrap_or_default(),
                range: text_of(range),
                body: first.zip(last).map(|(a, b)| (a.to_string(), b.to_string())),
            });
        }
        collect_toc(entry, found, out);
    }
}

const MAX_XML_DEPTH: usize = 128;

fn check_element_depth(root: Node) -> Result<(), String> {
    let mut stack = vec![(root, 0usize)];
    while let Some((node, depth)) = stack.pop() {
        for child in node.children().filter(Node::is_element) {
            let next = depth + 1;
            if next > MAX_XML_DEPTH {
                return Err("XML nesting is too deep".to_string());
            }
            stack.push((child, next));
        }
    }
    Ok(())
}

impl Law {
    pub fn from_file(path: &Path) -> Result<Law, LawError> {
        let err = |message: String| LawError {
            path: path.display().to_string(),
            message,
        };
        let revision_id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| err("the file name is not valid UTF-8".to_string()))?
            .to_string();
        let source = fs::read_to_string(path).map_err(|e| err(e.to_string()))?;
        Law::from_xml(&source, &revision_id).map_err(err)
    }

    pub fn from_xml(source: &str, revision_id: &str) -> Result<Law, String> {
        let doc = Document::parse(source).map_err(|e| e.to_string())?;
        check_element_depth(doc.root())?;
        let law_id = revision_id
            .split('_')
            .next()
            .unwrap_or(revision_id)
            .to_string();
        let law = doc.descendants().find(|n| n.has_tag_name("Law"));
        let body = law
            .and_then(|n| n.children().find(|n| n.has_tag_name("LawBody")))
            .ok_or_else(|| "missing LawBody element".to_string())?;
        let main = body.children().find(|n| n.has_tag_name("MainProvision"));
        let title = body
            .children()
            .find(|n| n.has_tag_name("LawTitle"))
            .map(text_of)
            .unwrap_or_default();
        let law_num = law
            .and_then(|n| n.children().find(|n| n.has_tag_name("LawNum")))
            .map(text_of)
            .unwrap_or_default();
        let mut toc = Vec::new();
        if let Some(node) = body.children().find(|n| n.has_tag_name("TOC")) {
            collect_toc(node, main, &mut toc);
        }
        let full_text = text_of(body);
        let mut articles = Vec::new();
        if let Some(main) = main {
            let mut nodes = Vec::new();
            collect_articles(main, true, &mut nodes);
            for node in nodes {
                articles.push(Article {
                    num: node.attribute("Num").unwrap_or_default().to_string(),
                    text: text_of(node),
                    paragraphs: paragraphs_of(node),
                });
            }
            if articles.is_empty() {
                let paragraphs = paragraphs_of(main);
                if !paragraphs.is_empty() {
                    articles.push(Article {
                        num: String::new(),
                        text: text_of(main),
                        paragraphs,
                    });
                }
            }
        }
        let mut index = HashMap::new();
        for (i, a) in articles.iter().enumerate() {
            index.entry(a.num.clone()).or_insert(i);
        }
        Ok(Law {
            law_id,
            revision_id: revision_id.to_string(),
            title,
            law_num,
            toc,
            full_text,
            articles,
            index,
        })
    }

    pub fn article(&self, num: &str) -> Option<&Article> {
        self.index.get(num).map(|&i| &self.articles[i])
    }
}

/// The place of a paragraph in a law. It tells apart paragraphs that have the same number or none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ParagraphRef {
    pub article: usize,
    pub paragraph: usize,
}

impl Article {
    /// The paragraph with this number. A paragraph without a number is not found by 0.
    pub fn paragraph(&self, num: u64) -> Option<&Paragraph> {
        let num = NonZeroU64::new(num)?;
        self.paragraphs.iter().find(|p| p.num == Some(num))
    }
}

impl Paragraph {
    /// The number as reports write it: 0 for a paragraph without one.
    pub fn number(&self) -> u64 {
        self.num.map_or(0, NonZeroU64::get)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structural_articles_exclude_amendments_and_supplementary_provisions() {
        let xml = r#"
            <Law><LawBody>
              <TOC><TOCChapter Num="1"><ArticleRange>（第一条―第二条）</ArticleRange></TOCChapter></TOC>
              <MainProvision><Chapter Num="1">
                <Article Num="1"><Paragraph Num="1">
                  <ParagraphSentence><Sentence>改正する。</Sentence></ParagraphSentence>
                  <AmendProvision><NewProvision>
                    <Article Num="99"><Paragraph Num="1"><ParagraphSentence>改正文</ParagraphSentence></Paragraph></Article>
                  </NewProvision></AmendProvision>
                </Paragraph></Article>
                <Section Num="1"><Article Num="2"><Paragraph Num="1"><ParagraphSentence>前条第一項</ParagraphSentence></Paragraph></Article></Section>
              </Chapter></MainProvision>
              <SupplProvision><Article Num="3"><Paragraph Num="1"><ParagraphSentence>附則</ParagraphSentence></Paragraph></Article></SupplProvision>
            </LawBody></Law>
        "#;
        let law = Law::from_xml(xml, "999AC0000000001").expect("the XML parses");
        let numbers: Vec<_> = law.articles.iter().map(|a| a.num.as_str()).collect();
        assert_eq!(numbers, ["1", "2"]);
        assert!(law.article("99").is_none());
        assert!(law.article("3").is_none());
        assert_eq!(law.toc[0].body, Some(("1".into(), "2".into())));
        assert_eq!(law.articles[0].paragraphs[0].prose, "改正する。");
        assert!(law.full_text.contains("改正文"));
        assert!(law.full_text.contains("附則"));
    }

    #[test]
    fn an_amendment_does_not_hide_articleless_main_paragraphs() {
        let xml = r#"
            <Law><LawBody><MainProvision>
              <Paragraph Num="1"><ParagraphSentence>本文</ParagraphSentence>
                <AmendProvision><NewProvision><Article Num="9"/></NewProvision></AmendProvision>
              </Paragraph>
              <Paragraph Num="2"><ParagraphSentence>前二項の規定による。</ParagraphSentence></Paragraph>
            </MainProvision></LawBody></Law>
        "#;
        let law = Law::from_xml(xml, "999AC0000000001").expect("the XML parses");
        assert_eq!(law.articles.len(), 1);
        assert_eq!(law.articles[0].num, "");
        assert_eq!(law.articles[0].paragraphs.len(), 2);
        let warnings = crate::relative_ref::check(&law);
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].quoted, "前二項");
    }

    #[test]
    fn deeper_subitem_titles_are_not_prose() {
        let xml = r#"
            <Law><LawBody><MainProvision><Paragraph Num="1">
              <ParagraphSentence><Sentence>本文<Ruby>条<Rt>じょう</Rt></Ruby>。</Sentence></ParagraphSentence>
              <Item Num="1"><ItemTitle>一</ItemTitle><ItemSentence><Sentence>項目。</Sentence></ItemSentence>
                <Subitem1 Num="1"><Subitem1Title>イ</Subitem1Title><Subitem1Sentence>細目。</Subitem1Sentence>
                  <Subitem2 Num="1"><Subitem2Title>（１）</Subitem2Title>
                    <Subitem3 Num="1"><Subitem3Title>（ａ）</Subitem3Title>
                      <Subitem4 Num="1"><Subitem4Title>前二項</Subitem4Title><Subitem4Sentence>深い細目。</Subitem4Sentence></Subitem4>
                    </Subitem3>
                  </Subitem2>
                </Subitem1>
              </Item>
            </Paragraph></MainProvision></LawBody></Law>
        "#;
        let law = Law::from_xml(xml, "999AC0000000001").expect("the XML parses");
        let paragraph = &law.articles[0].paragraphs[0];
        assert_eq!(paragraph.prose, "本文条。項目。細目。深い細目。");
        assert_eq!(paragraph.items[0].sentence, "項目。");
        assert!(crate::relative_ref::check(&law).is_empty());
    }

    #[test]
    fn rejects_xml_without_law_body() {
        let err = Law::from_xml("<a/>", "999AC0000000001").unwrap_err();
        assert!(err.contains("missing LawBody element"));
        let err_no_body = Law::from_xml(
            "<Law><LawNum>令和八年法律第一号</LawNum></Law>",
            "999AC0000000001",
        )
        .unwrap_err();
        assert!(err_no_body.contains("missing LawBody element"));
    }

    #[test]
    fn rejects_deeply_nested_xml_without_stack_overflow() {
        let handle = std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(|| {
                let xml = format!(
                    "<Law><LawBody>{}本文{}</LawBody></Law>",
                    "<a>".repeat(20_000),
                    "</a>".repeat(20_000)
                );
                let err = Law::from_xml(&xml, "999AC0000000001").unwrap_err();
                assert_eq!(err, "XML nesting is too deep");
            })
            .expect("the worker thread starts");
        handle.join().expect("the worker thread finishes");
    }

    #[test]
    fn strips_ruby_rt_collects_nested_toc_and_ignores_amend_articles() {
        let xml = "<Law><LawBody><LawTitle>テスト法</LawTitle><TOC><TOCChapter Num=\"1\"><ChapterTitle>第一章</ChapterTitle><TOCSection Num=\"1\"><SectionTitle>第一節</SectionTitle><ArticleRange>（第一条―第二条）</ArticleRange></TOCSection></TOCChapter></TOC><MainProvision><Article Num=\"1\"><Paragraph Num=\"1\"><ParagraphSentence><Sentence><Ruby>瑕疵<Rt>かし</Rt></Ruby>を修補する。</Sentence></ParagraphSentence></Paragraph></Article><Article Num=\"2\"><Paragraph Num=\"1\"><ParagraphSentence><Sentence>本文</Sentence></ParagraphSentence><AmendProvision><NewProvision><Article Num=\"99\"><Paragraph Num=\"1\"><ParagraphSentence><Sentence>新設</Sentence></ParagraphSentence></Paragraph></Article></NewProvision></AmendProvision></Paragraph></Article></MainProvision></LawBody></Law>";
        let p = Law::from_xml(xml, "999AC0000000020_20260101_000000000000000").unwrap();
        assert_eq!(p.articles.len(), 2);
        assert!(p.article("99").is_none());
        assert_eq!(p.article("1").unwrap().text, "瑕疵を修補する。");
        assert!(p.toc.iter().any(|e| e.label == "第一節"));
    }
}
