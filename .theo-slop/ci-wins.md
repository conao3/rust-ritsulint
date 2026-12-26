# CI execution time

## One cache opportunity

The check job in `.github/workflows/ci.yml` builds the Nix package and then runs `make corpus-check-reduced`. Make builds a separate Cargo release binary in the checkout. The Nix sandbox does not populate that target directory. The package build verifies packaging, so retain it.

On this four-CPU Cloud VM, two successive `cargo build --release --locked` invocations took 61.526 s with an empty release target and 0.050 s with an exact local hit. Both exited 0. The registry was populated and site tests overlapped part of the first build. The observed 61.476 s difference excludes queue time and remote cache transfer. It measures local reuse potential. Hosted savings remain unverified.

Trial a release target cache keyed by OS, architecture, Rust version, flake lock, Cargo manifests, build flags and source digest. Save from trusted branches and compare restore plus build plus save times against a cold job. Keep it only if the transfer cost leaves a net gain.

## Workflow coverage

CI and Audit cancel superseded PR runs. All jobs in CI, Audit, Deploy, Deploy tools site and Release have timeouts. Deploy and release workflows use manual dispatch. No job forces a single build slot or runs cargo install. The actions-lock extension uses a pinned version. Nix supplies leanfran and leankeel. No explicit cross-run Nix store, Cargo or pnpm cache is configured. The other cache paths have no measured savings here. Nix is unavailable locally.

Workflow files and action references are unchanged. WORKFLOW_ACTIONS_LOCK_NEEDED: no
