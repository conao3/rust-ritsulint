use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Serialize;

use crate::check;
use crate::law::Law;
use crate::read_as::{self, Clause, ClauseResult, Rule, Warning};

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum OriginKind {
    Oldest,
    Enacted,
    TargetChanged,
    Renumbered,
    ClauseNew,
    WasUnchecked,
    Introduced,
}

/// Since which revision a warning of the latest revision has been given, and what the revision
/// before that had in its place.
#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Origin {
    pub id: String,
    pub rule: Rule,
    pub law_id: String,
    pub first_revision_id: String,
    /// `oldest`: given since the oldest revision read. `enacted`: the oldest revision is the law
    /// as enacted. `target-changed`: the revision before had the same read-as clause, resolved
    /// to the same provisions, with the quoted words there. `renumbered`: the same clause
    /// matched other provisions. `clause-new`: the revision before lacked the clause.
    /// `was-unchecked`: the revision before had the clause outside what the rule resolves.
    /// `introduced`: a warning of another rule that the revision before lacked.
    pub kind: OriginKind,
    pub revisions: usize,
}

struct Revision {
    id: String,
    warnings: Vec<Warning>,
    clauses: Vec<Clause>,
}

enum Slot {
    Unread,
    Empty,
    Unreadable(String),
    Counted,
    Checked(Revision),
}

impl Slot {
    fn revision(&self) -> Option<&Revision> {
        match self {
            Slot::Checked(rev) => Some(rev),
            _ => None,
        }
    }
}

fn ensure_checked(
    idx: usize,
    paths: &[PathBuf],
    slots: &mut [Slot],
    readable_files: &mut u64,
    eval: &mut impl FnMut(&Law) -> check::LocalFindings,
) -> bool {
    let was_unread = matches!(slots[idx], Slot::Unread);
    if matches!(slots[idx], Slot::Unread | Slot::Counted) {
        match Law::from_file(&paths[idx]) {
            Err(e) => slots[idx] = Slot::Unreadable(e.to_string()),
            Ok(law) => {
                if was_unread {
                    *readable_files += 1;
                }
                if law.articles.is_empty() {
                    slots[idx] = Slot::Empty;
                } else {
                    let findings = eval(&law);
                    slots[idx] = Slot::Checked(Revision {
                        id: law.revision_id,
                        warnings: findings.warnings,
                        clauses: findings.clauses,
                    });
                }
            }
        }
    }
    matches!(slots[idx], Slot::Checked(_))
}

fn ensure_counted(idx: usize, paths: &[PathBuf], slots: &mut [Slot], readable_files: &mut u64) {
    if matches!(slots[idx], Slot::Unread) {
        match Law::from_file(&paths[idx]) {
            Err(e) => slots[idx] = Slot::Unreadable(e.to_string()),
            Ok(law) => {
                *readable_files += 1;
                slots[idx] = if law.articles.is_empty() {
                    Slot::Empty
                } else {
                    Slot::Counted
                };
            }
        }
    }
}

fn collect_unreadable(slots: &[Slot], out: &mut Vec<String>) {
    for slot in slots {
        if let Slot::Unreadable(msg) = slot {
            out.push(msg.clone());
        }
    }
}

fn same_clause(w: &Warning, quoted: &str, replacement: &str) -> bool {
    w.quoted == quoted && w.replacement == replacement
}

fn before_index(previous: &Revision, current: &Warning) -> Option<usize> {
    if let Some(i) = previous.warnings.iter().position(|w| w.id == current.id) {
        return Some(i);
    }
    if current.rule != read_as::RULE {
        return None;
    }
    let candidates: Vec<(usize, &Warning)> = previous
        .warnings
        .iter()
        .enumerate()
        .filter(|(_, w)| {
            w.rule == current.rule && same_clause(w, &current.quoted, &current.replacement)
        })
        .collect();
    candidates
        .iter()
        .find(|(_, w)| w.source == current.source && w.scope == current.scope)
        .or_else(|| candidates.iter().find(|(_, w)| w.source == current.source))
        .or_else(|| candidates.first())
        .map(|(i, _)| *i)
}

