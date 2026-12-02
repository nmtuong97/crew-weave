# CrewWeave Production Hardening Progress Ledger

> **Historical implementation ledger.** PR #1 was integrated into main as 0900bc8. The PASS/FIXED entries below are previous implementation claims, not independent closure. Independent Review 2 returned CHANGES_REQUESTED at b769615; see [Project Completion Plan](PROJECT_COMPLETION_PLAN.md), section 4, for the canonical original IDs and current verified dispositions. Use the new plan for subsequent implementation and append exact evidence without rewriting historical results.

Target branch: `feat/technical-mvp`
Reviewed HEAD baseline: `eebdd49cba51b0a096471bafa6213bbc1d09cb27a8d7f248f0655ce385451038`
Master GOAL: [WINDOWS_PRODUCT_COMPLETION_GOAL.md](WINDOWS_PRODUCT_COMPLETION_GOAL.md)

## Workstreams

| WS | Name | Priority | Status | Commit | Notes |
| --- | --- | --- | --- | --- | --- |
| 01 | Unified Execution Gateway | P0 | DONE | `0058227` | Gateway, campaign budget, approval gates, provider safety |
| 02 | Workspace Transaction Safety | P0 | DONE | `1ccbcd6` | Windows path policy, provenance, transactional promotion & rollback |
| 03 | Intelligent Team Builder & Adaptive Planner | P1 | DONE | `61cc1d5` | Curated context, AI team designer, adaptive DAG, bounded replan |
| 04 | Real Artifact Pipeline & Quality Gates | P1 | DONE | `05e83b5` | Typed verifiers, staging build/test, structured review verdicts |
| 05 | Durable Runtime & Windows Process Safety | P1 | DONE | `7e5f859` | State validation, ledger, queue locking, Win32 Job Objects |
| 06 | Performance Learning & Qoder Hardening | P1/P2 | DONE | `6d6106b` | Journal integration, real eval suite, Qoder parser hardening |
| 07 | Productization, Docs & Final QA | P2/P3 | DONE | `a5ad567`, `d23e18c` | Packaging, CI (`46832907227`), IT-01..IT-25, independent review, live Qoder validation (`18ed5fc337121320-ac-4`) |

## Review Findings Tracker

| ID | Finding | Status | Commit | Notes |
| --- | --- | --- | --- | --- |
| P0-01 | Campaign budget disconnected from runtime/DAG | FIXED | `0058227` | `src/gateway.rs` + `src/budget.rs` atomic reserve/transition/mark_interrupted |
| P0-02 | Team approval not enforced on live runs | FIXED | `0058227` | Separate `TeamApproval` & `ExecutionApproval` enforced in `runtime`/`dag`/`gateway` |
| P0-03 | Windows path policy fragmented / lacks reparse-point check | FIXED | `1ccbcd6` | Unified `src/path_policy.rs` with junction/reparse-point & containment checks |
| P0-04 | Promotion bypasses provenance / allows `None` digest | FIXED | `1ccbcd6` | Required `--digest`, `PromotionApproval`, `verify_run_provenance`, `verify_run_accepted` |
| P0-05 | Non-transactional promotion & unsafe rollback | FIXED | `1ccbcd6` | `PromotionJournal`, `recover_promotion`, post-promotion user-edit conflict guard |
| P0-06 | (Reserved) | — | — | |
| P1-01 | Team builder lacks curated context / AI designer / unified SSOT | FIXED | `61cc1d5` | `CuratedContext`, unified `roles_for_domain`, `team::design_with_ai`, `recommend_for_team` |
| P1-02 | Fixed 1/2/5-node DAG instead of adaptive planner | FIXED | `61cc1d5` | Distinct topologies, strict `validate_graph`, `plan_with_gateway`, `replan_dag_run` |
| P1-03 | DAG bypasses legacy provider safety checks & workspace isolation | FIXED | `0058227` | Unified `gateway::execute_inference` with isolated per-task temp workspaces |
| P1-04 | End-to-end artifact pipeline disconnected | FIXED | `05e83b5` | `try_stage_artifact_bundle`, `staged_project`, `cargo_test` on staging, review->promote |
| P1-05 | Journal & measured routing disconnected; hardcoded `eval_mock_suite` | FIXED | `6d6106b` | `append_idempotent` in `runtime`/`dag`, `rank_with_journal_for_class`, real `run_eval_suite` |
| P1-06 | Durable state validation, queue concurrency, lock recovery, ledger integration | FIXED | `7e5f859` | `DagRunState::validate`, live-PID `RunLock` recovery, atomic `claim_next`, `append_event_idempotent` |
| P1-07 | Windows Job Objects not fail-closed / not suspended-created | FIXED | `7e5f859` | `CreateProcessW(CREATE_SUSPENDED)` + Job Object before `ResumeThread`, fail-closed + ABI/tree tests |
| P1-08 | Typed verifiers & evidence-based review verdict missing | FIXED | `05e83b5` | `run_typed_verifier`, `DependencyGate`, `ReviewVerdict` (Pass/Rework/Reject/Escalate), independence check |
| M01 | Performance journal not scoped by task class/version | FIXED | `6d6106b` | `model_evidence_for_class` + `rank_with_journal_for_class` |
| M02 | Qoder parser edge cases | FIXED | `6d6106b` | Strict notice-line allowlist, type/model/truncated/duplicate/partial-usage checks |
| M03 | Usage provenance / attested_model propagation | FIXED | `6d6106b` | Propagated `AgentResult` -> `Evidence` -> `JournalEntry` |
| M04 | Windows packaging & CI clean-dir smoke | FIXED | pending-commit | Pinned `x86_64-pc-windows-msvc`, PE `0x8664` check, full bundle + CI clean-dir smoke |
| N01 | Code hygiene (unwraps, no-ops, docs sync) | FIXED | pending-commit | Removed production `unwrap()`, no-ops, and synced docs/skills/CHANGELOG |
