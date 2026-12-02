# CrewWeave

**Your agents. One adaptive team.**

Discover. Assemble. Orchestrate.

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![CI](https://github.com/nmtuong97/crew-weave/actions/workflows/ci.yml/badge.svg)](https://github.com/nmtuong97/crew-weave/actions/workflows/ci.yml)

English | [Tiếng Việt](README.vi.md)

CrewWeave is an early-stage, local-first, provider-agnostic project for discovering installed coding-agent CLIs, assembling project-aware AI teams, and recommending suitable models for each type of work.

## Vision

- Discover supported agent CLIs and available models on the current device.
- Match project requirements to model capabilities, observed quality, cost and quota.
- Use removable, independently tested provider adapters instead of hard-coded agents.
- Organize architects, managers, specialists and assistants without binding roles to vendors.
- Validate artifacts independently; preserve evidence, checkpoints and human control.
- Invoke supported official CLIs without extracting credentials, bypassing policies or proxying raw models.

## Project status

**Bootstrap / pre-MVP.** The current Rust scaffold only exposes help and version information. Discovery, adapter execution, model routing, project analysis, orchestration, and recovery are planned; they are not implemented yet. No provider is currently integrated or certified.

## Development quick start

Prerequisites: stable Rust and Cargo, Git.

```sh
git clone https://github.com/nmtuong97/crew-weave.git
cd crew-weave
cargo run -- --help
cargo run -- --version
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
```

## Design

```text
Project + device discovery
          |
       Team proposal
          |
   Roles / routing policy
          |
     Core contracts
          |
    Adapter registry
          |
 Official agent CLIs / local tools
```

Candidate providers include Codex, Qoder, Antigravity and future compatible CLIs. Discovery is limited to supported detection strategies; detection does not imply integration. Use of each provider must comply with its current terms and account restrictions.

See [project brief](docs/PROJECT_BRIEF.md), [architecture](docs/ARCHITECTURE.md), [adapter contract](docs/ADAPTER_CONTRACT.md), and [roadmap](docs/ROADMAP.md).

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md), [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), [SECURITY.md](SECURITY.md), and [AGENTS.md](AGENTS.md). English is the canonical documentation language; Vietnamese documentation is welcome. Maintainer: [Mạnh Tường (@nmtuong97)](https://github.com/nmtuong97).

## License

[MIT](LICENSE). CrewWeave is independent and is not affiliated with any listed provider.
