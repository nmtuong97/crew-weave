# Roadmap — Windows product completion

**Support scope: Windows x64 only for the first complete product release.** Keep provider-neutral Rust contracts and portable implementation where practical. macOS/Linux compatibility CI does not certify live support or impose additional target-device gates.

[Master implementation GOAL](WINDOWS_PRODUCT_COMPLETION_GOAL.md) is the active implementation and acceptance specification. Earlier local GOALs remain historical evidence; their macOS acceptance requirements are superseded.

## Current baseline

- Windows Qoder native v1.1.103: 18-model discovery and sequential live report workflow demonstrated, with hash verification, recorded local acceptance and idempotent resume.
- Offline Windows QA and CI matrix passed at `18a698d`: [CI evidence](https://github.com/nmtuong97/crew-weave/actions/runs/46814131673).
- Budget/approval clarifications, model identity and usage provenance, and parser hardening remain Phase 00 review items. No repeat of the completed smoke is required merely to begin development.
- Other real adapters remain optional or discovery-only; Antigravity is human-handoff-only.

## Product phases

| Phase | Deliverable | Current state |
| --- | --- | --- |
| 00 | Preserve and harden Windows baseline | Functional evidence available; review and hardening pending |
| 01 | Intelligent Team Builder | Implement richer project analysis, versioned role proposal and approval |
| 02 | Adaptive Task DAG | Implement validated planning, dependencies, scheduler, bounded rework and escalation |
| 03 | Real Workspace Execution | Implement safe staging, verified artifacts, tests and explicit promotion |
| 04 | Quality & Cost Optimization | Implement evidence gates, observed performance and explainable routing |
| 05 | Durable Windows Runtime | Implement campaign budgets, persistent queue, cancellation and crash recovery |
| 06 | Productization & Release | Implement final CLI/skills, Windows x64 package, docs and acceptance |

The master GOAL specifies measurable gates for every phase. Record actual progress in docs/PRODUCT_PROGRESS.md during implementation. Source implementation alone does not count as acceptance. Use mock/fixture coverage for routine CI and owner-authorized live tests for materially changed Qoder workflows.

## Proposed product extension — adaptive delegation and experience learning

[Adaptive Delegation & Experience Learning (ADEL)](ADAPTIVE_DELEGATION_EXPERIENCE_LEARNING.md) records the design for compact model-profile playbooks, evidence-based round learning, adaptive instructions and bounded curator work. It is a proposed extension (P1-09 / IT-26–IT-40), not an implemented feature or a change to the current release gate. Verify core authorization, artifact quality and authoritative journal outcomes before enabling live learning. Validate incremental value against the no-ADEL and single-agent baselines.

## Release gate

Target a complete Windows product only when all required GOAL gates pass. A versioned release candidate can be prepared for review without publishing. Do not merge, tag or publish without maintainer authorization and review. Optional providers, additional operating systems, GUI, cross-device execution, a Windows service and actual-cost benchmarks lacking reliable data/consent must not block the Windows product. Unknown usage is not a cost claim.
