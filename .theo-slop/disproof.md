# Independent disproof at d9f2f126e4d96167870c957cf88ec5f3b85d0ee7

Three survived, three disproved, zero vetoed.

## D1 Revision selection (disproved)

src/main.rs:193-216,317-343,817-864

History needs sorted paths for every eligible revision. Both corpus commands retain only the maximum full name per law, including the same-day amendment tie break. They already share parse_revision_name. The tests cover both selections, invalid dates and the cutoff. Extracting traversal adds error propagation and ownership choices without removing a scan from any invocation. No defect or measured gain.

## D2 Unreadable inputs (disproved)

src/main.rs:638-767,902-939 and tests/cli.rs:114-221

The first-error fallback repeats, but only one branch executes. History, certificates and reports have distinct output paths. Check-law also reaches the report guard. Empty inputs fail before output, while partial reads still emit results and exit 254 ahead of fail-on-warnings. Unit and CLI tests exercise empty and partial inputs. Extracting this short guard is cosmetic.

## D3 Repeated XML fixture builder (survived)

src/external.rs:325, src/history.rs:325, src/read_as.rs:790, src/relative_ref.rs:287

Four identical private test functions duplicate the entire numbered paragraph loop and XML template. Callers pass both raw text and embedded Sentence markup, which all four interpolate verbatim with one-based numbering. Keep one private cfg(test) implementation within the library crate. Preserve all inputs, assertions, the distinct single-sentence builder in reading.rs and empty-article fixtures. This removes three full copies with no public export or runtime speed claim.

## D4 Statute wrappers (disproved)

src/read_as.rs:783, src/reading.rs:230, src/relative_ref.rs:280

Both private law helpers wrap a body and parse the same statute revision. The reading tests supply their own nested Sentence fixture and run both checks. The relative reference tests require a different ordinance identity. Moving two short setup expressions into shared support saves no parsing and ties separate test modules to one identity for little benefit.

## D5 Repeated metadata rendering (survived)

site/tools/tools.test.ts:63-68 and site/tools/seo.ts:56,175-end

The test checks membership, not repeated rendering. Like prerender.tsx, render each document once. The renderers read stable page and law data and findings uses nonmutating sorting. With Node import hooks for extensionless TypeScript and JSON, I compared fresh renders with cached strings for all 109 pages. Every pair matched and both URL checks passed per page. Keep all 218 checks while reducing 218 document renders to two. No sleep or timeout is involved.

## D6 Warning lookup by law (survived)

site/tools/laws.ts:36-40, site/scripts/laws.ts:111,147-163 and site/tools/select.ts:96-end

Group once per consumer by exact LawId in input order. Keep selectLaws and the facts gate. pages.tsx uses full counts, so retain low-confidence rows on the page and in readLaw. Only the kept pass excludes low confidence before shownWarnings. Preserve stable tie order, the 12-row limit, explanation checks and exported types. Map buckets cost extra references for unselected laws. Both isolated workloads passed the threshold.

## Independent timings

D6 on Node 24.22.3 with 1,828 checked-in warnings. Six warmup pairs then 20 measured pairs alternating AB and BA using performance.now. A used the original filters. B included Map.groupBy construction and lookups. Deep equality passed on every ordered result. For 108 laws with facts, median times were 1.787 vs 0.480 ms, median paired ratio 3.86x, minimum 1.76x. For all 116 selected IDs, both generator passes including shownWarnings took 3.480 vs 0.121 ms, median paired ratio 27.79x, minimum 9.04x. Selection, rendering, network, XML processing and file I/O were excluded. These ratios apply only to lookup workloads.

## Scope and CI

The ci-wins.md cache lead is outside the six audit IDs. ci.yml runs nix build and Makefile builds a separate release target for the reduced corpus. A warm local rebuild omits hosted cache transfer costs. Reject the trial as unverified. No workflow or actions lock change.

No public Rust symbols, hidden CLI modules, site exports, source, tests or workflows changed. No finding targets a timeout or cancellation victim. Preserve all intentional child delays. Verification used source and caller inspection plus focused Node checks, without rerunning the full suites.
