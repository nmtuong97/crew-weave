# Roadmap

Status: Technical MVP candidate. Implemented source does not equal verified functionality.

| Phase | Deliverable | State |
| --- | --- | --- |
| P0 | Versioned contracts and mock adapter | Source and fixture tests added |
| P1 | Bounded device discovery and registry | Source added; target device verification pending |
| P2 | Codex, Qoder, Antigravity adapter implementations | Source and parsers added; live compatibility pending |
| P3 | Model catalog, provenance and freshness | Implemented metadata discovery, optional Codex account pressure and Qoder reported price_factor; live validation pending |
| P4 | Project scan and heuristic team recommendation | Implemented bounded structure scan; richer semantic analysis pending |
| P5 | Sequential plan/work/review, routing, budgets | Implemented candidate workflow; dynamic task graphs and worktree isolation pending |
| P6 | Evidence hashes, checkpoints, resume and human acceptance | Source and tests added; recovery validation pending |
| P7 | Builder/runner skill guidance and evaluation | Instructions added; measured routing/benchmarks pending |
| P8 | External adapter plugin protocol | Experimental v1 source and cross-platform fixture; CI and real adapter verification pending |

## Verification before merge

See [VERIFICATION.md](VERIFICATION.md). Obtain a green build/test matrix, commit a generated lockfile, and validate real CLI adapters on the intended devices. If verification is blocked, keep the PR open and record exact blockers.

## Beyond the MVP

Add structured planner-produced task DAGs, isolated edit/test workflows, explicit artifact application, independent reviewer eligibility policies, provider quota/account metadata where official interfaces support it, configurable evidence-based ranking, cross-device local inventory, stronger process containment, and stronger external plugin compatibility validation. Production 24/7 execution requires tested recovery, budgets and permissions. Do not advertise unimplemented features.
