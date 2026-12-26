# Stage 1 audit

Stage 1 audit only. Full-file automated scans cover Rust including generated code, Lean including certificates and assay modules, site sources, scripts, tests, fixtures, build files and workflows. All 139 archived XML members are included in the reduced corpus check. Findings require independent Stage 2 review.

The Rust and site suites each passed ten runs. The reduced corpus produced 314 warnings and passed the expected, rejected, ID uniqueness and independent reading checks. See `baseline.json` for timings and `api-surface.before.txt` for Rust declarations and CLI help.

## Duplicated work

### D1  src/main.rs:193-216,317-343

Both revision selectors enumerate directories, parse names, apply the date cutoff and build XML paths. Share the eligible revision iterator. Keep latest-only selection streaming and preserve the full-name tie break for same-day revisions.

### D2  src/main.rs:646-653,687-694,740-748

Three command paths choose the first read error or the same empty-directory fallback when no law is readable. Share the zero-readable check. Preserve partial output and exit 254 when some files are readable.

### D3  src/external.rs:325, src/history.rs:325, src/read_as.rs:790, src/relative_ref.rs:287

Four identical article helpers build numbered XML paragraphs. Share the test-only article builder. Keep the distinct one-sentence and empty-article helpers.

### D4  src/read_as.rs:783, src/reading.rs:230

Both law helpers wrap the same XML body with the same title, revision ID and parse assertion. Use one test-only fixture helper for this statute. Retain the ordinance identity used by relative_ref.

### D5  site/tools/tools.test.ts:64-66

The sitemap and llms.txt generators each render the entire site on every iteration of the page membership test. Render each document once before the loop and retain both assertions for every page.

### D6  site/tools/laws.ts:36-40, site/scripts/laws.ts:111,160

The tools page and data generator repeatedly filter all warnings by law ID. Group by LawId once per consumer. Preserve input order, confidence filtering and the display limit. See 10wh.md.

## Negative checks

No confirmed findings for tests that cannot fail, redundant wrappers, comments merely repeating code, dead legacy paths, fixed sleeps, confirmed correctness bugs. Generated dead-code allowances alone do not establish reachability. The former-label query parser has a compatibility test. No victim-process delays are flagged. Lean kernel and mutation checks require Lake, unavailable in this VM.
