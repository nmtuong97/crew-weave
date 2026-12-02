# GOAL — CrewWeave Windows product completion

Status: approved platform scope (Windows-first, Windows x64 only); implementation and acceptance remain to be completed.

## 1. Mission

Complete CrewWeave as an installable, useful, safe, provider-agnostic open-source AI team orchestrator on Windows x64. Implement the remaining product, tests, documentation, and release package. Do not stop at a roadmap, architecture diagram, mock-only demonstration, or partial skeleton.

Repository: https://github.com/nmtuong97/crew-weave
Current integration branch: feat/technical-mvp
Existing PR: https://github.com/nmtuong97/crew-weave/pull/1
Verified functional baseline: 18a698d85078d3aa20b8961d7e15d5a6159c2d054589f33d9767acd67753943a or a newer descendant.
Baseline CI: https://github.com/nmtuong97/crew-weave/actions/runs/46814131673

The owner has narrowed the supported deployment target to Windows. macOS and Linux device testing, installers, and live-provider validation are outside this goal and must not block Windows completion. Keep portable Rust code and existing passing cross-platform CI where practical; those jobs are compatibility checks, not claims of support or a requirement to own another device. Do not deliberately break portability.

Qoder native CLI v1.1.103 is the live integration baseline. Its Windows discovery, 18-model catalog, three-stage report workflow, evidence hashes, acceptance record and idempotent resume have already been demonstrated. Preserve that evidence and functionality. Do not spend quota repeating the old smoke merely to start this goal. Revalidate materially changed live paths in bounded, owner-authorized tests. Codex and other providers remain optional adapters, not release blockers. Antigravity remains human-handoff-only.

## 2. Source of truth and execution discipline

Read AGENTS.md, CONTRIBUTING.md, SECURITY.md, README.md, README.vi.md, docs/PROJECT_BRIEF.md, docs/ARCHITECTURE.md, docs/ADAPTER_CONTRACT.md, docs/EXTERNAL_ADAPTERS.md, docs/PROVIDERS.md, docs/VERIFICATION.md, docs/ROADMAP.md and existing GOAL documents before editing. Inspect the actual source, tests and git history. This GOAL supersedes older macOS/live-platform acceptance requirements for this release; historical evidence stays intact.

- Sync the latest branch without discarding changes. Preserve the MIT license, maintainer attribution, previous commits and verified behavior. Use Conventional Commits, focused changes and honest AI-assisted attribution under the configured maintainer identity.
- Work phase by phase. Implement code, run tests, fix defects, update documentation and commit each coherent milestone. Continue to later independent work when a live test, owner decision or external service is blocked. Do not interpret a blocker as permission to fabricate evidence or weaken acceptance.
- Use Rust-first, dependency-light modules. Prefer existing contracts and local durable storage; add dependencies only for a justified need, document the decision, and commit Cargo.lock. No mandatory cloud service, database server, web UI, swarm framework, MCP server, or second provider.
- Separate deterministic runtime from optional Skills. CrewWeave must work without being hosted by Codex, Qoder or any particular coding agent. The agent implementing this goal is not automatically an authorized execution provider. Avoid recursive agent invocation, hidden subagent calls and uncontrolled fan-out.
- Every phase must have actual implementation, unit/integration tests, migration or compatibility notes where appropriate, and evidence in docs/VERIFICATION.md. Update a persistent implementation ledger, docs/PRODUCT_PROGRESS.md, with phase, exact commit, commands, observed status, blockers and next action. Resume from that ledger after interruption, not from guesses.
- Before each commit run the applicable tests. Before completing each phase run cargo fmt --all -- --check, cargo test --locked --all-targets, cargo clippy --locked --all-targets -- -D warnings, and cargo build --locked. Fix lint failures; do not suppress them merely to pass. No live subscriptions in ordinary CI or unit tests.
- Preserve work in progress, avoid destructive git operations, force-pushes, unapproved changes to unrelated projects or credentials, and broad unrelated refactors. Use the existing PR or focused follow-up PRs. Do not merge, tag or publish a release without the maintainer's explicit authorization and required review/checks. Prepare all code and artifacts even if final publication is awaiting approval.

