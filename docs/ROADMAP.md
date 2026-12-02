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
