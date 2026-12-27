# Reference

## Rules

| Rule | Reports |
|---|---|
| `read-as-quote` | A read-as clause whose quoted words are missing from the provision of the same law the clause names |
| `read-as-quote-external` | A read-as clause whose quoted words are missing from the provision of another law the clause names (`corpus check-corpus` only) |
| `read-as-overlap` | Two read-as clauses for one provision whose quoted words run into each other there, so that the text read depends on which is taken first |
| `relative-ref` | A reference by position (`前条第二項`, `次項`, `前三号`) to a paragraph or an item the law doesn't have |
| `missing-unit` | A reference that lacks its unit (`第九十八第二項` for `第九十八条第二項`) |
| `numbering` | A paragraph or item number that occurs twice in its article or paragraph, or an item number that skips one |
| `toc-range` | A range of the table of contents (`（第三条―第七条）`) that leaves out an article of the chapter or section it stands for |
| `referenced-term` | `前項に規定するX` or `第N項に規定するX` where the paragraph named has no `X` (for `X` of 5 characters or more) |
| `brackets` | Quotation marks or parentheses that don't pair within a paragraph |
| `spelling` | A katakana word written with both a small and a large kana (`インターネット`, `インターネツト`) in one law |
| `unused-definition` | A term defined with `以下「X」という。` that the law writes nowhere else |
| `near-term` | A rare word one character away from a defined term |
| `definition-scope` | A term defined with `以下この条において「X」という。` and written in another article that doesn't define it |

For the 2 read-as rules, `Status` tells how the quotation fails:

| Status | Meaning |
|---|---|
| `absent` | The article exists and doesn't contain the quoted words |
| `other-paragraph` | The quoted words are in another paragraph of the article |
| `no-paragraph` | The article has no paragraph with that number |
| `no-article` | The law has no article with that number |

For `read-as-overlap`, `Status` is `direction`, `Quoted` the stretch of the provision where the quoted words of two clauses run into each other, `Replacement` the two clauses, `Context` the text read from the left and `Actual` the text read from the right.

For the other rules `Status` is `no-paragraph` or `no-item` (`relative-ref`), `missing-unit`, `duplicate-paragraph`, `duplicate-item` or `item-gap` (`numbering`), and `toc-range` or `toc-malformed` (a range written without `第`). `Quoted` is the reference or the number, `Context` the words around it, and `Actual` what the law has there.

`referenced-term`, `brackets`, `spelling` and `unused-definition` are `medium`: a paragraph may refer to a term by other words, a law writes the title of another law in the spelling of that law, and a definition may be used only in a form the XML holds as an image. `near-term` and `definition-scope` are `low`: most of what they report is another term of the law or an ordinary word. `brackets` and `referenced-term` don't read a paragraph that has a read-as clause, since a quotation may hold half of a pair.

`read-as-overlap` is `medium`. It's given when reading the provision from the left and from the right give different texts (`変更の登録` and `登録の日` over `変更の登録の日`).

`read-as-quote-external` names the other law by the title, the law number in parentheses or an abbreviation the law defines with a law number (`（昭和二十二年法律第五十号。以下「法」という。）`) written right before the article, and follows `同法` and `同条` after such a clause. A clause that reaches the other law through the words earlier in the sentence isn't looked up. Its confidence is `low` when the title of the law marks a transitional or special-measures law, which quotes the other law as it was, and `medium` otherwise.

`relative-ref` doesn't read a paragraph that has a read-as clause, a reference inside a quotation, a table, or a reference right after `準用する`. `前項` in the first paragraph and `前号` in the first item are `low`: they're usually sentences of a table or a form, or words copied from another provision.

For `read-as-quote`, `Confidence` tells how sure the linter is of the provision the clause names:

- `high`: the clause names the article by number (`第七条第一項中`) and the law has that article.
- `medium`: the clause names the provision relative to another (`同項中`, `前条中`) or takes it over from the clause before it, where a wrong resolution of the earlier reference carries over; or the law has no article with the number, which usually means the clause refers to another law.
- `low`: words naming another law stand before the reference and the nearest text of the target is unlike the quotation; or the text before the clause names the same article number as an article of another law (`犯罪捜査規範第十六条から第十九条までの規定を準用する。この場合において、第十六条中…`), which also lowers the clauses after it in the paragraph; or several clauses of one paragraph name articles the law doesn't have. Such clauses usually refer to another law.