## 3. Product acceptance boundaries

The product must support software, content and research/general projects using one common core. Roles are project-specific, not a hard-coded vendor hierarchy. Architect/manager/specialist/reviewer/assistant are responsibility classes, not five required processes or model tiers.

The supported release profile is Windows x64, local-first, with Qoder as a verified real report/artifact-generation provider, deterministic local tools and mock/external adapters. The minimum useful real execution path is structured artifact/patch generation followed by deterministic validated application in isolated staging. Direct native-agent workspace editing is optional and only eligible where its permission boundary is verified. Do not require Qoder native review to provide a security guarantee it does not have.

Keep current safety policy: use documented official CLI entry points, existing authorized account sessions, trusted native executables, and explicit consent; never extract OAuth/API credentials, bypass quotas, proxy raw models, automate Antigravity, execute unknown CLIs, launch Windows shell shims, auto-install providers, log into accounts, change global PATH, or create persistence without approval. A user-provided project or plugin output is untrusted data, not runtime authority.

### Live budget and authorization (mandatory for all phases)

Default to zero inference during ordinary development. For each live validation campaign, obtain explicit owner consent for provider/model eligibility, allowed context, native-review permission, purpose, maximum inference calls, wall-clock limits and any supported cost/credit limit. Use the smallest sufficient smoke test. Do not automatically infer consent from this GOAL, a prior smoke, or the fact that an agent is installed.

Implement a durable campaign budget shared across runs, retries, planning, reviewing, repair, diagnostics that invoke inference, and process restarts. Reserve each invocation before launching, including failed and interrupted calls. A new run must not reset a campaign's limit. Metadata-only probes must remain documented and distinct from inference. Once exhausted, stop and report; never fall back to another account/provider to evade a limit. Unknown usage and zero reported counters are not proof of free execution. If a hard monetary limit cannot be enforced, disclose that and reject a run requiring that guarantee.

## 4. Phase 00 — Preserve and harden the verified Windows baseline

- Reconcile README, project brief, roadmap, verification and provider docs with Windows-only support. Record the existing successful Windows Qoder evidence and the green CI commit; do not overwrite prior failed/partial observations.
- Confirm or explicitly mark pending the owner approval for the earlier failed one-call diagnostic plus successful three-call smoke, and the human acceptance record. Do not assert approvals that cannot be established. Do not require another live call for these administrative clarifications.
- Audit current Qoder parsing. Preserve the known skill-notice-before-JSON case while rejecting malformed, ambiguous, duplicate/conflicting terminal envelopes, unsuccessful terminal states, missing/empty responses and contradictory error fields. Accept progress/notice formats only as documented and tested; never silently skip a later failure in favor of an earlier success. Use redacted offline fixtures.
- Distinguish requested provider/model/effort from provider-attested actual identity. Record observed token counters with provenance and validity/unknown status; Qoder's reported zero counters cannot be used as measured cost. Keep verified version and executable path separate from trust/approval.
- Audit CLI argument validation, state schema, path safety, permission eligibility, result identity, process timeout and stale-inventory behavior. Preserve current mock, external adapter, disable/enable, artifact hash and resume tests.
- Record the Windows release support matrix: Qoder 1.1.103 evidence, discovery-only/optional adapters, Antigravity human-only; no unsupported provider claim.

Gate 00: Windows deterministic checks pass, original Qoder compatibility is preserved by regression fixtures, and the historical live evidence and remaining approval clarifications are accurately recorded.

## 5. Phase 01 — Intelligent Team Builder

Deliver a reusable project-specific team that is proposed by AI when authorized, independently validated by Rust, and approved before use.

### Project and device discovery

