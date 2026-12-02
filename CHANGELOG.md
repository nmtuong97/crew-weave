# Changelog

Notable changes will be recorded here. Releases will follow Semantic Versioning once verified publishable functionality exists.

## [Unreleased]

### Added

- Open-source foundation, bilingual documentation and contribution policies.
- Rust provider-neutral contracts and static adapter registry.
- Bounded CLI discovery and opt-in model metadata probes for Codex, Qoder and Antigravity.
- Project role recommendations, provider disable/enable and heuristic model ranking.
- Deterministic mock workflow, live draft workflow, bounded calls, checkpoint/resume, SHA-256 evidence checks and explicit human acceptance.
- Adapter fixture tests and mock integration tests, CI configuration and local verification guide.
- Portable builder and runner skill guidance.
- Intelligent Team Builder (`src/team.rs`) with versioned proposals, manifest inspection, and digest-bound approval (`crewweave team show|validate|approve|refresh`).
- Adaptive Task DAG & bounded parallel scheduler (`src/dag.rs`) with cycle/depth/fan-out validation, deterministic join verification, bounded rework, `NEEDS_T3.md` escalation, and `run --dag`/`inspect`/`cancel`.
- Isolated per-run staging, strict Windows path safety, SHA-256 artifact manifests, allowlisted verifiers, conflict-checked promotion, and rollback (`src/workspace.rs`, `stage`/`promote`/`rollback`).
- Local performance journal (`src/journal.rs`), evidence-weighted routing (`rank_with_journal`), and deterministic eval fixtures (`metrics`, `eval --mock`).
- Shared durable campaign budget ledger (`src/budget.rs`), append-only `events.jsonl` + foreground queue (`src/ledger.rs`), and Win32 Job Object process-tree containment (`src/process.rs`).
- Production hardening: unified execution gateway (`src/gateway.rs`), separate `ExecutionApproval`, unified Windows path/reparse-point policy (`src/path_policy.rs`), transactional `PromotionJournal` + safe rollback, curated context & opt-in AI team designer, adaptive domain DAG topologies + bounded replan, typed verifiers on `staged_project`, structured `ReviewVerdict`, suspended-process Win32 Job Object containment (`src/process.rs`), idempotent journal & measured routing, real deterministic eval suite, and hardened Qoder parser.

### Known limitations

- Windows x64 is the supported release candidate target; macOS/Linux CI jobs remain compatibility checks only.
- Live Qoder v1.1.103 smoke is verified on both the sequential 3-step report workflow (`18a698d`) and the 5-node parallel DAG + `accept` + idempotent `resume` workflow (`18ed5c4ddbe25de8-43cc-3`).
- Optional providers (`codex`, discovery-only CLIs) remain unverified on Windows; Antigravity is human-handoff-only.
- Unsigned Windows x64 portable binary/ZIP (SHA-256 checksums provided; no Authenticode signature).
