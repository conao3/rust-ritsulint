<p align="center">
  <img src="docs/assets/banner.png" alt="ritsulint: a linter for Japanese statutes" width="880">
</p>

<p align="center"><strong>A linter for Japanese statutes, with rules written in Lean 4</strong></p>

<p align="center">
  <a href="https://github.com/conao3/rust-ritsulint/actions/workflows/ci.yml"><img src="https://github.com/conao3/rust-ritsulint/actions/workflows/ci.yml/badge.svg?branch=master" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/conao3/rust-ritsulint" alt="License: Apache-2.0"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-edition%202024-orange" alt="Rust edition 2024"></a>
  <a href="lean/lean-toolchain"><img src="https://img.shields.io/badge/Lean-v4.35.0-blue" alt="Lean v4.35.0"></a>
  <a href="https://github.com/conao3/rust-ritsulint/stargazers"><img src="https://img.shields.io/github/stars/conao3/rust-ritsulint?style=flat" alt="GitHub stars"></a>
</p>

<p align="center">
  <a href="#quick-start">Quick Start</a> |
  <a href="#rules">Rules</a> |
  <a href="#verification">Verification</a> |
  <a href="docs/reference.md">Reference</a> |
  <a href="https://ritsulint.conao3.com/">Live Report</a>
</p>

# ritsulint

Japanese statutes reference their own provisions by position (`第七条第一項`) and by quoting exact wording in read-as clauses (`第七条第一項中「…」とあるのは「…」と読み替える`). When an amendment rewrites a target provision and misses a read-as clause, the quotation goes stale. `ritsulint` parses [e-Gov](https://laws.e-gov.go.jp/) law XML and reports 13 classes of internal inconsistencies using provision-reading rules written in Lean 4 and compiled to Rust via [leanfran](https://github.com/conao3/lean-leanfran).

Warnings reflect the consolidated e-Gov XML text; authoritative legal text is settled by the amending law in the Official Gazette. Browse live corpus results at [ritsulint.conao3.com](https://ritsulint.conao3.com/).

## Quick Start

Install from crates.io (or run via Nix) and lint a single law XML or a bulk e-Gov download:

```sh
cargo install ritsulint
ritsulint law check-law --xml-file path/to/law.xml --output table
```

Or without installing via Nix flakes:

```sh
nix run github:conao3/rust-ritsulint -- law check-law --xml-file path/to/law.xml --output table
nix run github:conao3/rust-ritsulint -- corpus check-corpus --xml-dir path/to/xml --as-of 20261117
```

### Example: Spotting Warnings Introduced by an Amendment

Warning IDs are stable across revisions, so diffing two revisions isolates newly introduced mismatches:

```sh
ritsulint law check-law --xml-file 326CO0000000319_20240401_505AC0000000063.xml | jq -r '.Warnings[].Id' | sort > before
ritsulint law check-law --xml-file 326CO0000000319_20240610_505AC0000000056.xml | jq -r '.Warnings[].Id' | sort > after
comm -13 before after
```

For the Immigration Control Act, this prints the single new warning introduced on 2024-06-10 when article 41 changed `但し` to `ただし` while article 13 paragraph 7 still quoted `但し`.

## Rules

| Rule | Reports |
|---|---|
| `read-as-quote` | Read-as clause quoting words missing from the named provision of the same law |
| `read-as-quote-external` | Read-as clause quoting words missing from another law (`corpus check-corpus` only) |
| `read-as-overlap` | Two read-as clauses on one provision whose quoted spans overlap and change reading by order |
| `relative-ref` | Positional reference (`前条第二項`, `次項`, `前三号`) pointing to a missing paragraph or item |
| `missing-unit` | Reference omitting its unit (`第九十八第二項` instead of `第九十八条第二項`) |
| `numbering` | Duplicate paragraph/item number or skipped item number |
| `toc-range` | Table-of-contents range (`（第三条―第七条）`) omitting an article in its chapter/section |
| `referenced-term` | `前項に規定するX` / `第N項に規定するX` where the named paragraph lacks `X` (5+ chars) |
| `brackets` | Unpaired quotation marks or parentheses within a paragraph |
| `spelling` | Katakana word mixing small and large kana (`インターネット` vs `インターネツト`) in one law |
| `unused-definition` | Term defined via `以下「X」という。` never used elsewhere in the law |
| `near-term` | Rare word one character away from a defined term |
| `definition-scope` | Term scoped with `以下この条において「X」という。` used in another article without definition |

## Verification

- **Lean 4 core compiled to Rust**: Kanji numerals (`parseKansuji`), quote/paren stripping, clause splitting, and read-as semantics (`applyAll`, `applySeq`) are written in Lean 4 (`lean/Ritsulint/`) and compiled to `src/generated/` via `leanfran`.
- **Soundness theorem (`applySeq_eq_applyAll`)**: Proves that for independent read-as clauses, sequential replacement equals simultaneous reading. Across 4,854 multi-clause provisions (as of 2026-11-17), 4,602 are independent and verified against the theorem by `make corpus-check`.
- **Mutation audit**: `make audit` via [leanassay](https://github.com/conao3/lean-leanassay) tests 303 mutants (186 killed, 30 equivalent, 87 untyped, 0 holes, 0 timeouts).
- **Library API**: Use `ritsulint::Law::from_xml` and `ritsulint::check_law` directly from Rust.

## Documentation

- [Reference](docs/reference.md): status and confidence definitions, full CLI flags (`history list-origins`, `--rule`, `--min-confidence`, `--fail-on-warnings`, exit codes), Rust library snippet, static site builds, and release workflow.
- [Formal Verification and Development](docs/verification.md): Lean modules, `applySeq_eq_applyAll`, `Findings.lean` certificates, trusted computing base, and corpus checks.

## Development

```sh
nix develop --command make check
nix develop --command make audit
nix develop --command make corpus-check-reduced
```

## License

Apache-2.0. See [LICENSE](LICENSE).