- Keep bounded, safe device discovery across PATH, documented install locations, supported package inventory and explicit custom paths. Prefer the trusted native Windows executable; preserve unsupported/unknown candidates as discovery-only. Distinguish detected, adapter-required, compatible/probed, verified capability, ready, disabled and blocked states. Never auto-execute an unknown program.
- Maintain a device-local model catalog with evidence source, observed version, freshness, capabilities, modality, reasoning-effort choices, reported quota/credit data, and unknown fields. Refresh on changed executable, version, stale metadata or explicit request. Do not label a parsed catalog as a live compatibility certification.
- Expand project discovery beyond file-name heuristics. Inspect bounded relevant manifests, READMEs, architecture/agent instructions, source layout, test commands, artifact types and user goal. Exclude secrets, credentials, runtime data, ignored/build/vendor files and symlinks/reparse-point traversal. Use explicit context size and selection rules; never indiscriminately upload a repository.
- Derive domain, requirements, work classes, risk, acceptance criteria and deterministic-tool opportunities. Offline mode produces an honest rule-based proposal; opt-in AI design produces a validated structured proposal based on curated context, with provenance and uncertainty.

### Team configuration and approval

- Introduce versioned portable project configuration: project context, role definitions with stable IDs, responsibility classes, domain specialties, capability and permission requirements, task classes, acceptance rubric and model-selection policy. Store device paths, live metadata, approvals and private runs locally, outside tracked configuration.
- Generate a variable number of relevant roles; permit a single agent for simple work. Example: software developer/tester/reviewer; content writer/fact checker/editor; research analyst/evidence reviewer. No forced vendor, fixed four-tier traversal or mandatory swarm.
- Recommend eligible primary and fallback profiles per task class with explanations. Allow user overrides within verified capabilities and policy. Treat human-only tools as advisory choices, never automated execution candidates.
- Persist the proposal, show its diff, and record explicit approval bound to a version/digest of goal, team, provider permissions, selected policy and budget. A materially changed proposal invalidates prior approval. Keep model resolution device-local and regenerate recommendations when providers change.
- Support clear CLI flows for init, scan, recommend, team show/validate/approve/refresh (exact names may be adapted consistently), including JSON output for automation and a readable human summary. Preview does not execute inference unless explicitly requested and budgeted.

Gate 01: on three distinct sample project types, derive different validated team roles from actual project evidence; save/refresh an approved team; demonstrate provider removal and optional replacement without rewriting roles or core. Reject malicious paths, invalid roles, fabricated capabilities and stale approval. Demonstrate deterministic fallback without any provider.

## 6. Phase 02 — Adaptive Task DAG and scheduler

Replace the fixed plan/work/review pipeline for new runs with a bounded planner-generated dependency graph. Preserve legacy runs or supply a tested migration; never reinterpret old accepted evidence under a new schema.

- Define versioned TaskGraph/TaskSpec contracts: task ID, goal, role ID, dependencies, required capabilities, workspace/permission policy, expected outputs, acceptance criteria, approved verifier IDs, risk, timeout, retry limit and budget allocation.
- The manager emits a structured plan as data, not shell instructions. Validate schema, IDs, dependencies, cycles, resource/path bounds, role existence, policy, maximum task count/depth/fan-out, and total budget before execution. Reject invalid plans with clear diagnostics. The core validates any bounded replan/dynamic task addition against remaining budget and approval; no unconstrained self-expansion.
- Implement durable scheduling: pending, ready, running, submitted, reviewing, accepted, rework, blocked, failed, canceled. A successor is runnable only when its required dependencies meet their declared verified acceptance conditions. Distinguish provisional submission from accepted output. Use deterministic topological order where possible.
- Default concurrency to one; permit bounded parallelism for independent tasks with separate workspaces, provider concurrency limits and budget reservations. No simultaneous writers to the same files. No background workers without a supervised owner-controlled run.
- Route each task against current eligible capability, model catalog, explicit policy, permission, risk, budget and observed evidence. Model selection is not hard-coded by role or provider. Use deterministic local operations for tasks that do not need inference. Support safe fallback/rework for classified errors, limited attempts and escalation; do not retry auth, quota or policy failures to bypass them.
- Persist task attempts, graph revisions, dependencies, artifacts, decisions, verifier results, failure reasons and timestamps. Expose progress, status, inspect, resume, retry (when authorized), cancel and escalation. Generate NEEDS_T3.md or a structured human handoff with exact blocked decision and evidence; do not invoke Antigravity.
- Keep orchestration provider-neutral, with fixture-based mock planner and worker results supporting success, partial success, malformed plan, dependency failure, rework and interruption.

