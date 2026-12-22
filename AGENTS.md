# AGENTS.md

## Layout

- `lean/Ritsulint/Core.lean`: the rules that read a provision (kanji numerals, read-as clauses, references). `lean/Ritsulint/Api.lean`: the functions Rust calls. `lean/Ritsulint/Test.lean`: kernel-checked statements about `Core` on real provisions.
- `lean/Ritsulint/Properties.lean`: theorems about the functions of `Core` that the crate runs, for every input.
- `lean/Ritsulint/ReadAs.lean`: what the read-as clauses of a paragraph do to a provision (`applyAll`: once from the left, the longest quoted words), replacing clause by clause (`applySeq`), when the two agree (`independent`, `applySeq_eq_applyAll`), and the reading from the right (`rightToLeft`). `Api.readAs` gives all four to Rust. `lean/Ritsulint/Findings.lean`: one certificate (a kernel-checked computation on given lists) for each high-confidence `read-as-quote` warning, written by `make findings` (`src/findings.rs`) and checked by `lake build`.
- `audit/`: a Lake package that runs leanassay on the functions of `Core` (`Audit/Core.lean`) and of `ReadAs.lean` (`Audit/ReadAs.lean`) against the theorems. A function added to `ReadAs.lean` gets an `#assay` line and theorems that kill its broken versions in the same change.
- `src/generated/`: Rust generated from `Ritsulint.Api` by leanfran. Regenerate it with `make generate` and commit it with the Lean change.
- `src/law.rs`: e-Gov law XML to articles, paragraphs, items and the table of contents. `src/main.rs`: the CLI.
- Rules: `src/read_as.rs` (`read-as-quote`), `src/reading.rs` (`read-as-overlap`, and the counts of provisions read under several clauses), `src/external.rs` (`read-as-quote-external`, needs the whole corpus), `src/relative_ref.rs` (`relative-ref`, `missing-unit`), `src/structure.rs` (`numbering`, `toc-range`), `src/text.rs` (`referenced-term`, `brackets`, `spelling`), `src/terms.rs` (`unused-definition`, `near-term`, `definition-scope`). `src/history.rs`: since which revision a warning is given.
- `site/`: the page at https://ritsulint.conao3.com/ that lists the warnings and keeps the state of its controls in the query string (`c`, `rule`, `kind`, `q`) (React 19, react-aria-components, Tailwind CSS v4, built with Vite+ and served as static assets of a Cloudflare Worker). `site/data/warnings.json` is written by `make site-data`.
- `tests/corpus-expected.txt`: `<rule> <law ID>` lines that `make corpus-check` requires a high-confidence warning for. The `read-as-quote` and `relative-ref` lines were confirmed by reading the provisions; the `missing-unit`, `numbering` and `toc-range` lines by reading the list of warnings. `tests/corpus-rejected.txt`: lines that must have no high-confidence warning; each once gave a warning for a clause that names another law, quotes an item number, or stands in a table or a form.

## Lean and Rust

