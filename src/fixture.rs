//! XML that the unit tests of several rules build their laws from.

/// An article whose paragraphs are numbered from 1. The paragraphs are XML and go in as they are.
pub(crate) fn article(num: &str, paragraphs: &[&str]) -> String {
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