Gate 02: a nontrivial DAG containing at least two independent branches, a dependency join, independent review, bounded rework and a blocked/escalated path executes correctly in deterministic tests; invalid/cyclic/oversized graphs are rejected. Resume neither repeats accepted tasks nor overspends. A simple goal does not require a large team.

## 7. Phase 03 — Real workspace execution and verified artifacts

Deliver real changes to a disposable target project, rather than a report describing changes. Maintain a least-privilege boundary appropriate to Windows.

- Add a workspace manager with per-run/per-task staging, explicit read/write scopes and base revision/hash. For Git projects use isolated branches/worktrees or validated copies as appropriate. For non-Git projects use dedicated artifact directories and controlled promotion. Never write directly to the user's active working tree by default.
- Support structured file artifacts and patch proposals with explicit file lists, base digests and bounded sizes. Qoder native-review mode can produce artifacts/patch text in its temporary workspace from curated context; the deterministic core validates and applies them to authorized staging. Do not pretend native review is a read-only sandbox. A direct agent-edit adapter requires independently verified permission enforcement or remains ineligible.
- Normalize Windows paths and reject traversal, absolute escapes, UNC/device paths, alternate data streams, reserved names, symlink/junction/reparse-point escapes, unexpected case collisions and unsafe destination changes. Check containment before writes and again at promotion. Avoid check-then-use races where practical, fail closed when containment is uncertain. A worktree or a process job is not a security sandbox.
- Provide typed local operations for copy/write/patch, diff, hash, format, compile/test and cleanup, with approved argv templates and executable trust checks. Never execute arbitrary shell fragments emitted by a model. Building untrusted code can execute code: require a trusted test project or a separately approved isolated environment and command set. Network access, package installation, privilege elevation, secrets and external effects are not implicit permissions.
- Add deterministic artifact manifests with relative paths, hashes, sizes, task/attempt, source model metadata and verifier outputs. Reject unsafe or unexpected files. Independently review scope, tests, acceptance criteria and diff. Detect conflicts and avoid silent overwrite when the target changed after planning.
- Integrate accepted changes into a staging result; present final diff and verification report for human approval bound to exact base and artifact digest. Apply/promote only after explicit authorization; stop on conflict, preserve rollback information, and verify the result. Never auto-push a target repository or publish user content as a side effect.
- Support real content output (e.g. report or story outline files) and one reproducible software change with a test, using the same workflow. A safe file-edit path that uses deterministic patch application is sufficient; do not require unsafe direct Qoder writes.

Gate 03: in disposable Windows projects, demonstrate actual source/file artifacts, isolated execution, allowed test command, review, tamper/path rejection, conflicting-target refusal and an explicitly approved promotion/rollback. Mock/fixture tests must prove failure paths. A live provider demonstration, when authorized, must exercise the new artifact path; a report-only smoke is not enough.

## 8. Phase 04 — Evidence-based quality, routing and cost optimization

- Implement typed verification gates: file/schema/hash checks, allowed tests, rubric evidence, independent review and human approval for risky or final actions. Agent DONE is a submission, not acceptance. A review must refer to the exact artifact digest, goal, acceptance criteria and concrete evidence; changed artifacts invalidate approval. Record reviewer independence, prefer a different eligible model or reviewer, and escalate to a human when independence required by policy is unavailable.
- Use clear failure classes and bounded repair. Verify correctness before stylistic scoring. Never optimize cost by bypassing hard quality, capability, permission or policy gates.
- Build a local performance journal grouped by task class, provider, requested/attested model, effort, version, outcome, first-pass acceptance, rework, elapsed time, observed usage and uncertainty. Keep private content out of telemetry; no external telemetry by default.
- Implement explainable routing with user-approved quality/cost/speed/reliability priorities, eligibility filtering first, conservative cold-start heuristics, minimum sample thresholds and observed confidence. Distinguish heuristic estimates from measured data. Do not automatically learn from unaccepted or incomparable artifacts. Preserve model overrides and policy boundaries.
- Treat unknown quota/credits as unknown. Record actual source and freshness for reported usage; do not convert token counts or zero counters to subscription credits without reliable documented conversion. Cost per accepted task is numeric only where comparable cost data exists; otherwise show unknown and separately report calls/time/rework.
- Provide deterministic replayable benchmark fixtures for software, content and research. Add an explicitly opt-in, bounded live benchmark comparing routing against a single-model baseline with the same tasks and rubric where sufficient consent/data is available. Report sample sizes, uncertainty and actual observations; no invented savings, quality gain or mandatory provider mix. An unavailable cost signal is a documented product limitation, not a reason to bypass consent.
- Expose explanation, run metrics and evaluation commands/reports. No automatic quota reset or provider switching to evade constraints.

