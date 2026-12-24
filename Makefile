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

.PHONY: lean-build
lean-build:
	lake -d lean build --wfail

.PHONY: leankeel
leankeel: lean-build
	leankeel --output text source check-source --config leankeel.toml --paths lean/Ritsulint.lean lean/Ritsulint

.PHONY: cargo-test
cargo-test:
	cargo test

.PHONY: test
test: lean-build leankeel cargo-test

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

# The revisions, as of REDUCED_AS_OF, of the laws that tests/corpus-expected.txt and
# tests/corpus-rejected.txt list. tests/corpus/README.md tells where they come from.
REDUCED_CORPUS := tests/corpus/laws.tar.xz
REDUCED_AS_OF := 20261117

# Run corpus-check over REDUCED_CORPUS. CI runs it.
.PHONY: corpus-check-reduced
corpus-check-reduced:
	rm -rf target/reduced-corpus
	mkdir -p target/reduced-corpus
	tar -xJf $(REDUCED_CORPUS) -C target/reduced-corpus
	$(MAKE) corpus-check CORPUS=target/reduced-corpus AS_OF=$(REDUCED_AS_OF)

# Write REDUCED_CORPUS from the e-Gov bulk download unpacked at CORPUS. Run it after a change to the
# laws in the two lists or to REDUCED_AS_OF.
.PHONY: reduced-corpus
reduced-corpus:
	test -n "$(CORPUS)"
	mkdir -p target
	cut -d ' ' -f 2 tests/corpus-expected.txt tests/corpus-rejected.txt | sort -u | while read -r law; do \
		revision=$$(cd "$(CORPUS)" && printf '%s\n' "$$law"_* | awk -F _ '$$2 <= $(REDUCED_AS_OF)' | LC_ALL=C sort | tail -n 1); \
		test -f "$(CORPUS)/$$revision/$$revision.xml"; \
		echo "$$revision/$$revision.xml"; \
	done > target/reduced-corpus.txt
	tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner --mode=u=rw,go=r --hard-dereference \
		-C "$(CORPUS)" -T target/reduced-corpus.txt -c | xz -9e > target/laws.tar.xz.tmp
	mv target/laws.tar.xz.tmp $(REDUCED_CORPUS)

# Write lean/Ritsulint/Findings.lean: a certificate for each high-confidence read-as warning of
# the corpus at CORPUS as of AS_OF (YYYYMMDD). `lake build` checks them.
.PHONY: findings
findings:
	test -n "$(CORPUS)"
	test -n "$(AS_OF)"
	cargo build --release
	./target/release/ritsulint corpus write-findings --xml-dir "$(CORPUS)" --as-of "$(AS_OF)" > target/Findings.lean.tmp
	mv target/Findings.lean.tmp lean/Ritsulint/Findings.lean

# The digest of the source of the crate, which site/data/warnings.json records as Generator.Source.
RULES_DIGEST := git ls-files -z src | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -c 1-16

# Write the warnings the site shows from the corpus at CORPUS as of AS_OF (YYYYMMDD).
.PHONY: site-data
site-data:
	test -n "$(CORPUS)"
	test -n "$(AS_OF)"
	cargo build --release
	./target/release/ritsulint corpus check-corpus --xml-dir "$(CORPUS)" --as-of "$(AS_OF)" --output site-json \
		| jq -c --arg source "$$($(RULES_DIGEST))" '.Generator.Source = $$source' > target/warnings.json.tmp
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

# Require that the data files of the site belong together: one date, distinct IDs, origins of
# warnings only, and the crate that gave the warnings. Warn when the source of the crate
# has changed since, for then `make site-data` may give other warnings.
.PHONY: site-data-check
site-data-check:
	jq -e '(.Generator.Version | test("^[0-9]+\\.[0-9]+\\.[0-9]+$$")) and (.Generator.Source | test("^[0-9a-f]{16}$$"))' site/data/warnings.json >/dev/null
	jq -e '[.Warnings[].Id] | length == (unique | length)' site/data/warnings.json >/dev/null
	jq -e --slurpfile laws site/data/laws.json '.AsOf == $$laws[0].AsOf' site/data/warnings.json >/dev/null
	jq -e --slurpfile origins site/data/origins.json '[$$origins[0].Origins[].Id] - [.Warnings[].Id] == []' site/data/warnings.json >/dev/null
	test "$$(jq -r .Generator.Source site/data/warnings.json)" = "$$($(RULES_DIGEST))" \
		|| echo "::warning::site/data/warnings.json was written by another version of src/. Run make site-data."

.PHONY: site-check
site-check: site-data-check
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
