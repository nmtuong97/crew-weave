# Roadmap — Windows product completion

**Support scope: Windows x64 only for the first complete product release.** Keep provider-neutral Rust contracts and portable implementation where practical. macOS/Linux compatibility CI does not certify live support or impose additional target-device gates.

[Master implementation GOAL](WINDOWS_PRODUCT_COMPLETION_GOAL.md) is the active implementation and acceptance specification. Earlier local GOALs remain historical evidence; their macOS acceptance requirements are superseded.

## Integrated delivery plan

[Project Completion Plan](PROJECT_COMPLETION_PLAN.md) is the dependency-ordered post-merge implementation plan, including the original Windows acceptance gates, consolidated independent review findings and all four proposed adaptive extensions (IT-01–IT-78). Work from latest main using focused follow-up branches. The existing Master GOAL remains the core acceptance specification.

## Current baseline

**Integration baseline, not a production release.** The maintainer authorized bringing PR #1 into main to consolidate development. Independent Review 2 at b769615 returned CHANGES_REQUESTED (1 original finding verified fixed, 15 partial, 2 open; six new findings). Its unresolved authorization, artifact, quality and runtime safety findings are not closed by integration or green CI. Do not enable unattended live production or publish a release until applicable acceptance gates and independent verification pass.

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

## Proposed product extension — model benchmark and calibration

[Model Benchmark & Calibration (MBC)](MODEL_BENCHMARK_CALIBRATION.md) addresses cold start through optional setup calibration, explicit owner selection/approval and bounded campaigns, task-class evidence, and provisional ADEL experience. It is a proposed extension (P1-10 / IT-41–IT-54), not an implemented feature or a change to the current release gate. Reuse compatible evidence, keep Skip available with zero inference, and validate the benchmark investment against downstream quality and cost. Verify core safety and outcome boundaries before enabling live calibration.

## Proposed product extension — adaptive reasoning effort and hierarchical escalation

[Adaptive Reasoning Effort & Hierarchical Escalation (ARE)](ADAPTIVE_REASONING_EFFORT.md) proposes hybrid control: parent-approved reasoning envelopes, runtime-mediated worker effort escalation and concise evidence-bound handoff. It is a proposed extension (P1-11 / IT-55–IT-66), not an implemented feature or a change to the current release gate. Reuse MBC effort calibration and ADEL experience; enforce provider-supported effort settings, shared campaign budgets, early stopping and required quality gates. Verify core safety before enabling live adaptive execution.

## Proposed product extension — flexible execution modes

[Flexible Execution Modes (FEM)](FLEXIBLE_EXECUTION_MODES.md) proposes Single Agent First, Multi-Agent When Needed: Solo Fixed Model, Solo Adaptive Model, single-harness team and multi-harness team presets over the same authorized core. It is a proposed extension (P1-12 / IT-67–IT-78), not an implemented feature or a change to the current release gate. Preserve model pins, harness allowlists, review independence, bounded native coordination and shared campaign accounting; reuse optional MBC/ADEL/ARE without mandatory extra agent calls. Verify a supported Windows harness first; additional providers remain separately validated extensions.

## Release gate

Target a complete Windows product only when all required GOAL gates pass. A versioned release candidate can be prepared for review without publishing. Do not merge, tag or publish without maintainer authorization and review. Optional providers, additional operating systems, GUI, cross-device execution, a Windows service and actual-cost benchmarks lacking reliable data/consent must not block the Windows product. Unknown usage is not a cost claim.