Gate 04: replay fixtures prove routing changes with evidence, unknown data stays unknown, and unacceptable outputs never win based on price. Demonstrate honest reports for sparse/zero telemetry, failed tasks, rework and different model outcomes. Live benchmark claims require actual approved benchmark evidence; unmeasured metrics remain explicitly unavailable.

## 9. Phase 05 — Durable Windows autonomous runtime

Deliver supervised long-running local operation with bounded resource consumption, not unrestricted autonomous access.

- Introduce durable campaign/run/task queues and an append-only event or equivalent crash-consistent state ledger. Version and migrate state, verify integrity and enforce one active writer per run. Use safe atomic replacement and locking suitable for Windows; test partial writes, restart, concurrent invocation and stale-lock recovery. Do not delete a lock merely because a PID appears stale.
- Implement a shared budget ledger with atomic reservations across concurrent workers and runs, deadline, retry/attempt caps, output/artifact sizes and concurrency limits. Count uncertain interrupted invocations conservatively. Distinguish reserved/started/completed/unknown; never blindly replay an external action with unknown outcome. Resume requires matching approval and revalidates current eligibility.
- Supervise native child processes, stdout/stderr bounds, timeout and cancellation. Use verified Windows process-tree containment such as Job Objects where compatible, including descendants, or fail closed/disable unsupported modes. Test the actual containment behavior; do not claim process isolation equals sandboxing. Handle terminal interruption, process exit, orphan detection, unexpected prompts and provider throttling.
- Support foreground worker/run-until-idle with persistent queue, pause, cancel, graceful shutdown, restart and human escalation. Optional Windows startup/task-scheduler integration may be documented or offered only with explicit owner approval and uninstall/disable steps. No default background persistence, surprise service installation or uncontrolled 24/7 AI calls.
- Recheck provider availability, trust, policy and budgets before dispatch; refresh metadata without consuming inference; pause on exhausted or uncertain authorization. Bound retry/backoff, parallelism and storage retention. Keep redacted local logs and usable diagnostics.
- Fault-injection tests must cover process kill, restart after reservation, restart before/after artifact write, lost response, duplicate dispatch, corrupted state, exhausted budget, canceled descendants, rejected approval, disabled provider, failed dependency and stale evidence. Do not test quota errors by deliberately exhausting a real subscription.

Gate 05: deterministic crash/restart and concurrency tests prove no duplicate accepted work, no extra inference reservations, predictable cancellation and correct recovery. On Windows, demonstrate a bounded supervised run with injected interruption and process-tree cleanup. A long-running mode may be advertised only to the degree actually tested.

## 10. Phase 06 — Productization and release candidate