A clause that names a provision of another law, a provision that another read-as has already changed (`…において読み替えて準用する第…条中`), a range (`第…条から第…条まで`) or `これらの規定` is counted in `External` or `Unsupported` and gives no warning. A paragraph that gives its read-as as a table (`読み替えられる字句`, `…欄に掲げる字句`) is counted in `TableParagraphs` and skipped. Supplementary provisions aren't read.

## Usage

```sh
nix run github:conao3/rust-ritsulint -- law check-law --xml-file path/to/law.xml
nix run github:conao3/rust-ritsulint -- corpus check-corpus --xml-dir path/to/xml --as-of 20261117
nix run github:conao3/rust-ritsulint -- history list-origins --xml-dir path/to/revisions --as-of 20261117
```

`history list-origins` reads every revision of the laws in a directory (the e-Gov API serves each as `/api/2/law_file/xml/<revision id>`; the list is `/api/2/law_revisions/<law id>`) and prints, for each warning of the latest revision, the revision it is given since. `Kind` is `target-changed` when the revision before had the same read-as clause with its quoted words present in the same provisions, `clause-new` when it lacked the clause, `renumbered`, `was-unchecked`, `introduced` for the other rules, and `oldest` or `enacted` when the warning is given since the oldest revision.

```sh
ritsulint law check-law --xml-file law.xml --output table
```

The rules read the main provisions. A law whose main provisions are paragraphs without articles is counted in `LawsWithoutArticles` and read as one article with an empty number (`"Article": ""`). Supplementary provisions and appended tables aren't read.