fn kind(previous: &Revision, first: &Warning) -> OriginKind {
    if first.rule != read_as::RULE {
        return OriginKind::Introduced;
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
        None => OriginKind::ClauseNew,
        Some(c) if c.result == ClauseResult::Present => {
            if c.targets == first.targets && c.source == first.source {
                OriginKind::TargetChanged
            } else {
                OriginKind::Renumbered
            }
        }
        Some(_) => OriginKind::WasUnchecked,
    }
}

fn origins_with(
    files: &BTreeMap<String, Vec<PathBuf>>,
    mut eval: impl FnMut(&Law) -> check::LocalFindings,
) -> (u64, Vec<String>, Vec<Origin>) {
    let mut readable_files = 0u64;
    let mut unreadable = Vec::new();
    let mut out = Vec::new();
    for (law_id, paths) in files {
        let mut slots: Vec<Slot> = (0..paths.len()).map(|_| Slot::Unread).collect();
        let mut latest_idx = None;
        for idx in (0..paths.len()).rev() {
            if ensure_checked(idx, paths, &mut slots, &mut readable_files, &mut eval) {
                latest_idx = Some(idx);
                break;
            }
        }
        let Some(latest_idx) = latest_idx else {
            collect_unreadable(&slots, &mut unreadable);
            continue;
        };
        let warning_count = slots[latest_idx].revision().map_or(0, |r| r.warnings.len());
        if warning_count == 0 {
            for idx in 0..latest_idx {
                ensure_counted(idx, paths, &mut slots, &mut readable_files);
            }
            collect_unreadable(&slots, &mut unreadable);
            continue;
        }
        let mut pending = Vec::with_capacity(warning_count);
        for w_idx in 0..warning_count {
            let mut cur_slot = latest_idx;
            let mut cur_w_idx = w_idx;
            let mut prev_slot = None;
            while cur_slot > 0 {
                let mut found_prev = None;
                for cand in (0..cur_slot).rev() {
                    if ensure_checked(cand, paths, &mut slots, &mut readable_files, &mut eval) {
                        found_prev = Some(cand);
                        break;
                    }
                }
                let Some(cand) = found_prev else {
                    prev_slot = None;
                    break;
                };
                let matched = {
                    let prev_rev = slots[cand].revision().expect("checked slot has revision");
                    let cur_rev = slots[cur_slot]
                        .revision()
                        .expect("checked slot has revision");
                    before_index(prev_rev, &cur_rev.warnings[cur_w_idx])
                };
                match matched {
                    Some(next_w_idx) => {
                        cur_slot = cand;
                        cur_w_idx = next_w_idx;
                    }
                    None => {
                        prev_slot = Some(cand);
                        break;
                    }
                }
            }
            let latest_rev = slots[latest_idx]
                .revision()
                .expect("latest slot has revision");
            let first_rev = slots[cur_slot]
                .revision()
                .expect("origin slot has revision");
            let warning = &latest_rev.warnings[w_idx];
            let first_warning = &first_rev.warnings[cur_w_idx];
            let origin_kind = match prev_slot {
                Some(prev) => {
                    let prev_rev = slots[prev].revision().expect("previous slot has revision");
                    kind(prev_rev, first_warning)
                }
                None if first_rev.id.ends_with("_000000000000000") => OriginKind::Enacted,
                None => OriginKind::Oldest,
            };
            pending.push((
                warning.id.clone(),
                warning.rule,
                first_rev.id.clone(),
                origin_kind,
            ));
        }
        for idx in 0..latest_idx {
            ensure_counted(idx, paths, &mut slots, &mut readable_files);
        }
        collect_unreadable(&slots, &mut unreadable);
        let total_revisions = slots
            .iter()
            .filter(|s| matches!(s, Slot::Checked(_) | Slot::Counted))
            .count();
        for (id, rule, first_revision_id, kind) in pending {
            out.push(Origin {
                id,
                rule,
                law_id: law_id.clone(),
                first_revision_id,
                kind,
                revisions: total_revisions,
            });
        }
    }
    (readable_files, unreadable, out)
}