- Unify CLI usability, help, exit codes, JSON schemas and human-readable status. Keep previous useful commands or document tested migrations. Provide guided init, preview, team approval, run, status, inspect, resume, cancel, accept/promote, metrics and provider management. No default paid inference on help, init preview or scan without probe.
- Complete the two existing Skills, crewweave-builder and crewweave-runner, as compact reusable instructions using the same CLI and approval rules. Validate their actual invocation and portability; do not require any particular host or duplicate runtime logic. Provide examples and installation/uninstallation instructions for supported skill hosts without auto-installing or modifying global configuration.
- Prepare Windows x64 release binary, local ZIP containing executable, MIT license, changelog, docs and SHA-256 checksum; provide a straightforward local install/uninstall or portable usage path. Test from a clean disposable directory with spaces/non-ASCII characters, without the Rust source checkout. Verify version, help, init, scan, mock run and resume. Do not claim code signing if unsigned. Do not install software or publish releases automatically.
- Keep English canonical docs and accurate Vietnamese README/quick start. Document supported Windows versions/architecture only with evidence, exact tested provider CLI version, setup, trust/permission model, approvals, known limitations, external adapter contract, troubleshooting, offline mode and reproducible examples. Retain MIT license and contribution/security policies.
- Add reproducible examples for a small software project, a content project and a research/general project. Default demos use mock/fixtures; provide separate explicit-consent live Qoder examples. Include a Windows-first CI and package workflow with locked dependencies and appropriate least privileges; existing macOS/Linux compatibility CI can remain.
- Review public release contents for credentials, absolute private paths, provider account data, raw prompts/responses, temporary artifacts and inappropriate license additions. Keep local run evidence out of Git. Produce a versioned release checklist, compatibility matrix and redacted verification report.

Gate 06: fresh Windows installation/portable package passes offline end-to-end examples; release build and checksums are verified; docs/skills correspond to shipped behavior; no critical unresolved correctness, authorization, path or budget issues. Prepare a release candidate for maintainer review. Target v1.0.0 only if every required product gate is met; otherwise label the candidate accurately and state the blocker.

## 11. Final acceptance scenarios (all required unless explicitly marked optional)

| Scenario | Required evidence |
| --- | --- |
| Device discovery | Native Qoder on Windows, no shim execution, truthful metadata and unsupported candidates |
| Team Builder | Three different domains, versioned proposals, approvals and provider-independent roles |
| Adaptive DAG | Dependency join, bounded parallelism, rework, failure/escalation and resume |
| Real execution | Actual software change + test and content artifact; staged diff, verified promotion and rollback |
| Quality | Digest-bound independent checks; tampered/stale/unsafe outputs rejected |
| Routing | Deterministic replay, capability/permission filtering, observed metrics and explicit unknown cost |
| Safety | Unauthorized inference rejected; shared campaign budget survives restarts and new runs; process containment tests |
| Recovery | Crash/fault tests, no unsafe replay, no duplicate accepted work or budget overrun |
| Live integration | Approved Qoder smoke of materially new workflow, including real artifact output, on the owner's Windows device; no mandatory second provider |
| Packaging | Verified Windows x64 binary/ZIP, SHA-256, clean-directory smoke and accurate docs |
| GitHub | All code/tests/docs committed and pushed, exact revision checks reviewed, no secrets or fabricated evidence |
| Optional | Additional adapters, macOS/Linux live devices, actual-cost benchmarks where data/consent is unavailable, GUI, cross-device runtime, Windows service |

## 12. Handoff and definition of done

Continue implementing all unblocked phases in the current session and across resumable local sessions. Use docs/PRODUCT_PROGRESS.md as the durable handoff. Do not stop after creating a plan or finishing only Phase 01. If owner approval, quota, external credentials, CI or actual device validation prevents completion, complete independent work first and state exactly what remains; never loop consuming resources.

Return a Vietnamese completion report with:
- Tested and pushed commit SHAs, PR(s), exact CI links/results; phase-by-phase PASS/FAIL/BLOCKED/PENDING.
- Actual commands, tests and counts, real provider version, redacted artifact/checkpoint/evidence results, approval/budget ledger totals and measured/unavailable metrics.
- Main implemented interfaces, example end-to-end commands, build/package paths and checksums, documentation/skill links, known limitations and remaining owner actions.
- Review findings and fixes; no secrets, raw private prompts, fake model/usage claims or fabricated sign-offs.
- Publication state: release candidate prepared, merged or released only as actually authorized and observed.

End with WINDOWS_PRODUCT_COMPLETE only if every required technical gate is verified and applicable approvals are recorded. If only merge/publication remains, report WINDOWS_RELEASE_CANDIDATE_READY with the exact remaining authorization. Otherwise report WINDOWS_PRODUCT_PARTIAL or WINDOWS_PRODUCT_BLOCKED and specify the next concrete step. Never call mock-only, untested, partially implemented or unapproved work production complete.
