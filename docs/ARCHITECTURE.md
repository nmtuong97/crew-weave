# Architecture (technical MVP candidate)

## Layers

| Layer | Responsibilities |
| --- | --- |
| Discovery | Device scan, project inventory, provider/model metadata |
| Domain | Role definitions, project requirements and acceptance criteria |
| Intelligence | Team recommendation, capability matching, model ranking |
| Orchestration | Task DAG or simple queue, routing, state, review, escalation |
| Adapters | Provider-specific discovery, invocation, normalization and capability checks |
| Infrastructure | Process lifecycle, filesystem safety, checkpointing and logs |

The core depends on contracts, not provider implementations. A provider can serve multiple roles; roles can use multiple providers. Start with a statically registered set of adapters and a mock adapter. An experimental external adapter protocol permits explicit per-invocation registration of trusted local executables; no auto-install or project-controlled plugin discovery.

## Discovery

Scan PATH, bounded known install locations and package-manager inventory where safe and supported; allow explicit custom paths. Match known executable names to trusted adapter definitions. Do not scan entire disks, read credential stores, or execute unknown programs automatically. Report unknown or unsupported CLIs for review, not automatic installation. Probe documented interfaces; cache versioned model metadata with provenance and freshness.

Distinguish discovered, supported, verified and ready. Ready requires a compatible adapter, confirmed relevant capability, user authorization and policy eligibility. An unavailable provider is not a reason to bypass policy.

## Recommendation and routing

Project analysis identifies task classes, domain roles, constraints and quality gates. Filter candidates by verified capability, current availability, permissions, authorization and applicable policy before ranking. Use cost/quality/speed/reliability evidence; unknown quota is never free quota. Explain assumptions and primary/fallback choices. Do not require all tasks to traverse all tiers.

Architect, manager, specialist and assistant represent responsibilities, not vendors. Choose deterministic local tools for work that does not require AI. Human approval governs enabled providers, permissions and budgets.

## State and portability

Global registry: supported adapter definitions. Device-local state: CLI paths, versions, account/usage metadata and model catalog. Project: portable roles, project requirements and policies (planned under .crewweave/). Run: task state, normalized results, evidence and checkpoints; keep private runtime files out of version control by default.

Workers submit artifacts; reviewers accept only after verification. Bounded retries distinguish transient errors, quota exhaustion, permissions, invalid outputs and quality failure. Never report success solely from a provider's exit code or self-report.

## Initial implementation direction

The dependency-light Rust runtime implements the initial contracts, adapter registry, discovery, recommendation and sequential draft workflow. Build and real-device validation gates remain mandatory. Separate deterministic runtime operations from optional AI skill instructions. Avoid network calls or plugin installation during default unit tests. See the [adapter contract](ADAPTER_CONTRACT.md) and [roadmap](ROADMAP.md).
