# Formal Verification and Development

## How it's built

The rules that read a provision are written in Lean 4 (`lean/Ritsulint/Core.lean`): kanji numerals, splitting a paragraph into read-as clauses, and resolving the words before `中` to provisions. `lean/Ritsulint/Test.lean` states what these functions return on provisions as they are written, and the Lean kernel checks each statement when the package is built. [leanfran](https://github.com/conao3/lean-leanfran) compiles the Lean code to the Rust module in `src/generated/`.

`lean/Ritsulint/Properties.lean` proves properties of the compiled functions for every input: `parseKansuji` reads every number from 1 to 9,999 back from its kanji numeral, `unquote` keeps a text without quotations as it is and reads a quotation as one `〓`, and `stripParens` keeps a text without parentheses as it is and drops a parenthesized remark. A text read as a number gives one from 1 to 9,999, and a unit after the same or a smaller unit (`十十`, `十百`) is not read as a number. Every reference that `relativeRefs` gives is a stretch of the text. A clause `…中「A」とあるのは「B」` is read with `A` and `B` as written. `audit/` runs [leanassay](https://github.com/conao3/lean-leanassay) on these functions: it breaks each one in small ways, and `make audit` fails when a broken version satisfies every theorem about it.

Rust reads the XML, looks up the provisions, compares the text and prints the report.

## What is proved

`lean/Ritsulint/ReadAs.lean` defines what the read-as clauses of a paragraph do to the provision they name. `src/reading.rs` runs that definition on every provision read under two or more clauses, for the counts below and the `read-as-overlap` warnings. The theorem doesn't say that a warning is right: it supports the definition, and tells for which provisions replacing clause by clause is enough. `read-as-quote` and the other rules are decided in Rust.

**The reading.** `applyAll cs text` goes through the text once from the left. At each place it takes the clause whose quoted words stand there, the longest when several do, writes its replacement and goes on after the quoted words. What a clause wrote is not read again. The statutes need the clauses to be read at once: 公職選挙法第三十四条の二第四項 reads `長の任期満了による選挙` as `議会の議員の任期満了による一般選挙` and the latter as the former in one sentence. No official source for "from the left" and "the longest" was found. Where that choice changes the text, the linter gives a `read-as-overlap` warning.

**The theorem.** `applySeq cs text` replaces clause by clause in the order written, which is what a reader or a program does without the definition above. `independent cs text` holds when no clause meets the places of the clauses written before it or finds its quoted words in what they wrote; it is decided on the reading at once only.

```lean
theorem applySeq_eq_applyAll (cs : List (Clause α)) (t : List α)
    (h : independent cs t = true) : applySeq cs t = applyAll cs t
```

It holds for all clauses and all texts. `swap_differs` proves that two clauses exchanging two words are not independent and read differently one after another, and `crossing_differs` that two clauses whose quoted words run into each other read differently from the left and from the right. `readAs_inOrder` in `Api.lean` is the theorem for the function the Rust crate calls.

**On the laws.** Of the provisions read under two or more clauses of one paragraph (4,854 as of 2026-11-17), 4,602 are independent, so replacing clause by clause gives the text read at once. In 219 the two readings differ, and 12 get a `read-as-overlap` warning. `make corpus-check` requires that no independent provision reads differently, which checks the generated Rust against the theorem on every law.

**The audit.** `make audit` uses leanassay to test the theorems against changes to `starts`, `pick`, `segs`, `applyAll`, `applySeq`, `rightToLeft`, `noStart`, `clean`, `step` and `independentRev`. The theorems refute all 54 read-as mutants that typecheck. The full audit reports 303 mutants, with 186 killed, 30 equivalent, 87 that fail to typecheck, zero holes, zero untested mutants and zero timeouts. [Pinned leanassay revision](https://github.com/conao3/lean-leanassay/tree/da091b2d76c449ecb2894de1e7f9650c5a2edb0f)

**Certificates.** `lean/Ritsulint/Findings.lean` has one kernel-checked computation for each high-confidence `read-as-quote` warning whose quoted words are absent from a provision the law has (36 for 35 warnings): the clause, applied to the text the linter took for the provision, leaves it as it is. A certificate is about the lists written in it. Which law and provision they come from is in its comment. `make findings CORPUS=path/to/xml AS_OF=20261117` writes the file.

**Outside the proofs.** These are trusted, not proved:

- the e-Gov data, which is the consolidated text and not the Official Gazette;
- reading the XML into articles and paragraphs (`src/law.rs`);
- splitting a paragraph into clauses and resolving the words before `中` to a provision (`Core.lean`, checked on given provisions in `Test.lean`);
- that a provision is one text: clauses for an item or a proviso are read on the whole paragraph, and provisions where the same words are read as two things (51) are left out;
- whether the quoted words of a clause stand in a provision (`read-as-quote`), which `src/read_as.rs` decides by comparing strings, whether two clauses run into each other across left and right readings (`read-as-overlap`), which `src/reading.rs` decides from `Api.readAs`, and the remaining 11 rules, which are scans in Rust;
- leanfran, which compiles the Lean definitions to Rust;
- the confidence of a warning, which is a heuristic.

## Development

```sh
nix develop --command make check
nix develop --command make audit
nix develop --command make check-generated
nix build
nix develop --command make corpus-check-reduced
nix develop --command make corpus-check CORPUS=path/to/xml AS_OF=20261117
```

`make check` builds the Lean package with warnings treated as errors. It then runs leankeel on `lean/Ritsulint.lean` and `lean/Ritsulint/`. The rules in `leankeel.toml` deny `sorry`, custom axioms, dependencies on nonstandard axioms, `unsafe` declarations, `@[extern]` and `@[implemented_by]`. CI runs the same check. [leankeel](https://github.com/conao3/rust-leankeel)

`make check` runs `fmt-check`, `lint` and `test`, and `test` runs `lean-build`, `leankeel` and `cargo-test`. Each is a target of its own.

`make corpus-check` runs the linter over a local copy of the bulk download and requires a high-confidence warning for every rule and law listed in `tests/corpus-expected.txt`, and that no provision with independent read-as clauses reads differently one after another and at once. `make corpus-check-reduced` runs the same over the laws of the two lists, which `tests/corpus/laws.tar.xz` holds as of 2026-11-17 ([source and license](../tests/corpus/README.md)). CI runs it.
