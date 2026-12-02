# Goal — CrewWeave target-device validation and technical MVP completion

## Mission

Validate the technical MVP on the maintainer's own macOS and Windows devices, repair adapter incompatibilities, and report evidence. This is a real implementation and verification task, not a planning exercise.

Repository: https://github.com/nmtuong97/crew-weave  
Review branch: feat/technical-mvp  
Pull request: https://github.com/nmtuong97/crew-weave/pull/1

Read AGENTS.md, README.md, docs/ARCHITECTURE.md, docs/ADAPTER_CONTRACT.md, docs/EXTERNAL_ADAPTERS.md and docs/VERIFICATION.md before editing. Fetch the current branch head; do not reset or overwrite concurrent work.

## Phase 1 — deterministic baseline

- Run cargo fmt --all -- --check, cargo test --locked --all-targets and cargo clippy --locked --all-targets -- -D warnings.
- Use a disposable non-sensitive project to validate init, scan without probes, recommend, run --mock, status, resume and the hash/acceptance gates.
- Verify the external adapter integration fixture passes and disabled/removed providers do not remain eligible.

## Phase 2 — provider smoke (explicit owner consent only)

- Inventory the installed CLI paths and versions. Do not launch unidentified executables, install anything automatically, log into accounts, reset quota, or read credentials.
- Compare discovery against the actual trusted executable locations. If Windows exposes only a command-script shim, identify a supported native executable or document the compatibility gap.
- Probe Codex, Qoder and Antigravity separately, only for installed, authorized providers. Capture actual available model IDs, supported effort, quota and price metadata when exposed. Unknown remains unknown.
- Execute a tiny, non-sensitive report-only workflow using each explicitly authorized automated adapter (Codex or Qoder), with a maximum of three calls and short timeouts. Antigravity is human-handoff-only; use offline diagnostics for previously saved output instead of automated smoke calls. Respect native review and manual permission flags. Do not edit the inspected project or publish anything through a provider. Do not exhaust quota to test a failure.
- Verify normalization, model identity, stdout limits, timeout, interruption/recovery, local artifacts and human acceptance. Use fixtures for synthetic auth/quota failures.
- Record pass/fail/blocked per platform and provider, the exact CLI version and tested source commit. Redact absolute home paths, account identifiers, secrets, raw prompts/responses and private runtime state before committing.

## Phase 3 — repair and review

- Fix reproducible adapter issues with tests and official CLI interface documentation. Preserve the provider-neutral core and fail closed when authorization or compatibility cannot be established.
- Commit source fixes and redacted verification results to the review branch, with conventional commit messages. Do not claim a provider is supported merely because its version or model list parses.
- Require green CI at the final head, a reviewed diff, and real-device smoke evidence before merging. If an installed adapter or platform cannot be validated, report the blocker and do not claim full readiness.

## Remaining product scope (not satisfied by smoke alone)

- Manager-produced structured task DAG and bounded orchestration of all eligible roles.
- Isolated workspaces for file edits and tests, explicit patch application, stronger process-tree containment.
- Measured model selection, quality benchmarks, reliable per-provider usage accounting where available.
- Broader provider adapters and compatibility validation; long-running execution, recovery and resource budgets.

The technical MVP gate and the broader product completion gate are distinct. Complete and test further product scope in focused changes; never mark unfinished or unverified work as complete.

## Handoff report

List tested commits and commands, actual results, blockers, changed files, CI URLs, provider compatibility matrix and remaining work. Do not disclose secrets, fabricate results or modify the provider's account settings.
