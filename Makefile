SHELL := bash
.SHELLFLAGS := -eu -o pipefail -c
.DELETE_ON_ERROR:

LEANFRAN ?= leanfran

.PHONY: all
all: check

# Build the Lean package (the checks in Test.lean included) and regenerate src/generated/.
.PHONY: generate
generate:
	lake -d lean build --wfail
	$(LEANFRAN) generate --output text
	rustfmt --edition 2024 src/generated/mod.rs

.PHONY: check-generated
check-generated: generate
	git diff --exit-code -- src/generated
	test -z "$$(git ls-files --others --exclude-standard -- src/generated)"

.PHONY: fmt-check
fmt-check:
	nix fmt -- --ci

.PHONY: lint
lint:
	cargo clippy --all-targets -- -D warnings

.PHONY: test
test:
	lake -d lean build --wfail
	leankeel --output text source check-source --config leankeel.toml --paths lean/Ritsulint.lean lean/Ritsulint
	cargo test

.PHONY: check
check: fmt-check lint test

.PHONY: audit
audit:
	lake -d audit build --wfail

# Run the release build over the e-Gov bulk download unpacked at CORPUS. Require a
# high-confidence warning for every law listed in tests/corpus-expected.txt, no high-confidence
# warning for the laws listed in tests/corpus-rejected.txt, distinct warning IDs, and no
# provision where independent read-as clauses read differently one after another and at once.
.PHONY: corpus-check
corpus-check:
	test -n "$(CORPUS)"
	test -n "$(AS_OF)"
	cargo build --release
	./target/release/ritsulint corpus check-corpus --xml-dir "$(CORPUS)" --as-of "$(AS_OF)" > target/corpus.json
	jq -e '.Unreadable | length == 0' target/corpus.json >/dev/null
	jq -r '[.Warnings[] | select(.Confidence == "high") | .Rule + " " + .LawId] | unique | .[]' target/corpus.json | LC_ALL=C sort > target/corpus-found.txt
	LC_ALL=C sort tests/corpus-expected.txt | LC_ALL=C comm -23 - target/corpus-found.txt > target/corpus-missing.txt
	test ! -s target/corpus-missing.txt
	LC_ALL=C sort tests/corpus-rejected.txt | LC_ALL=C comm -12 - target/corpus-found.txt > target/corpus-rejected-found.txt
	test ! -s target/corpus-rejected-found.txt
	test "$$(jq '.Warnings | length' target/corpus.json)" = "$$(jq '[.Warnings[].Id] | unique | length' target/corpus.json)"
	test "$$(jq '.Readings.IndependentButDiffers' target/corpus.json)" = 0

# Write lean/Ritsulint/Findings.lean: a certificate for each high-confidence read-as warning of
# the corpus at CORPUS as of AS_OF (YYYYMMDD). `lake build` checks them.
.PHONY: findings
findings:
	test -n "$(CORPUS)"
	test -n "$(AS_OF)"
	cargo build --release
	./target/release/ritsulint corpus write-findings --xml-dir "$(CORPUS)" --as-of "$(AS_OF)" > target/Findings.lean.tmp
	mv target/Findings.lean.tmp lean/Ritsulint/Findings.lean

# Write the warnings the site shows from the corpus at CORPUS as of AS_OF (YYYYMMDD).
.PHONY: site-data
site-data:
	test -n "$(CORPUS)"
	test -n "$(AS_OF)"
	cargo build --release
	./target/release/ritsulint corpus check-corpus --xml-dir "$(CORPUS)" --as-of "$(AS_OF)" > target/site-corpus.json.tmp
	jq -e '.Unreadable | length == 0' target/site-corpus.json.tmp >/dev/null
	jq -c --arg asof "$(AS_OF)" '{AsOf: ($$asof[0:4] + "-" + $$asof[4:6] + "-" + $$asof[6:8]), Laws, LawsWithoutArticles, Counts, ExternalChecked, Readings, Warnings: [.Warnings[] | {Id, Rule, Status, LawId, LawTitle, Source, Scope, Targets, Quoted, Nearest, Confidence} + (if .Context then {Context} else {} end) + (if .Actual then {Actual} else {} end) + (if .TargetLawTitle then {TargetLawId, TargetLawTitle} else {} end) + (if .Rule == "read-as-overlap" then {Replacement} else {} end)]}' target/site-corpus.json.tmp > target/warnings.json.tmp
	rm -f target/site-corpus.json.tmp
	mv target/warnings.json.tmp site/data/warnings.json

# Write since which revision each warning is given, from every revision of the laws with a
# warning, unpacked at REVISIONS as <revision>/<revision>.xml (the e-Gov API serves them).
.PHONY: site-origins
site-origins:
	test -n "$(REVISIONS)"
	test -n "$(AS_OF)"
	cargo build --release
	./target/release/ritsulint history list-origins --xml-dir "$(REVISIONS)" --as-of "$(AS_OF)" \
		| jq -c '{Origins: [.Origins[] | {Id, FirstRevisionId, Kind}]}' > target/origins.json.tmp
	mv target/origins.json.tmp site/data/origins.json

.PHONY: site-check
site-check:
	cd site && pnpm install --frozen-lockfile && pnpm run check && pnpm run build && pnpm run build:tools

# Write site/data/laws.json: the provisions that the pages of the tools site quote, from the
# e-Gov API as of the date of site/data/warnings.json. Run it after site-data.
.PHONY: site-laws
site-laws:
	cd site && pnpm run laws && pnpm exec vp fmt tools scripts

# Publish site/dist to the Worker. Needs CLOUDFLARE_API_TOKEN and CLOUDFLARE_ACCOUNT_ID.
.PHONY: site-deploy
site-deploy: site-check
	cd site && pnpm run deploy
