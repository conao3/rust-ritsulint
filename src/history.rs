use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::check;
use crate::law::Law;
use crate::read_as::{self, Clause, Warning};

/// Since which revision a warning of the latest revision has been given, and what the revision
/// before that had in its place.
#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Origin {
    pub id: String,
    pub rule: String,
    pub law_id: String,
    pub first_revision_id: String,
    /// `oldest`: given since the oldest revision read. `enacted`: the oldest revision is the law
    /// as enacted. `target-changed`: the revision before had the same read-as clause, resolved
    /// to the same provisions, with the quoted words there. `renumbered`: the same clause
    /// matched other provisions. `clause-new`: the revision before lacked the clause.
    /// `was-unchecked`: the revision before had the clause outside what the rule resolves.
    /// `introduced`: a warning of another rule that the revision before lacked.
    pub kind: String,
    pub revisions: usize,
}

struct Revision {
    id: String,
    warnings: Vec<Warning>,
    clauses: Vec<Clause>,
}

fn read(file: &Path) -> Option<Revision> {
    let law = Law::from_file(file).ok()?;
    if law.articles.is_empty() {
        return None;
    }
    let findings = check::law(&law);
    Some(Revision {
        id: law.revision_id,
        warnings: findings.warnings,
        clauses: findings.clauses,
    })
}

fn same_clause(w: &Warning, quoted: &str, replacement: &str) -> bool {
    w.quoted == quoted && w.replacement == replacement
}

fn before<'a>(previous: &'a Revision, current: &Warning) -> Option<&'a Warning> {
    if let Some(same) = previous.warnings.iter().find(|w| w.id == current.id) {
        return Some(same);
    }
    if current.rule != read_as::RULE {
        return None;
    }
    let candidates: Vec<&Warning> = previous
        .warnings
        .iter()
        .filter(|w| w.rule == current.rule && same_clause(w, &current.quoted, &current.replacement))
        .collect();
    candidates
        .iter()
        .find(|w| w.source == current.source && w.scope == current.scope)
        .or_else(|| candidates.iter().find(|w| w.source == current.source))
        .or_else(|| candidates.first())
        .copied()
}

fn kind(previous: &Revision, first: &Warning) -> &'static str {
    if first.rule != read_as::RULE {
        return "introduced";
    }
    let candidates: Vec<&Clause> = previous
        .clauses
        .iter()
        .filter(|c| c.quoted == first.quoted && c.replacement == first.replacement)
        .collect();
    let clause = candidates
        .iter()
        .find(|c| c.source == first.source && c.scope == first.scope)
        .or_else(|| candidates.iter().find(|c| c.source == first.source))
        .or_else(|| candidates.first());
    match clause {
        None => "clause-new",
        Some(c) if c.result == "present" => {
            if c.targets == first.targets && c.source == first.source {
                "target-changed"
            } else {
                "renumbered"
            }
        }
        Some(_) => "was-unchecked",
    }
}

