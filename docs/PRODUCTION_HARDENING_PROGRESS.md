# CrewWeave Production Hardening Progress Ledger

Target branch: `feat/technical-mvp`
Reviewed HEAD baseline: `eebdd49cba51b0a096471bafa6213bbc1d09cb27a8d7f248f0655ce385451038`
Master GOAL: [WINDOWS_PRODUCT_COMPLETION_GOAL.md](WINDOWS_PRODUCT_COMPLETION_GOAL.md)

## Workstreams

| WS | Name | Priority | Status | Commit | Notes |
| --- | --- | --- | --- | --- | --- |
| 01 | Unified Execution Gateway | P0 | DONE | pending-commit | Gateway, campaign budget, approval gates, provider safety |
| 02 | Workspace Transaction Safety | P0 | PENDING | — | Windows path policy, provenance, transactional promotion & rollback |
| 03 | Intelligent Team Builder & Adaptive Planner | P1 | PENDING | — | Curated context, AI team designer, adaptive DAG, bounded replan |
| 04 | Real Artifact Pipeline & Quality Gates | P1 | PENDING | — | Typed verifiers, staging build/test, structured review verdicts |
| 05 | Durable Runtime & Windows Process Safety | P1 | PENDING | — | State validation, ledger, queue locking, Win32 Job Objects |
| 06 | Performance Learning & Qoder Hardening | P1/P2 | PENDING | — | Journal integration, real eval suite, Qoder parser hardening |
| 07 | Productization, Docs & Final QA | P2/P3 | PENDING | — | Packaging, CI, IT-01..IT-25, independent review, push |

## Review Findings Tracker

| ID | Finding | Status | Commit | Notes |
| --- | --- | --- | --- | --- |
| P0-01 | Campaign budget disconnected from runtime/DAG | FIXED | pending-commit | `src/gateway.rs` + `src/budget.rs` atomic reserve/transition/mark_interrupted |
| P0-02 | Team approval not enforced on live runs | FIXED | pending-commit | Separate `TeamApproval` & `ExecutionApproval` enforced in `runtime`/`dag`/`gateway` |
| P0-03 | Windows path policy fragmented / lacks reparse-point check | PENDING | — | |
| P0-04 | Promotion bypasses provenance / allows `None` digest | PENDING | — | |
| P0-05 | Non-transactional promotion & unsafe rollback | PENDING | — | |
| P0-06 | (Reserved) | — | — | |
| P1-01 | Team builder lacks curated context / AI designer / unified SSOT | PENDING | — | |
| P1-02 | Fixed 1/2/5-node DAG instead of adaptive planner | PENDING | — | |
| P1-03 | DAG bypasses legacy provider safety checks & workspace isolation | FIXED | pending-commit | Unified `gateway::execute_inference` with isolated per-task temp workspaces |
| P1-04 | End-to-end artifact pipeline disconnected | PENDING | — | |
| P1-05 | Journal & measured routing disconnected; hardcoded `eval_mock_suite` | PENDING | — | |
| P1-06 | Durable state validation, queue concurrency, lock recovery, ledger integration | PENDING | — | |
| P1-07 | Windows Job Objects not fail-closed / not suspended-created | PENDING | — | |
| P1-08 | Typed verifiers & evidence-based review verdict missing | PENDING | — | |
| M01 | Performance journal not scoped by task class/version | PENDING | — | |
| M02 | Qoder parser edge cases | PENDING | — | |
| M03 | Usage provenance / attested_model propagation | PARTIAL | pending-commit | Propagated into `Evidence`; journal/metrics integration in WS06 |
| M04 | Windows packaging & CI clean-dir smoke | PENDING | — | |
| N01 | Code hygiene (unwraps, no-ops, docs sync) | PENDING | — | |
