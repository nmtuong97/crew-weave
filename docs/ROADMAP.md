# Roadmap

Status: pre-MVP. All feature phases below are planned, not delivered.

| Phase | Deliverable | Exit criteria |
| --- | --- | --- |
| P0 | Contracts and mock adapter | Versioned requests/results, normalized errors, deterministic mock tests |
| P1 | Device discovery and registry | Bounded scanning, trusted paths, discovery states, safe probes |
| P2 | Provider adapters | Verify one adapter end-to-end, then add others independently; fixtures and opt-in smoke tests |
| P3 | Model catalog | Verified model metadata, explicit unknown usage, freshness and provenance |
| P4 | Project discovery and team recommendation | Portable role definitions, capability-based matching and explained proposals |
| P5 | Routing and execution | Eligibility gates, budget/timeout, bounded fallback, safe process management |
| P6 | Quality and recovery | Evidence-based acceptance, checkpoints, mock failure/restart tests |
| P7 | Skills and evaluation | Optional builder/runner skills, compare cost per accepted artifact with single-agent baseline |
| Later | External plugin protocol and parallel execution | Versioned trusted plugin protocol, workspace isolation, measured benefits |

MVP gate: end-to-end project recommendation and mock execution with no provider required, plus at least one verified real CLI adapter with explicit opt-in. No production 24/7 operation before recovery, permissions and budgets are tested. No promise of dates or specific vendor/model support.

## Proposed product extension — adaptive delegation and experience learning

[Adaptive Delegation & Experience Learning (ADEL)](ADAPTIVE_DELEGATION_EXPERIENCE_LEARNING.md) records the design for compact model-profile playbooks, evidence-based round learning, adaptive instructions and bounded curator work. It is a proposed extension (P1-09 / IT-26–IT-40), not an implemented feature or a change to the current release gate. Verify core authorization, artifact quality and authoritative journal outcomes before enabling live learning. Validate incremental value against the no-ADEL and single-agent baselines.

## Proposed product extension — model benchmark and calibration

[Model Benchmark & Calibration (MBC)](MODEL_BENCHMARK_CALIBRATION.md) addresses cold start through optional setup calibration, explicit owner selection/approval and bounded campaigns, task-class evidence, and provisional ADEL experience. It is a proposed extension (P1-10 / IT-41–IT-54), not an implemented feature or a change to the current release gate. Reuse compatible evidence, keep Skip available with zero inference, and validate the benchmark investment against downstream quality and cost. Verify core safety and outcome boundaries before enabling live calibration.

## Proposed product extension — adaptive reasoning effort and hierarchical escalation

[Adaptive Reasoning Effort & Hierarchical Escalation (ARE)](ADAPTIVE_REASONING_EFFORT.md) proposes hybrid control: parent-approved reasoning envelopes, runtime-mediated worker effort escalation and concise evidence-bound handoff. It is a proposed extension (P1-11 / IT-55–IT-66), not an implemented feature or a change to the current release gate. Reuse MBC effort calibration and ADEL experience; enforce provider-supported effort settings, shared campaign budgets, early stopping and required quality gates. Verify core safety before enabling live adaptive execution.

## Proposed product extension — flexible execution modes

[Flexible Execution Modes (FEM)](FLEXIBLE_EXECUTION_MODES.md) proposes Single Agent First, Multi-Agent When Needed: Solo Fixed Model, Solo Adaptive Model, single-harness team and multi-harness team presets over the same authorized core. It is a proposed extension (P1-12 / IT-67–IT-78), not an implemented feature or a change to the current release gate. Preserve model pins, harness allowlists, review independence, bounded native coordination and shared campaign accounting; reuse optional MBC/ADEL/ARE without mandatory extra agent calls. Verify a supported Windows harness first; additional providers remain separately validated extensions.