/// For every law in `files` (revision files grouped by law, oldest first), the origin of each
/// warning of its latest revision. The rules that need the whole corpus are not run.
pub fn origins(files: &BTreeMap<String, Vec<PathBuf>>) -> Vec<Origin> {
    let mut out = Vec::new();
    for (law_id, paths) in files {
        let revisions: Vec<Revision> = paths.iter().filter_map(|p| read(p)).collect();
        let Some(latest) = revisions.last() else {
            continue;
        };
        for warning in &latest.warnings {
            let mut index = revisions.len() - 1;
            let mut current = warning;
            while index > 0 {
                match before(&revisions[index - 1], current) {
                    Some(w) => {
                        current = w;
                        index -= 1;
                    }
                    None => break,
                }
            }
            let first = &revisions[index];
            out.push(Origin {
                id: warning.id.clone(),
                rule: warning.rule.clone(),
                law_id: law_id.clone(),
                first_revision_id: first.id.clone(),
                kind: if index > 0 {
                    kind(&revisions[index - 1], current)
                } else if first.id.ends_with("_000000000000000") {
                    "enacted"
                } else {
                    "oldest"
                }
                .to_string(),
                revisions: revisions.len(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "ritsulint-history-{name}-{}-{n}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).expect("temp dir is created");
            Self(dir)
        }

        fn write_revision(&self, rev: &str, body: &str) -> PathBuf {
            let xml = format!(
                "<Law><LawBody><LawTitle>テスト法</LawTitle><MainProvision>{body}</MainProvision></LawBody></Law>"
            );
            let path = self.0.join(format!("{rev}.xml"));
            fs::write(&path, xml).expect("fixture revision is written");
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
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

    #[test]
    fn classifies_target_changed_origin() {
        let dir = TempDir::new("target-changed");
        let rev1 = "999AC0000000001_20250101_000000000000000";
        let rev2 = "999AC0000000001_20260101_508AC0000000001";
        let clause = article(
            "2",
            &[
                "<Sentence>この場合において、第一条中「二十日」とあるのは「十日」と読み替える。</Sentence>",
            ],
        );
        let p1 = dir.write_revision(
            rev1,
            &(article("1", &["<Sentence>期間は、二十日とする。</Sentence>"]) + &clause),
        );
        let p2 = dir.write_revision(
            rev2,
            &(article("1", &["<Sentence>期間は、三十日とする。</Sentence>"]) + &clause),
        );
        let files = BTreeMap::from([("999AC0000000001".to_string(), vec![p1, p2])]);
        let found = origins(&files);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].rule, read_as::RULE);
        assert_eq!(found[0].first_revision_id, rev2);
        assert_eq!(found[0].kind, "target-changed");
        assert_eq!(found[0].revisions, 2);
    }

    #[test]
    fn classifies_clause_new_origin() {
        let dir = TempDir::new("clause-new");
        let rev1 = "999AC0000000002_20250101_000000000000000";
        let rev2 = "999AC0000000002_20260101_508AC0000000001";
        let target = article("1", &["<Sentence>期間は、三十日とする。</Sentence>"]);
        let clause = article(
            "2",
            &[
                "<Sentence>この場合において、第一条中「二十日」とあるのは「十日」と読み替える。</Sentence>",
            ],
        );
        let p1 = dir.write_revision(rev1, &target);
        let p2 = dir.write_revision(rev2, &(target + &clause));
        let files = BTreeMap::from([("999AC0000000002".to_string(), vec![p1, p2])]);
        let found = origins(&files);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].first_revision_id, rev2);
        assert_eq!(found[0].kind, "clause-new");
        assert_eq!(found[0].revisions, 2);
    }

    #[test]
    fn includes_the_origin_of_read_as_overlap_warnings() {
        let dir = TempDir::new("overlap");
        let rev1 = "999AC0000000001_20250101_000000000000000";
        let rev2 = "999AC0000000001_20260101_508AC0000000001";
        let target = article("1", &["当該変更の登録の日から起算する。"]);
        let earlier = dir.write_revision(rev1, &target);
        let clause = article(
            "2",
            &[
                "この場合において、前条中「変更の登録」とあるのは「指定の変更」と、「登録の日」とあるのは「指定の日」と読み替えるものとする。",
            ],
        );
        let latest = dir.write_revision(rev2, &(target + &clause));
        let files = BTreeMap::from([("999AC0000000001".to_string(), vec![earlier, latest])]);
        let found = origins(&files);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].rule, crate::reading::RULE);
        assert_eq!(found[0].first_revision_id, rev2);
        assert_eq!(found[0].kind, "introduced");
    }

    #[test]
    fn classifies_enacted_and_oldest_origins() {
        let dir = TempDir::new("enacted-oldest");
        let body = article("1", &["<Sentence>期間は、三十日とする。</Sentence>"])
            + &article(
                "2",
                &[
                    "<Sentence>この場合において、第一条中「二十日」とあるのは「十日」と読み替える。</Sentence>",
                ],
            );
        let enacted_rev1 = "999AC0000000003_20250101_000000000000000";
        let enacted_rev2 = "999AC0000000003_20260101_508AC0000000001";
        let oldest_rev1 = "999AC0000000004_20250101_507AC0000000001";
        let oldest_rev2 = "999AC0000000004_20260101_508AC0000000001";
        let files = BTreeMap::from([
            (
                "999AC0000000003".to_string(),
                vec![
                    dir.write_revision(enacted_rev1, &body),
                    dir.write_revision(enacted_rev2, &body),
                ],
            ),
            (
                "999AC0000000004".to_string(),
                vec![
                    dir.write_revision(oldest_rev1, &body),
                    dir.write_revision(oldest_rev2, &body),
                ],
            ),
        ]);
        let found = origins(&files);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].first_revision_id, enacted_rev1);
        assert_eq!(found[0].kind, "enacted");
        assert_eq!(found[1].first_revision_id, oldest_rev1);
        assert_eq!(found[1].kind, "oldest");
    }
}