`corpus check-corpus` reads the directory the e-Gov [bulk download](https://laws.e-gov.go.jp/bulkdownload/) unpacks (`<law id>_<enforcement date>_<amendment id>/<same name>.xml`) and checks, of each law, the latest revision enforced on or before `--as-of`.

- `law check-law` and `corpus check-corpus` take `--output json|text|table` (default `json`). Keys are in PascalCase.
  - `text` has one line per warning with the columns ID, rule, status, law ID, source, scope or context, quoted words, nearest text or actual, and confidence, separated by tabs. `table` is a Markdown table with the same columns, and the title of the law. The sixth column is `Scope` and the eighth `Nearest` for the 2 read-as rules on quoted words, and `Context` and `Actual` for the other 11 rules.
  - Both write one line with the number of warnings by confidence to stderr.
  - `corpus check-corpus --output site-json` writes the data file of the site.
- On `law check-law` and `corpus check-corpus`, repeat `--rule RULE` to report only the listed rules, or use `--min-confidence low|medium|high` to report warnings at or above that confidence. The filters can be combined.
- The filters affect `Warnings`, totals by rule (`Rules`), and `--fail-on-warnings`. They do not change which checks run, their diagnostic counts, debug clauses, or warning IDs.
- `--fail-on-warnings` makes the exit code 1 when there is a warning in the report.
- `--debug`, on the same 2 commands, adds `Clauses` to the JSON: every read-as clause with its source, the words before 中, the resolved provisions, the quoted words, the replacement and the result (`present`, `absent`, `other-paragraph`, `no-paragraph`, `no-article`, `external`, `unsupported`).
- Exit codes: 0 success, 1 warnings found with `--fail-on-warnings`, 252 wrong command line, 254 unreadable input. A command that reads a directory gives 254 when any XML in it is unreadable, after it writes the report on the others. `Unreadable` lists the files in the output of `corpus check-corpus` and `history list-origins`.

Each warning has an `Id` computed from the rule, the law, the paragraph it stands in, the words before `中` (the `Status` for rules other than the read-as ones), the provisions it resolves to, the quoted words and the number of warnings before it in the law that agree in all of these. The revision isn't part of it, so the warnings an amendment introduced are the IDs present in the output for the later revision and absent from the earlier one. The e-Gov API serves the XML of each revision (`https://laws.e-gov.go.jp/api/2/law_file/xml/<revision id>`); the bulk download holds the current and the not yet enforced revisions only.

```sh
ritsulint law check-law --xml-file 326CO0000000319_20240401_505AC0000000063.xml | jq -r '.Warnings[].Id' | sort > before
ritsulint law check-law --xml-file 326CO0000000319_20240610_505AC0000000056.xml | jq -r '.Warnings[].Id' | sort > after
comm -13 before after
```

For the Immigration Control Act this prints 1 ID: the amendment enforced on 2024-06-10 rewrote `但し` in article 41 as `ただし` and left the quotation in article 13 paragraph 7 as it was.

The law ID and the revision ID come from the file name. For a file with another name, give them:

```sh
ritsulint law check-law --xml-file law.xml --law-id 326CO0000000319
ritsulint law check-law --xml-file law.xml --revision-id 326CO0000000319_20240610_505AC0000000056
```

The warning IDs are then those of `corpus check-corpus` and of the site. Without either option, `law check-law` warns on stderr when the file name does not start with a law ID.

### Library

The crate is also a library. `Law::from_xml` reads a law, `check_law` runs every rule that needs one law only, and `CHECKS` lists the checks with the rules of each.

```rust
let law = ritsulint::Law::from_xml(&xml, "326CO0000000319_20240610_505AC0000000056")?;
for warning in ritsulint::check_law(&law).warnings {
    println!("{} {}", warning.id, warning.rule);
}
```

## Site

`site/` is the page at <https://ritsulint.conao3.com/> that lists the warnings for the laws in force on a date. It is a static page (React, react-aria-components, Tailwind CSS) served as the assets of a Cloudflare Worker.

```sh
nix develop --command make site-data CORPUS=path/to/xml AS_OF=20261117
nix develop --command make site-origins REVISIONS=path/to/revisions AS_OF=20261117
nix develop --command make site-check
gh workflow run deploy.yml -R conao3/rust-ritsulint --ref master
```

`make site-data` writes `site/data/warnings.json`, with the crate version and a digest of `src/` in `Generator`, and `make site-origins` writes `site/data/origins.json`. `make site-data-check`, which `make site-check` includes, requires that the data files agree with each other, and warns when `src/` has changed since `warnings.json` was written. Dispatching `deploy.yml` checks `site/` on `master` and updates the `deploy` branch that Cloudflare Workers Builds serves. For a direct local deploy, run `nix develop --command make site-deploy` with `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID`.

### Tools site

`site/tools/` is a second build of the same data for `https://s.conao3.com/tools/ritsulint/`. It adds a static page for each law with a confirmed mismatch, and for the major laws whose warnings their own text does not explain. A page quotes the provisions of the revision that was checked and links to it on e-Gov.

```sh
nix develop --command make site-laws
nix develop --command bash -c 'cd site && pnpm run build:tools'
```

`make site-laws` writes `site/data/laws.json` from the e-Gov API as of the date of `warnings.json`; run it after `make site-data`. The build reads only committed files. `pnpm run build:tools` writes `site/dist-tools/` and checks every page of it. `make site-check` includes it.

`site/wrangler.tools.jsonc` defines a Worker with static assets only, on the routes below `/tools/ritsulint`. The Worker for the rest of `s.conao3.com` is built and deployed from another repository. The manual `Deploy tools site` workflow runs the checks and pushes `master` to the `deploy-tools` branch, which Workers Builds must watch with these settings:

| Setting | Value |
| --- | --- |
| Worker name | `ritsulint-tools` |
| Production branch | `deploy-tools` (no preview builds) |
| Root directory | `/site` |
| Build command | `pnpm run build:tools` |
| Deploy command | `npx wrangler deploy -c wrangler.tools.jsonc` |

`site/redirect/` replaces the site on `ritsulint.conao3.com` with 301 redirects to the tools site. No workflow deploys it.

## Release

Maintainers can publish a patch release from `master` with GitHub CLI using crates.io Trusted Publishing.

```sh
gh workflow run release.yml --repo conao3/rust-ritsulint --ref master -f version_bump=patch
```

Use `minor` or `major` for larger version bumps. The workflow requires a successful CI run of the commit on `master`. It updates Cargo and Nix,
pushes the commit and annotated tag together, publishes the crate and creates a GitHub Release.