- Lean decides what a paragraph says: which clauses it has, which provisions each names, whether a clause is outside what the linter resolves. Add or change such rules in `Core.lean`, with a statement in `Test.lean` for the provision that motivated the change.
- `external.rs`, `text.rs` and `terms.rs` find their clauses, definitions and words with regular expressions and scans in Rust, and take numerals and `unquote` from Lean.
- Rust does input and output, looks provisions up in a law, compares text and computes the nearest text, the similarity and the warning ID.
- The statements in `Test.lean` are checked by the kernel (`decide`, `decide +kernel`). They are checks on given provisions, not theorems about every input. The theorems about every input are in `Properties.lean`, `ReadAs.lean` and `Api.lean`. Write "theorem" for those, "certificate" for `Findings.lean`, and "check" for `Test.lean`.
- `Properties.lean` proves, for every input: `parseKansuji` and `kansujiOr0` read every number from 1 to 9,999 back from the numeral `toKansuji` writes (`parseKansuji_toKansuji`, `kansujiOr0_toKansuji`); `unquote` keeps a text without `「` as it is and reads a quotation as one `〓` (`unquote_plain`, `unquote_quotation`); `stripParens` keeps a text without `（` as it is and drops a parenthesized remark with its parentheses (`stripParens_plain`, `stripParens_remark`). `toKansuji` is a writer defined in that file from the digits of a number, apart from the reader.
- A theorem counts when it rules out a broken implementation. `audit/Audit/Core.lean` runs `#assay` of [leanassay](https://github.com/conao3/lean-leanassay) on `kansujiStep`, `parseKansuji`, `kansujiOr0`, `unquoteAux`, `unquote`, `stripParensAux` and `stripParens`: it breaks each function in small ways and runs the theorems on the broken versions. `make audit` (`lake -d audit build --wfail`) runs on the developer's machine after a change to a function of `Core` or `ReadAs.lean` or its theorems. Lake treats warnings as errors. The audit fails on holes, on vacuous or non-executable theorems, and when an audited function has no kills. It also warns when a clause kills no mutant and holds on mutants killed by other clauses. For Core, the audit reports 128 mutants, with 83 killed, 11 equivalent, 34 that fail to typecheck, zero holes, zero untested mutants and zero timeouts. A theorem about a function of `Core` goes into `Properties.lean` with an `#assay … using …` line for it.
- `analyze` and `relativeRefs` are outside the audit: no theorem states a property of them, and their outputs are checked on the provisions of `Test.lean`. `src/read_as.rs` compares the quoted words of a clause with a provision in Rust; `src/reading.rs` reads a provision under its clauses with `Api.readAs`.
- `ReadAs.lean` proves, for every list of clauses and every text: replacing clause by clause gives the text read at once when the clauses are independent (`applySeq_eq_applyAll`, and `readAs_inOrder` for the function the crate calls); two clauses exchanging two words are not independent and read differently (`swap_differs`); two clauses whose quoted words run into each other read differently from the left and from the right (`crossing_differs`); the longest quoted words are taken and of equal ones the first written (`pick_longer`, `pick_first`); clauses for separate words are independent (`independent_apart`, `independent_same_words`). `audit/Audit/ReadAs.lean` runs `#assay` on `starts`, `pick`, `segs`, `applyAll`, `applySeq`, `rightToLeft`, `noStart`, `clean`, `step` and `independentRev` with a generator of clauses over three characters. The audit reports 75 mutants, with 54 killed, 21 that fail to typecheck, zero holes, zero untested mutants and zero timeouts.

## Verification

- `nix develop --command make check` runs treefmt, Clippy, `lake -d lean build --wfail`, leankeel and `cargo test`. CI runs this target. leankeel checks `lean/Ritsulint.lean` and `lean/Ritsulint/` with the six deny rules in `leankeel.toml`.
- `nix develop --command make audit` runs the theorem audit with leanassay at `da091b2d76c449ecb2894de1e7f9650c5a2edb0f`. Lake resolves leanassay and Plausible from `audit/lake-manifest.json`.
- `nix develop --command make check-generated`: regenerates `src/generated/` and fails on a difference.
- `nix build`: the package `nix run` starts.
- `nix develop --command make corpus-check CORPUS=<dir> AS_OF=<YYYYMMDD>`: the full corpus. Run it after changing `Core.lean` or `read_as.rs`. The corpus is the unpacked e-Gov bulk download and is not in the repository.

- `nix develop --command make site-check`: format, lint, type check, unit tests and build of `site/`.
- `nix develop --command make site-data CORPUS=<dir> AS_OF=<YYYYMMDD>` and `nix develop --command make site-origins REVISIONS=<dir> AS_OF=<YYYYMMDD>`: refresh `site/data/warnings.json` and `site/data/origins.json`. Publish from `master` with `gh workflow run deploy.yml -R conao3/rust-ritsulint --ref master` (updates the `deploy` branch for Cloudflare Workers Builds), or directly from a local checkout with `nix develop --command make site-deploy`.

## Conventions

- A rule gives no warning when it cannot tell which provision a clause names. Count the clause in `External` or `Unsupported`.
- The warning ID excludes the revision ID and positions in the text, so that outputs for two revisions can be compared by ID.
- Messages and documents call a warning a mismatch in the e-Gov data. Whether the law itself is wrong is settled by the amending law in the official gazette.
- The CLI follows the AWS CLI form: `<command> <subcommand> --parameter value`, no positional arguments, PascalCase keys in JSON.
- Commit messages, comments, test names and documents are in English.