/// For every law in `files` (revision files grouped by law, oldest first), returns the number of
/// readable XML files, unreadable error messages, and the origin of each warning of its latest
/// revision. The rules that need the whole corpus are not run.
pub fn origins(files: &BTreeMap<String, Vec<PathBuf>>) -> (u64, Vec<String>, Vec<Origin>) {
    origins_with(files, check::law)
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
        let found = origins(&files).2;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].rule, read_as::RULE);
        assert_eq!(found[0].first_revision_id, rev2);
        assert_eq!(found[0].kind, OriginKind::TargetChanged);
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
        let found = origins(&files).2;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].first_revision_id, rev2);
        assert_eq!(found[0].kind, OriginKind::ClauseNew);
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
        let found = origins(&files).2;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].rule, crate::reading::RULE);
        assert_eq!(found[0].first_revision_id, rev2);
        assert_eq!(found[0].kind, OriginKind::Introduced);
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
        let found = origins(&files).2;
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].first_revision_id, enacted_rev1);
        assert_eq!(found[0].kind, OriginKind::Enacted);
        assert_eq!(found[1].first_revision_id, oldest_rev1);
        assert_eq!(found[1].kind, OriginKind::Oldest);
    }

    #[test]
    fn skips_older_rule_checks_when_latest_has_no_warnings() {
        let dir = TempDir::new("lazy-clean");
        let clean = article("1", &["<Sentence>期間は、三十日とする。</Sentence>"]);
        let stale_clause = article(
            "2",
            &[
                "<Sentence>この場合において、第一条中「二十日」とあるのは「十日」と読み替える。</Sentence>",
            ],
        );
        let paths = vec![
            dir.write_revision(
                "999AC0000000005_20220101_000000000000000",
                &(clean.clone() + &stale_clause),
            ),
            dir.write_revision(
                "999AC0000000005_20230101_505AC0000000001",
                &(clean.clone() + &stale_clause),
            ),
            dir.write_revision("999AC0000000005_20240101_506AC0000000001", &clean),
        ];
        let files = BTreeMap::from([("999AC0000000005".to_string(), paths)]);
        let mut calls = 0usize;
        let (readable, unreadable, found) = origins_with(&files, |law| {
            calls += 1;
            check::law(law)
        });
        assert_eq!(calls, 1);
        assert_eq!(readable, 3);
        assert!(unreadable.is_empty());
        assert!(found.is_empty());
    }

    #[test]
    fn stops_checking_older_revisions_once_origin_is_determined() {
        let dir = TempDir::new("lazy-cutoff");
        let ok_body = article("1", &["<Sentence>期間は、二十日とする。</Sentence>"])
            + &article(
                "2",
                &[
                    "<Sentence>この場合において、第一条中「二十日」とあるのは「十日」と読み替える。</Sentence>",
                ],
            );
        let broken_body = article("1", &["<Sentence>期間は、三十日とする。</Sentence>"])
            + &article(
                "2",
                &[
                    "<Sentence>この場合において、第一条中「二十日」とあるのは「十日」と読み替える。</Sentence>",
                ],
            );
        let rev4 = "999AC0000000006_20250101_507AC0000000001";
        let paths = vec![
            dir.write_revision("999AC0000000006_20220101_000000000000000", &ok_body),
            dir.write_revision("999AC0000000006_20230101_505AC0000000001", &ok_body),
            dir.write_revision("999AC0000000006_20240101_506AC0000000001", &ok_body),
            dir.write_revision(rev4, &broken_body),
            dir.write_revision("999AC0000000006_20260101_508AC0000000001", &broken_body),
        ];
        let files = BTreeMap::from([("999AC0000000006".to_string(), paths)]);
        let mut calls = 0usize;
        let (readable, unreadable, found) = origins_with(&files, |law| {
            calls += 1;
            check::law(law)
        });
        assert_eq!(calls, 3);
        assert_eq!(readable, 5);
        assert!(unreadable.is_empty());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].first_revision_id, rev4);
        assert_eq!(found[0].kind, OriginKind::TargetChanged);
        assert_eq!(found[0].revisions, 5);
    }
}
