# CrewWeave

**Your agents. One adaptive team.**

Discover. Assemble. Orchestrate.

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![CI](https://github.com/nmtuong97/crew-weave/actions/workflows/ci.yml/badge.svg)](https://github.com/nmtuong97/crew-weave/actions/workflows/ci.yml)

English | [Tiếng Việt](README.vi.md)

CrewWeave is a local-first, provider-agnostic AI team orchestration runtime written in Rust. It discovers supported coding-agent CLIs, maps project roles to model candidates, and runs a checkpointed, evidence-producing workflow.

## Status

**Development integration baseline — not production accepted.** PR #1 is merged; independent review found unresolved safety and correctness issues. Do not enable unattended live production or treat green CI as release approval. See the [step-by-step completion plan](docs/PROJECT_COMPLETION_PLAN.md) for current review dispositions, required safety closure and ADEL/MBC/ARE/FEM implementation stages.

**Windows-first product candidate (Windows x64).** The source implements offline discovery, Qoder native CLI v1.1.103 integration (verified on Windows x64), optional/discovery-only adapters, heuristic model recommendation, a deterministic mock workflow, opt-in live report generation, checkpointing and human acceptance. macOS and Linux CI jobs remain compatibility checks, not supported release targets. Unsupported CLIs are detected but never executed.

## Quick start

Install stable Rust and Cargo. In a shell:

~~~sh
git clone https://github.com/nmtuong97/crew-weave.git
cd crew-weave
cargo build
cargo run -- --help
cargo run -- init --goal "Create a project plan"
cargo run -- recommend
cargo run -- run --mock --goal "Create a sample report"
~~~

The default scan only finds known local CLI names; it does not invoke them. Mock execution does not consume any AI quota. Copy the run ID from the JSON result:

~~~sh
cargo run -- status RUN_ID
cargo run -- resume RUN_ID --mock
~~~

## Discover real models

After reviewing detected executable paths, explicitly authorize their official metadata interfaces:

~~~sh
cargo run -- scan --probe codex,qoder,antigravity
cargo run -- models
cargo run -- recommend
cargo run -- providers disable qoder
cargo run -- providers enable qoder
~~~

Use `--probe all` to authorize all registered adapters, or `--path id=/absolute/path` to specify a trusted native executable. On Windows command-script shims are detected but not launched; a native executable is required and preferred over an earlier shim. Qoder's official standalone installer is recommended. Detection is bounded, not an exhaustive whole-disk search. Unknown CLI names cannot be automatically identified.

## External adapters

A trusted local executable can implement the experimental [external adapter protocol v1](docs/EXTERNAL_ADAPTERS.md). Supply `--adapter ID=/absolute/path` on each invocation to register it without rebuilding CrewWeave. Omit that option to remove its eligibility. Native permission and manual approval are required for live execution.

## Opt-in live workflow

Verify provider terms, native permission settings, executable trust and account availability before running:

~~~sh
cargo run -- run --goal "Review this repository and draft a change plan" --live codex --max-calls 3
cargo run -- accept RUN_ID --yes
~~~

Qoder requires explicit `--native-review`. Antigravity is human-handoff-only, and `--allow-manual` cannot enable automated execution of it. Use [provider notes](docs/PROVIDERS.md) for native Windows Qoder installation and offline Antigravity diagnostics. Native-review mode is not a strict read-only sandbox and starts from a temporary directory with the bounded prompt, not the project. Do not use it with untrusted providers or confidential material. No dangerous approval bypass flags are used. Live invocation requires a previously verified executable fingerprint and an unchanged path; re-probe after an update. Codex may report account rate-limit windows and Qoder may report price_factor; missing quota remains unknown. Call limits are not monetary budgets.

Live execution produces draft reports or patch text, not automatically applied code edits or releases. A blocked run writes a local `NEEDS_T3.md` escalation report rather than invoking an architect automatically. Human acceptance is explicit and requires matching evidence hashes. Architect and assistant are recommendation roles; the MVP workflow runs manager, specialist and reviewer sequentially. A reviewer may share the same model when no independent candidate is eligible.

## Development

~~~sh
cargo fmt --all -- --check
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
~~~

See [architecture](docs/ARCHITECTURE.md), [adapter contract](docs/ADAPTER_CONTRACT.md), [roadmap](docs/ROADMAP.md), [verification](docs/VERIFICATION.md), and [provider integration notes](docs/PROVIDERS.md).

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), [SECURITY.md](SECURITY.md), and [AGENTS.md](AGENTS.md). English is canonical; Vietnamese documentation is welcome. Maintainer: [Mạnh Tường (@nmtuong97)](https://github.com/nmtuong97).

[MIT](LICENSE). Independent project, not affiliated with listed providers.
