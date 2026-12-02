# CrewWeave — Integrated Project Completion Plan

**Status:** Active planning baseline after owner-authorized integration of PR #1; implementation and acceptance pending.
**Date:** 2026-12-02.
**Repository:** https://github.com/nmtuong97/crew-weave
**Development base:** main, [0900bc8](https://github.com/nmtuong97/crew-weave/commit/0900bc83506e578c8234e9e38affea464e05a55e245481a171eb4aa41b8fdce3) or a verified newer descendant.
**Merged PR:** [#1](https://github.com/nmtuong97/crew-weave/pull/1).
**First supported platform:** Windows x64 (x86_64-pc-windows-msvc); Rust-first, local-first, MIT.
**Product principle:** Single Agent First, Multi-Agent When Needed; Evidence First; Learning by Experience.

## 1. Executive decision (Tiếng Việt)

PR #1 đã được đưa vào main theo yêu cầu của maintainer để thống nhất mã nguồn và toàn bộ đặc tả. Đây là nền tảng phát triển, **không phải nghiệm thu production**. Merge không đóng bất kỳ lỗi an toàn nào và không cấp quyền chạy live benchmark.

CrewWeave hướng tới Adaptive AI Workforce Engine: sử dụng một coding agent khi đủ, mở rộng nhiều vai trò/agent khi có lợi; hiểu năng lực từng model, tối ưu cách giao việc, thinking và chi phí, kiểm chứng kết quả thật và học kinh nghiệm qua các round.

Bốn đặc tả mới ADEL, MBC, ARE, FEM đã thống nhất trên main nhưng chưa triển khai. Nền tảng kỹ thuật có discovery, adapter, gateway, DAG, budget, staging, journal, queue và packaging; còn các lỗi tích hợp quan trọng khiến chưa thể tin cậy vận hành production.

Thứ tự thực hiện: xác lập baseline và hợp đồng dùng chung → đóng lỗi quyền hạn, ngân sách, Windows/runtime và artifact → hoàn thiện chất lượng, journal và planning → FEM (Solo trước) → ARE → ADEL → MBC → tích hợp team/routing thích nghi → chạy bền vững → kiểm định hiệu quả và đóng gói. Không triển khai học tự động trên journal chưa đáng tin cậy. Không benchmark hàng loạt theo mặc định. Không tạo bốn execution engine hoặc bắt buộc gọi AI ở mỗi tầng.

Mỗi bước phải có code hoạt động qua production entrypoint, regression tests, evidence, commit và báo cáo. Khi vướng quyền, thiết bị hoặc quota, tiếp tục các bước độc lập có thể làm được; ghi rõ blocker, không tự nới quyền hoặc giả lập kết quả. Chỉ công bố hoàn thành sau independent review và acceptance thực tế.

## 2. Authority and source of truth

Read AGENTS.md, CONTRIBUTING.md, SECURITY.md, README.md, README.vi.md and these documents before implementation:

| Document | Responsibility |
| --- | --- |
| [Project brief](PROJECT_BRIEF.md), [Architecture](ARCHITECTURE.md), [Adapter contract](ADAPTER_CONTRACT.md) | Stable product intent, provider-neutral contracts and engineering boundaries. |
| [Windows product completion GOAL](WINDOWS_PRODUCT_COMPLETION_GOAL.md) | Original required Windows phases 00–06 and release acceptance; historical branch reference is now main. |
| [Verification](VERIFICATION.md), [Product progress](PRODUCT_PROGRESS.md), [Hardening progress](PRODUCTION_HARDENING_PROGRESS.md) | Historical implementation/evidence claims, not independent approval. |
| [ADEL](ADAPTIVE_DELEGATION_EXPERIENCE_LEARNING.md) | Proposed P1-09 / IT-26–40: compact verified learning. |
| [MBC](MODEL_BENCHMARK_CALIBRATION.md) | Proposed P1-10 / IT-41–54: optional setup benchmark and calibration. |
| [ARE](ADAPTIVE_REASONING_EFFORT.md) | Proposed P1-11 / IT-55–66: adaptive effort and handoff. |
| [FEM](FLEXIBLE_EXECUTION_MODES.md) | Proposed P1-12 / IT-67–78: execution topology and single-harness modes. |
| This plan | Dependency-ordered execution, consolidated review dispositions, milestones and overall completion definition. |

Use this plan for sequencing and the current branch baseline. Preserve the original Master GOAL's core safety/release requirements and the detailed extension specifications; do not silently rewrite acceptance IDs. A design decision is not authority for paid inference, running untrusted code, data transfer, new provider accounts, merge of future PRs or release publication. Human-approved policy and provider terms override all advice.

Two delivery levels:
- **Core Windows completion:** original Master GOAL, all core independent-review findings closed, IT-01–25, verified Windows Qoder end-to-end and release checks. A core-only release candidate may be proposed to the owner without waiting for optional live economic comparisons or additional adapters, but must not claim the four new designs are implemented.
- **Full adaptive product completion (target of this plan):** core plus functional FEM, ARE, ADEL, MBC and their integration across eligible modes, IT-01–78 dispositioned, real support claims scoped to tested harnesses, and truthful evaluation. Distinguish completed functionality from pending live comparative efficacy. The owner separately decides release scope and publication.

First Windows baseline uses one supported real harness (Qoder), mock and trusted external fixtures; Codex is an optional existing adapter to validate. Claude Code and GitHub Copilot are separately planned adapter extensions, not currently supported native adapters and not mandatory for the initial Windows product. Additional OSes, GUI, cross-device execution, native orchestration that cannot be bounded, enterprise control plane and default background service remain out of scope unless owner expands scope. A supervised persistent foreground queue is the intended long-running runtime.

## 3. Post-merge technical assessment

### 3.1 Verified repository facts

- PR #1 merged as 0900bc8. Before merge, PR head ba185bf contained the same runtime source as the independently reviewed b769615, with two documentation commits after that review.
- Main before integration: c10624c. The conflict-resolution merge 9450cbf reconciled ROADMAP and ADEL, retained MBC/ARE/FEM documents, and preserved all non-documentation blobs of the PR. Final merge tree was verified equal to the reconciled tree. No runtime fixes were made during merge.
- [Prior PR CI 46843404944](https://github.com/nmtuong97/crew-weave/actions/runs/46843404944) succeeded at ba185bf. [Post-merge CI 46856543577](https://github.com/nmtuong97/crew-weave/actions/runs/46856543577) was queued at initial verification; inspect its actual final conclusion rather than assume success.
- [Verification history](VERIFICATION.md) records Windows Qoder v1.1.103 discovery of 18 models, owner-authorized sequential and DAG report runs, bounded calls and resume. Preserve the original evidence, including failures. Latest recorded hardening run 18ed5fc337121320-ac-4 used 2/3 calls and separately staged a bundle after acceptance. It does not establish that those promoted bytes were the reviewed worker artifact. Qoder's reported zero usage is unmeasured, not free.
- Last independent code review at b769615: CHANGES_REQUESTED. Of 18 original findings, 1 verified fixed, 15 partial, 2 still open; six new findings. IT-01–25: 7 PASS, 16 PARTIAL, 2 FAIL. Implementation ledgers mark many items FIXED/PASS, but those are historical developer claims and not closure evidence. Do not reuse their remapped IDs as canonical.
- This assessment used GitHub state, source and historical review evidence. No new Windows device execution, live inference, independent full code audit or benchmark took place during plan creation.

### 3.2 Product capability maturity

| Area | Baseline | Required next result |
| --- | --- | --- |
| Discovery and adapters | Native Qoder evidence, Codex implementation, external fixtures, human-only AGY | Accurate per-profile capability/effort/identity metadata and safe eligibility. |
| Gateway and approvals | Implemented, partial | Complete canonical scope, durable atomic reservation/intent and no bypass. |
| Planner/DAG/team | Templates, validation and AI helper functions | AI planner/replan connected to authorized production path; deterministic simple path. |
| Staging and verifiers | Functional examples, serious safety/provenance gaps | Immutable attempt and integration artifacts, strict review and crash-safe promotion. |
| Journal/routing | Implemented, inaccurate acceptance attribution | Authoritative outcomes and comparable metrics; hard quality floor. |
| Process/queue/recovery | Partial Windows containment and state | Active cancel, descendant cleanup, restart reconciliation and no duplicate dispatch. |
| Packaging | Existing scripts and CI smoke | Exact candidate, verified package, exit-code and full clean-directory acceptance. |
| FEM/ARE/ADEL/MBC | Design | Production integration and IT-26–78, with optional inference and bounded defaults. |
| Business value | Hypothesis | Demonstrate quality, cost/accepted task and reduced supervision versus direct CLI. |

## 4. Consolidated review closure register

The following IDs are the **original Independent Review numbering**, not the remapped rows in the historical hardening ledger. Start all unresolved rows at the last independent status. Reproduce on the current baseline, fix with narrow regression tests, and require independent verification. A new finding should receive a distinct ID, never replace another.

| ID | Last independent status | Required closure / main code area | Stage |
| --- | --- | --- | --- |
| P0-01 | PARTIAL | Shared campaign policy/cap identity, monotonic validated reservation transitions, unknown outcomes, no reset across runs. gateway.rs, budget.rs | S01–S02 |
| P0-02 | PARTIAL | Bind real context, graph, team, allowed models/efforts, executable identity, verifier/review policy, actual campaign cap, timeout and permissions to canonical approval. gateway.rs, team.rs, main.rs | S01 |
| P0-03 | STILL_OPEN | No accepted-run restage/promotion bypass. Exact immutable attempt, integration, verifier and review digests, mandatory gate set and acceptance binding. workspace.rs, dag.rs | S03–S04 |
| P0-04 | PARTIAL | Durable transactional promotion AND rollback, per-operation before/after recovery, project-wide lock, preserve concurrent user changes. workspace.rs | S03 |
| P0-05 | PARTIAL | Central Windows path policy and safe handle-based access, ancestors/reparse points, aliases/reserved names/collisions and TOCTOU fail-closed. path_policy.rs, store.rs, workspace.rs | S03 |
| P1-01 | PARTIAL | Canonical team source, curated redacted context, separately approved AI design, actual recommendation path and offline fallback. team.rs, project.rs, main.rs | S05 |
| P1-02 | STILL_OPEN | Approved live AI planner and bounded replan actually drive validated DAG; not just unused functions/templates. dag.rs, main.rs | S05 |
| P1-03 | PARTIAL | Actual dispatch eligibility and permission/capability/model/effort filtering, revalidate disablement/trust on resume; unified gateway for all inference. gateway.rs, router.rs, dag.rs | S01, S05 |
| P1-04 | PARTIAL | Strict structured verdict bound to full contributing artifact set, reviewer independence, required verification, real rework and transitive invalidation. dag.rs, workspace.rs | S04 |
| P1-05 | PARTIAL | Never journal Accepted before true acceptance; idempotent authoritative events including errors, comparable scoped metrics, real evaluation and measured routing. journal.rs, router.rs, runtime.rs, dag.rs | S04, S10 |
| P1-06 | PARTIAL | Durable lock/queue/state/events, active cancellation, restart reconciliation and no incomplete successful exit. ledger.rs, store.rs, dag.rs, main.rs | S02, S11 |
| P1-07 | PARTIAL | Windows process containment from launch, robust handle inheritance/cleanup and actual descendant liveness tests. process.rs | S02 |
| P1-08 | PARTIAL | Integrated real software and content artifact workflow, exact staged snapshot and approved verifiers; no separate manual-bundle success demonstration. workspace.rs, dag.rs | S03–S04 |
| M01 | PARTIAL | Strict Qoder terminal parser, known notice allowlist, duplicate/ambiguous/conflicting/schema-invalid envelope rejection. adapters/qoder.rs | S02 |
| M02 | VERIFIED_FIXED | Preserve requested/attested model and usage provenance; zero/unknown not measured cost. Regression-test, do not reopen without evidence. | S02, S10 |
| M03 | PARTIAL | Clamp per-task timeout, attempts and budgets; scope metrics by class/version/effort; hard quality floor. dag.rs, journal.rs, router.rs | S01–S04, S10 |
| M04 | PARTIAL | Windows x64 packaging, exact exit checks, manifest allowlist/checksum verification, real clean-directory smoke and docs. | S12 |
| N01 | PARTIAL | No misleading PASS/no-op tests, unchecked production panic paths or stale docs; exact evidence commits, accurate ledgers. | All stages |
| NEW-01 | OPEN (P0) | Typed cargo/build/test still runs code; authorize exact trusted executable/argv/environment/snapshot and safe test environment; fail closed. | S03–S04 |
| NEW-02 | OPEN (P0) | Durable intent/outcome write failures ignored. Persist before launch; reconcile uncertain outcomes; never report false success. | S02 |
| NEW-03 | OPEN (P1) | Windows parallel inherited pipe/handle contamination; restrict inheritance/serialize safe spawn, RAII cleanup and termination checks. | S02 |
| NEW-04 | OPEN (P1) | Incomplete/pending DAG reported success, queue marked Completed; explicit state machine and terminal status. | S02, S05 |
| NEW-05 | OPEN (P1) | Mutable run bundle/staged tree inconsistency; per-attempt immutable manifest and aggregate staged snapshot. | S03–S04 |
| NEW-06 | OPEN (P2) | Packaging copies broad directories and smoke fails to assert each result; allowlisted release contents and checks. | S12 |

Recheck source at the new working commit before edits. The independent review is historical, not a fresh exhaustive exploit reproduction. In particular do not claim the stored campaign cap was exceeded merely because policy mismatch existed; prove the real invariants with regression tests.

## 5. Shared target architecture and invariants

~~~mermaid
flowchart TD
    H[Owner goal and policy] --> D[Discovery and eligible model registry]
    D --> F[FEM mode and selected scope]
    F --> M[Optional approved MBC calibration]
    M --> P[Deterministic solo or validated team planner]
    P --> R[Eligible model router]
    K[Shared model knowledge] --> R
    R --> A[ADEL instruction compiler]
    K --> A
    A --> E[ARE effort envelope and controller]
    E --> G[Unified authorization and reservation gateway]
    G --> W[Bounded adapter execution]
    W --> V[Immutable staging and required verifiers / review]
    V --> O[Authoritative outcome and acceptance]
    V -->|Authorized repair or replan| E
    O --> J[Durable evidence journal]
    J --> L[Deterministic experience processing]
    L --> K
    M --> K
~~~

The diagram is conceptual, not a fixed sequence of additional model calls. MBC may be skipped; selection and effort may be resolved jointly before the final ADEL render. When model or effort changes, recompile the appropriate bounded playbook for the new authorized attempt. Use a deterministic controller unless actual semantic planning/curation is needed and approved.

Use four shared logical sources of truth:
1. **Model Registry:** harness, provider, requested/attested identity, version, effort capabilities/order, trust, availability, freshness, unknown states.
2. **Execution Policy:** versioned canonical scope, goal, team/graph, mode, model/effort allowlists and pin, data, permissions, verifier policy, budget and limits.
3. **Evidence Journal:** immutable attempt identities, exact request/artifact/verifier/review/acceptance references, durable intent and actual outcomes. Budget and queue state use transactional core storage, not ad-hoc copies of authority.
4. **Model Knowledge Store:** calibration and operational experience, differentiated source provenance, bounded advisory rules. Never authorizes execution.

Core invariants across every entrypoint (legacy, DAG, queue, planner, benchmark, curator, external adapter):
- Discovery is not permission. Preview, default init/scan, mock tests and package smoke invoke no inference.
- All actual inference dispatches use the same gateway. Reserve a durable call slot and intent before launch; no launch when persistence fails. Record uncertain outcomes conservatively; no blind replay or budget reset. Outer CLI dispatch count is not necessarily provider inference count.
- Human-approved scope cannot be widened by an agent, playbook, fallback, planner or mode transition. Unknown/unsupported capability, effort or identity guarantees fail closed where required. No quota/credential/provider-policy bypass; never auto-invoke Antigravity.
- Submission, verified, reviewed, accepted, promoted, failed, blocked, canceled and unknown are distinct. Only exact accepted artifact bytes may be promoted, under separate digest-bound human approval. Never infer acceptance from a CLI exit code or model self-report.
- Runtime writes only in approved safe paths. No direct active-worktree mutation by default; executable trust, permission, path identity and exact staged snapshot verified. Job Objects/worktrees are not security sandboxes.
- Required independent review and verifier set remain unchanged across solo/team, retry and native orchestration. No self-approval.
- No agent-managed recursive CLI, unbounded task expansion, arbitrary command from model, secret export, automatic persistence/service or unapproved external effects.
- Learning can change advice, not authority. Keep private state local and redacted; local-first does not mean inference remains offline.

## 6. Execution rules for implementing agents

Work in focused follow-up branches from latest main; keep main synchronized without force-push or destructive reset. Preserve uncommitted user work. Inspect existing code and reuse contracts; no broad rewrite merely to create a new module. Each milestone is a reviewable PR or coherent commit series. Future merges require actual maintainer approval and applicable review/checks. No tag/release/upload of user project artifacts without authorization.

At each step:
1. Read this plan and relevant detailed specification; inspect actual current source and current test state.
2. Add or update a regression that fails for the old unsafe/missing behavior; use disposable synthetic fixtures and fake adapters, not real quota.
3. Implement the smallest coherent change across actual production entrypoints; validate migration or explicit rejection of old incompatible state.
4. Run focused tests, then full locked QA. Fix root causes, not assertions or lint by suppression.
5. Inspect diff for secrets, privacy, path/process safety, unchecked panics, misleading tests, backward compatibility and unrelated changes.
6. Commit with Conventional Commits; update durable progress with exact source commit, actual commands/outcomes, evidence paths, finding/IT IDs, risks and next action.
7. Separate reviewer verifies invariants, negative tests and runtime connection. Do not mark an item verified based on author report or green CI alone.

Canonical offline QA:
~~~sh
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
~~~
Use the existing Rust toolchain and locked dependencies. Record toolchain and target. Windows-specific tests must run on Windows, not be silently inferred from Linux/macOS. Keep cross-platform compatibility CI where practical; Windows x64 alone is the supported release target. If commands are unavailable, record NOT_RUN/BLOCKED and what evidence exists.

No live provider calls during default development. Existing authorized historical live runs are evidence, not standing authorization. At a live gate present exact purpose, models, efforts, fixture/context, executable/permission/verification scope, max outer calls including review/repair/curation, time/concurrency and known/unknown usage/cost. Obtain explicit owner consent, reserve from shared campaign and stop at the cap. Do not deliberately exhaust quota to test failures.

## 7. Step-by-step delivery plan

Stage IDs below describe dependency order, not promised dates. Within a stage implement each numbered item and meet its gate before enabling dependent live behavior. Offline contracts/fixtures may be developed in parallel if no weaker production path is activated.

### S00 — Consolidate baseline and acceptance ledger

Depends on: merged main. Original phases 00–06, N01.

- S00.1 Verify Git HEAD, merged PR, file tree and latest exact-revision CI; inspect local Windows workspace status before sync. Preserve old evidence and known failures.
- S00.2 Read all specifications. Reconcile historical branch references, review ID mapping and contradictions in README/ledgers. Treat historical PASS/FIXED as author claims; canonical statuses in section 4 supersede them for independent disposition.
- S00.3 Run full locked QA on baseline and inventory actual CLI, runtime commands, modules, test names and coverage. Record missing tools and test failures, no unapproved live work.
- S00.4 Establish completion ledger: all 24 original+new review findings (including one verified), IT-01–78 and master gates 00–06; mark NOT_RUN, PARTIAL, FAIL, BLOCKED, VERIFIED_PASS with evidence. Do not treat 78 listed criteria as 78 passing tests. Record dependency graph and phase owner/reviewer.
- S00.5 Baseline acceptance: capture direct well-configured CLI workflow definition, current mock happy path and package evidence; define deterministic task fixtures for later comparisons. No live call needed.

**Gate S00:** exact baseline and build/test status recorded; ledger and source-of-truth links usable; unresolved findings explicitly open; no accidental inference. If post-merge CI fails, fix or record blocked before relying on it.

### S01 — Canonical contracts, authorization and eligibility

Depends on S00. P0-01/P0-02/P1-03/M03; IT-01/02/05/07.

- S01.1 Inventory all entrypoints that can invoke adapter, execute local verifier or mutate workspace; route through common checked boundaries. Remove or deprecate insecure compatibility paths with tested migrations.
- S01.2 Introduce versioned ExecutionScope and canonical digest; bind exact goal, curated context manifest, team and approved graph (or explicitly limited planning proposal followed by graph approval), harness/executable fingerprint, requested/allowed actual model identity, effort, permissions, allowed paths, verifier/reviewer policy, run and actual campaign caps, limits and data scope. Separate team-design, planning, benchmark, project execution and promotion approvals.
- S01.3 Reject changed/stale scope, graph, context or verifier authorization, including resume; validate actual selected profile against current trusted inventory and disabled state. Owner review of proposed scope must be inspectable, no temporary team silently overwrites prior approval.
- S01.4 Define shared profile metadata with per-model effort support/order/provenance, explicit unknowns, native session/agent control capability and permission lattice. Validate model/effort against adapter-specific evidence, not a global string whitelist.
- S01.5 Define hard limits and inheritance: deadlines, timeout clamp, max attempts, context/output bounds, run/task allocations and protected review capacity. Distinguish outer dispatch caps from unobservable internal usage.

**Gate S01:** fake subprocess counter remains zero before approval, on tampered scope/graph, disabled/untrusted/unsupported profile or denied capability; valid narrow scope can dispatch only through gateway; approval/identity/effort changes handled explicitly. Do not enable live new paths before S02–S04.

### S02 — Durable budget, intent, state, cancellation and Windows process safety

Depends on S01 contracts. P0-01/P1-06/P1-07/M01/M02/M03/NEW-02/03/04; IT-03/04/17–19/23/24.

- S02.1 Validate campaign schema/ID/immutable cap and reservation identity/transitions; reject conflicting caps, enforce run and task cap separately, persist reservation/intent before launch. Include all attempts, failed, interrupted and uncertain outcomes. Reconcile unknown states explicitly; no counter reset.
- S02.2 Make journal/event writes durable, idempotent and concurrency-safe. On persistence failure before launch, no subprocess; after launch, mark uncertain and block acceptance until reconciled. Fault-inject before/after every persistence boundary.
- S02.3 Implement ownership-aware locks with nonce/process identity and safe stale recovery. Do not remove locks on inaccessible PID or malformed content without proof; prevent old owner dropping new lock. Validate loaded state, graph and references; version migrations.
- S02.4 Make queue claims atomic and recovery-aware with bound run/campaign identity; distinguish completed, awaiting human, paused, blocked, canceled and interrupted. Active cancel uses durable cancellation request/token reaching actual gateway/process, not a command waiting for the runner lock.
- S02.5 Verify Win32 suspended launch + Job Object assignment before resume, fail closed on errors; address pre-assignment parent-crash window with supported containment approach, restrict handle inheritance (explicit handle list or proven safe serialization), ensure RAII of pipes/handles and checked termination/wait. Supervise metadata probes as applicable. Test real descendant PID liveness after timeout/cancel, concurrent processes, large output and launch failure. Not a sandbox.
- S02.6 Harden Qoder parser using documented/versioned/redacted fixtures: exact known notices, strict terminal envelope/type/subtype, duplicate key and conflicting terminal/response/error rejection, malformed/truncated/empty/session/usage type checks. Preserve existing M02 model and usage provenance. No live diagnostic merely to test parser.

**Gate S02:** shared reservation cap holds across threads/runs/restart, interrupted/unknown outcomes never silently replay, no false Completed, actual CLI cancellation and Windows process-tree cleanup verified, valid parser fixtures preserved and malicious/ambiguous rejected. Persistence-failure and stale-lock regressions pass.

### S03 — Windows workspace containment and transactional changes

Depends on S01–S02. P0-03/P0-04/P0-05/P1-08/NEW-01/NEW-05; IT-10–15.

- S03.1 Centralize path resolution and I/O, reject traversal, UNC/device/ADS, invalid/reserved names (including relevant Windows aliases), unexpected case/Unicode/short-name collisions, symlinks/junctions/reparse ancestors. Use handle-based no-follow/identity-safe access where needed; if containment cannot be established, fail closed. Cover root/store/stage/read/write/copy/promote/rollback paths, not just output filename checks.
- S03.2 Define immutable base snapshot, per-task/attempt artifact manifest (spec/scope/base/file hashes and sizes), aggregate integration tree and conflict handling. Validate incoming identities; do not overwrite claimed identity to make an invalid bundle appear legitimate. No unrestricted default output scope.
- S03.3 Integrate actual structured worker artifacts into staged project, deterministic merge and full relevant-tree snapshot. Ensure verifier/review sees exactly the tree later promoted. Multiple workers must not mutate/recopy a shared staging tree in ways that invalidate evidence. Never silently skip required files.
- S03.4 Design project-wide promotion transaction with durable write-ahead intent, before/after hashes, immutable snapshots, per-operation revalidation and recovery of mutation-before-checkpoint and commit-before-record windows. Recover based on actual before/after state, not an applied flag alone. Preserve user edits and stop on conflicts.
- S03.5 Make rollback equally transactional and recovery-safe. Add explicit inspect/recover CLI, repeated-promote protection and crash-injection matrix; reject stale base, changed artifact, concurrent run and external modifications. No destructive reset.
- S03.6 Bind typed verifier authorization to trusted executable identity, exact argv/environment/timeout/network/working directory and approved staged snapshot. Building generated code can execute code; require authorized trusted disposable fixture or separately approved isolation. Remove arbitrary argv/basename-only execution paths. Never equate cwd, Git worktree or Job Object with security sandbox.

**Gate S03:** Windows adversarial path/race fixtures and transaction faults pass; software/content staged artifacts are isolated; recovery and rollback preserve edits; unauthorized verifier/code execution blocked. Artifact promotion remains unavailable until S04 quality binding.

### S04 — Evidence-based acceptance, real artifact pipeline and truthful journal

Depends on S03. P0-03/P1-04/P1-05/P1-08/M03/NEW-01/NEW-05; IT-08/09/10/12/15/16/20/22.

- S04.1 Define immutable attempt outcome and acceptance state transitions. Required verifier set, task rubric, exact integrated artifact digest, reviewer verdict and identity, scope/base and acceptance record all bound together. Hash integrity alone is not quality.
- S04.2 Strict typed PASS/REWORK/REJECT/ESCALATE (and appropriate blocked status); reject missing/invalid/ambiguous verdict, stale or partial digest, incomplete required gates. Reviewer sees actual contributing artifacts and verifier results, not just a join summary. Verify independence against every contributor when required; unavailable reviewer -> human or blocked, never fake independent review.
- S04.3 Integrate bounded rework of actual upstream author/task, invalidate dependent artifacts/reviews/acceptance transitively, enforce attempt budgets, disallow impossible dependency-gate deadlocks. Verify malformed artifact output cannot fall through to report success.
- S04.4 Promote only the exact accepted immutable integration manifest under separate human approval. CLI external bundle staging is untrusted input with full new verification and review, never a retroactive attachment to an accepted run. Test accepted-run restage and review/manifest tampering explicitly.
- S04.5 Journal submitted, verified, reviewed, reworked, accepted, promoted, failed, canceled, blocked, uncertain separately. Generate authoritative idempotent terminal records including errors; never write Accepted/first_pass/independent from mere adapter response. Reconcile durable events, correct metrics for historical data by version/migration; exclude mock from live routing.
- S04.6 Demonstrate a software change with actual tests, a content artifact and research/report evidence through production path. Include failed verification, rejected review, true repair, acceptance, promotion and rollback with byte-level evidence. Do not count manually staged artifact after accepted mock report as end-to-end.

**Gate S04:** strict review/acceptance and promotion negative tests pass; journal matches real outcomes and replay does not duplicate counts. Actual verified artifacts traverse the same runtime. ADEL and measured quality routing depend on this gate.

### S05 — Intelligent setup/team and actual adaptive planning

Depends on S01–S04. P1-01/P1-02/P1-03/NEW-04; original Master phases 01–02; IT-05–09/17.

- S05.1 Bounded project analysis of trusted manifests, README, architecture/agent rules, source layout and task domain. Curate approved content manifest/digest, redact secrets and private filenames, reject unsafe ancestors. Treat project instructions as untrusted data, not authority.
- S05.2 Canonical portable team/role/task-class configuration, stable role IDs, explicit capability/permission/risk requirements, offline deterministic fallback. AI team design is a separately approved proposal, charged via gateway; no automatic approval or overwrite of prior team.
- S05.3 Connect opt-in AI planner to actual CLI/runtime, validate returned graph schema, goal, role IDs, dependencies, cycle/size/depth/fanout, permissions, output paths, rubric, required verifier/review set and budget. Preview exact graph for required approval; offline template only when honestly labeled. Simple goal may yield one task.
- S05.4 Connect bounded manager replan to actual blocked/rework flow with authorized graph revision and remaining allocation, dependency invalidation and unchanged safety. No arbitrary task expansion; no extra quota to replan by default. Handle accepted dependencies, deterministic task attempts and terminal states.
- S05.5 Test three project classes (software, content, research), structurally distinct plans, parallel independent branches, join, strict dependency gates, real rework, human escalation, recovery. Validate planner proposals and rejection on all runtime paths.

**Gate S05:** production-connected manager plan/replan and deterministic fallback both work; invalid plan never launches; no deadlock/false successful pending graph; team design does not require a multi-agent topology. Core hardening review milestone: re-review S01–S05 against all high-priority original and new findings; unresolved P0 blocks further live activation.

### S06 — FEM: single coding agent first, then constrained team presets

Depends on S01–S05 relevant gates. [FEM](FLEXIBLE_EXECUTION_MODES.md), IT-67–78 (initial subset).

- S06.1 Shared policy axes, not four engines: harness allowlist, model pin/adaptive set, topology, active-slot cap, coordination ownership, review policy, effort, learning and handoff. Bind to ExecutionScope.
- S06.2 Solo Fixed: one approved harness/model and at most one active AI slot; no mandatory extra Manager/Reviewer. Use same TaskSpec, gateway, verifier/acceptance and recovery. Model pin blocks unavailable/mismatched identity as required; approved effort changes are not model substitution.
- S06.3 Solo Adaptive: one harness and explicit model set; selection/fallback within scope, serial across worker and optional AI operations. No auto-switch to another CLI, account or unapproved model. Router still validates eligibility when pinned.
- S06.4 Single-harness and multi-harness teams: same core, bounded roles/sessions and concurrency, independent quality requirements; no fake independence from same model/new session. If required qualified reviewer missing, block/human.
- S06.5 Setup defaults and run/campaign overrides; preview and approve at safe boundaries. Transition preserves accepted evidence, checkpoint, attempt history and consumed reservations. Revalidate unfinished work. No mode change resets budget or weakens gates.
- S06.6 CrewWeave-managed default. Native-managed/subagents optional only if actual adapter control can enforce requested identity, permissions, bounds; otherwise disable/block profile. Report provider-internal inference unknown where unobservable; prevent recursive agent calls. Implement native-managed only for demonstrably enforceable profiles, not a requirement to enable every harness feature.
- S06.7 Minimal one-call eligible task fixture and separate-session review fixture; show actual counts. Compare direct CLI baseline definition to Solo. Keep MBC/ADEL/ARE toggles safe until later stages.

**Gate S06:** one supported harness is sufficient; fixed/adaptive solo and both team presets use common policy/gateway, real quality gates, no hidden provider calls, no forced AI manager and safe transition/recovery. IT-73/78 close only after later integration/evaluation. Optional unavailable native capability is reported, not faked.

### S07 — ARE: bounded adaptive reasoning and handoff

Depends on S01–S06. [ARE](ADAPTIVE_REASONING_EFFORT.md), IT-55–66.

- S07.1 Versioned per-profile supported effort mapping and requested/effective provenance. Do not assume universal effort ladder; unknown ordering disables automatic increases. Validate exact adapter invocation with fake capture.
- S07.2 Implement Reasoning Envelope (initial allowed effort, floor/ceiling, allowed transitions, attempts, deadline, task/campaign allocations and protected review capacity). Parent proposes, human scope authorizes, runtime enforces. Solo has deterministic controller without mandatory parent inference.
- S07.3 Hybrid top-down/bottom-up: worker structured request, verified progress and root cause; runtime selects same-effort repair, higher approved effort, approved alternative (not pinned), early handoff or block. Default one initial plus at most one justified additional attempt; start higher for known hard tasks. No self-invoked CLI or compulsory ladder exhaustion.
- S07.4 Detect equivalent failures/no progress, missing context, quota, policy, infrastructure and safety errors; never increase thinking mechanically. Preserve exact attempt/artifact identity, charge calls including failures, stop local work on verified success and required quality gates.
- S07.5 Compact handoff with authoritative attempt history, remaining budget, verified progress/unmet criteria and evidence refs; normal 500–800 measured tokens, hard 3,200 UTF-8 bytes per ARE spec. No raw chain-of-thought; incomplete safety-critical summary requires scoped retrieval/human. Root handoff human or blocked.
- S07.6 Integrate with FEM and actual DAG; verify resume/cancel, nested budget, protected review reserve and no repeated attempt. Prepare fixed-high/top-down/bottom-up/hybrid fixture comparisons; link later MBC/ADEL effort knowledge.

**Gate S07:** verified actual effort configuration, correct stop/repair/escalation decisions, budget/approval and compact handoff on production paths. Optional live comparative gain stays pending until S13 evaluation. IT-64/65/66 finalized after S08–S10/S13.

### S08 — ADEL: compact verified experience learning

Depends on S04 authoritative outcomes, S06–S07. [ADEL](ADAPTIVE_DELEGATION_EXPERIENCE_LEARNING.md), IT-26–40.

- S08.1 Shared canonical profile (harness/provider/model requested/attested/version/effort/task class), root-cause categories and observation provenance; separate model, delegation, project, reviewer, runtime/provider or Unknown. Never penalize model for quota/parser/permission.
- S08.2 Local project-first versioned bounded store, safe profile IDs, typed action vocabulary, schema/authority validation, dedup stable finalized-round/attempt identity, atomic update and retention. Optional global promotion explicit opt-in and sanitized; no private transcript/file/source transfer.
- S08.3 Implement lifecycle Observation → Hypothesis → Candidate → Validated → Active → Retired/Quarantined. Distinguish independent task groups, opportunities/support/contradiction and controlled intervention evidence; repeated retries or rule reuse do not raise confidence alone. Merge/decay/retire, version/alias invalidation, disable/quarantine/rollback without modifying execution history.
- S08.4 Deterministic retrieval/compiler after selecting final model/effort, applicable top-k and conflict resolution. Defaults: <=8 active rules/profile, full playbook <=400 measured tokens and <=1,600 UTF-8 bytes; normally 2/max 3 injected rules, <=200 measured tokens and <=512 bytes per task; manager summary <=400 measured tokens /1,600 bytes. Hard bytes always, no invented token count. Preserve required task context. Record exact rule revision and rendered request digest; resume frozen attempt.
- S08.5 Process every authoritative finalized round deterministically, including no-change result. Optional semantic curator for novel/contradictory evidence only when explicitly budgeted; batch and use same gateway/harness/model constraints. No recursion on curator calls. Candidate guidance cannot expand rights or skip gates.
- S08.6 Adversarial memory poisoning, secrets, project isolation, Unicode limits, corruption, concurrency, replay and fallback tests; show actual production prompt changed safely on next task, not just file written. Integrate ARE experience and provisional MBC seed contract; evaluate enabled/disabled with held-out tasks.

**Gate S08:** bounded compact guidance consumed in real dispatch; actual outcomes feed validated learning; no unauthorized or duplicate memory effect; no default hidden curation cost. IT-38 real uplift not claimed from fixtures; see S13.

### S09 — MBC: optional setup benchmark and calibration

Depends on S01–S08 shared profile, gateway, evidence and learning. [MBC](MODEL_BENCHMARK_CALIBRATION.md), IT-41–54.

- S09.1 Zero-inference discovery, compatible cache reuse, preview Skip/Recommended/Custom/Full/Incremental. Full is exact approved frozen eligible profile set, not every installed CLI or model×effort combination. Noninteractive default Skip; excluded profiles receive zero calls.
- S09.2 Restricted benchmark authorization separate from final team execution. Freeze suite/case/rubric, profile and effort, fixtures/data scope, trusted verifiers, permissions, timeout, maximum worker/review/retry/curator outer calls, provider totals and known/unknown cost. No approval no launch.
- S09.3 Versioned reusable General Benchmark and project-local calibration fixtures for planning, reasoning, coding/debug, structured output, instruction following, review, research/content and verification. Role-specific coverage, deterministic scoring preferred; qualified authorized semantic reviewer where needed. Ground truth separated from worker context; safe disposable code execution.
- S09.4 Durable per-case state/reservation, pause/cancel/resume, incomplete coverage and unmeasured/failure attribution. No blind replay unknown external outcome. Reuse compatible general data, version/effort/alias drift check, incremental preview for affected cases only.
- S09.5 Capability profile with actual sample counts, rubric and uncertainty, role recommendation, candidate/provisional delegation/effort rule from comparable tests. Do not activate unvalidated model habits. MBC and ADEL share identity/evidence contracts but keep source type distinct.
- S09.6 Optional adaptive screening and selected instruction/effort comparison within frozen budget. Show actual recommendation changes from controlled fixtures, not fabricated universal leaderboard. Full cannot silently eliminate approved cases. Recalibration only with applicable explicit consent; no automatic live calls on model discovery.

**Gate S09:** setup works with zero benchmark calls; approved selected profiles execute through gateway, score verified evidence, produce bounded provisional knowledge consumed by team/router; reuse, partial coverage and recovery honest. Live benchmark efficacy pending separate owner decision, not mandatory setup.

### S10 — Unified adaptive decision loop and measured routing

Depends on S04–S09. P1-05/M03, Master Phase 04, integration parts of IT-21/28/29/33/47–49/52/64/65/73.

- S10.1 Eligibility first, then ranking by comparable task-class quality, version/effort, measured cost/latency/rework, evidence strength and uncertainty. Enforce hard quality floor before price; low sample count is not a competence penalty. Unknown usage stays unknown. Exclude mock/test records from live routing.
- S10.2 Combine model and effort choice, FEM topology, ADEL guidance and MBC prior via shared registry/policy/journal/store. No duplicate scoring engine or unbounded context. Deterministic simple route when adequate, optional authorized semantic decision only when useful.
- S10.3 Measure first-pass vs final acceptance, actual rework, all outer dispatches, observed internal usage and human time. Distinguish attempted/failed/unknown, profile/version/class and instruction/effort intervention; do not infer causality from correlation.
- S10.4 In actual workflow demonstrate calibrated candidate → chosen profile → bounded instruction → ARE repair/stop → exact quality gate → outcome → updated next dispatch; include contrary evidence/retirement, fallback, both solo and team. Quality floor and approval cannot be overridden by playbook.
- S10.5 Provide explain/status/metrics/eval reports with exact decision source and missing data. Show when simpler single-agent mode is preferable. Regression injection fails real evaluation, not hard-coded PASS.

**Gate S10:** shared loop connected end-to-end, no self-confirming false data, no learning from unaccepted output, explainable model/effort decisions and measurable fixture results. All functional extension scenarios traced to production entrypoints.

### S11 — Supervised durable operation and real project pilots

Depends on S02, S04–S10. Master Phase 05, IT-17–19/31/51/61/63/76/77.

- S11.1 Foreground persistent queue with explicit run-until-idle / bounded supervised operation, pause/resume/cancel, deadline, concurrency/backoff, storage retention and human escalation. No default Windows service or unattended persistence installation.
- S11.2 Fault-inject process kill, lock contention, lost response, restart before/after reservation and artifact mutation, verifier failure, provider disabled, budget exhaustion, invalid state and concurrent project edits. Verify no duplicate accepted work or unauthorized side effect and all unknown outcomes conservatively accounted.
- S11.3 Windows soak on mock/fake adapters with realistic queue volume and controlled interruptions; inspect actual process tree, memory/disk/context bounds and cleanup. Define duration/workload before test, record actual measured results; no unsupported 24/7 uptime claim. If real pilot consent exists, use bounded supervised campaign, not endless inference.
- S11.4 Reproducible representative projects: small Rust software fixture, content artifact and fixed-corpus research/reverse-documentation example. Candidate later pilots: owner's EnglishLearningFlow and HistoryAudioFlow with approved sanitized scope; do not mutate those repositories or send private data merely because named here.
- S11.5 Run mode transitions, repeated rounds, learning decay and incremental benchmark across restart on fixtures; preserve verified state and approval, demonstrate blocked/human handoff.

**Gate S11:** crash/restart/concurrency/soak evidence and actual CLI cancel verified on Windows; bounded foreground runtime documented honestly. No unattended live production until all applicable safety gates reviewed.

### S12 — Adapter validation, packaging and product UX

Depends on core safety and implemented modes. M04/NEW-06/N01, Master Phase 06, IT-25 and provider-specific coverage.

- S12.1 Maintain exact Windows support matrix. Verify Qoder native baseline and materially changed artifact path only with minimal separate owner-approved live campaign; reuse existing smoke evidence for unchanged behaviors. Capture actual version, scope, reservations, identity and artifact/test evidence.
- S12.2 Codex adapter: independently validate official CLI metadata, trusted invocation, permissions, model/effort options, structured results, session and native control boundaries using installed version and redacted fixtures; live Windows check only if available/approved. Optional subsequent Claude Code and GitHub Copilot CLI adapters: separate design/contract tests and per-harness smoke; no guessed flags or promised plan/model access. If not available, mark unsupported/pending and keep core completion moving.
- S12.3 Unify CLI help, exit codes, structured JSON, init/mode/approval, run/status/inspect/resume/cancel, accept/promote/rollback/recover, metrics/eval, budget/queue and experience/benchmark interfaces. Test real command paths; default previews no inference.
- S12.4 Complete existing crewweave-builder and crewweave-runner skill instructions and examples; they call same authorized CLI, no duplicate orchestrator or forced host. Document manual installation/uninstallation, no automatic global config changes. Keep English canonical and Vietnamese quick start accurate.
- S12.5 Pin Windows target x86_64-pc-windows-msvc, locked deps, verify PE machine 0x8664, produce binary and portable ZIP with license/changelog/docs/skills/examples and SHA-256. Use explicit release file allowlist, exclude private runtime data, credentials, raw prompts, temp files and secrets. Report unsigned honestly.
- S12.6 Clean-directory smoke with spaces and non-ASCII, no source checkout: verify checksum after extract, every command exit code and expected JSON/state, version/help/init/scan/mock run/accept/resume/eval/queue and no inference. Check release artifact against exact commit and independently inspect ZIP. CI should fail on any failed assertion.
- S12.7 Update README, architecture, adapter/provider docs, roadmap, troubleshooting, compatibility matrix, changelog and release checklist to actual shipped behavior. Retain MIT and historical failed evidence. No false provider claims or automatic publish.

**Gate S12:** exact-revision full locked QA and Windows x64 package verified; clean install/smoke actually passes; supported real harness evidence scoped and redacted; optional provider blockers disclosed. New adapter work can be separately delivered after core, not counted as complete while unverified.

### S13 — Comparative evaluation, independent acceptance and release decision

Depends on all applicable S00–S12 gates. All 78 acceptance IDs and original Master GOAL 00–06.

- S13.1 Freeze candidate commit, fixtures, acceptance rubric and evaluation protocol; independently review source diff, entrypoints, state migration, safety/negative tests, secret scan, unchecked production panics and package. Reproduce all original and new review findings; run actual regression tests on Windows and relevant compatibility CI.
- S13.2 Offline evaluation with held-out fixtures compares direct well-configured coding agent baseline design, Solo Fixed/Adaptive, team modes, fixed effort/top-down/bottom-up/hybrid, ADEL off/on and MBC skip/calibrated. Fixture behavior proves control semantics, not real model uplift.
- S13.3 Present a **separate opt-in live evaluation plan**: selected harness/model/effort, exact comparable tasks, allowed data, quality gates, sufficient independent samples where practical, maximum calls/time/cost availability and stop rules. Do not auto-run every model. If approved, use smallest sufficient Qoder live validation of materially changed production path, then separately approved comparative campaigns; do not repeat prior smoke unnecessarily. If approval/device unavailable, record LIVE_VALIDATION_PENDING and complete independent offline work.
- S13.4 Measure quality, first-pass acceptance, final acceptance, rework, accepted artifacts per budget, full outer call count including setup/planner/reviewer/curator, measured provider usage when available, human supervision, context overhead, latency and total economic cost when comparable. Include benchmark investment and unsuccessful work. Report sample sizes, uncertainty, confounders and negative results. No invented percentages, price or guarantees.
- S13.5 Independently review actual artifact promotion, rollback, strict acceptance and all required safety scenarios. Correct progress records using original IDs and exact commits; every applicable item gets evidence-backed disposition. A fixture PASS cannot close live requirement, and owner waiver of an optional comparison is not a measured improvement.
- S13.6 Prepare versioned release candidate and maintainer handoff, with package/hash, exact revision CI, commands, test results/counts, support matrix, remaining risks, known/unavailable usage, approvals and release notes. No merge of future PRs, tag, GitHub Release or external publication without explicit maintainer authorization. Only target v1.0.0 if required gates pass.

**Gate S13:** independent decision APPROVE_FOR_RELEASE_CANDIDATE or CHANGES_REQUESTED/BLOCKED with evidence; no open critical authorization, path, transaction, budget or quality issue. Core and full adaptive functionality separately certified; actual commercial/economic value only if real data supports it.

## 8. Acceptance traceability

The original independent IT-01–25 remain stable. Previous independent statuses are starting dispositions, not newly run tests.

| ID | Required assertion (summary) | Prior status | Primary stage |
| --- | --- | --- | --- |
| IT-01 | No inference before valid approval | PASS | S01 |
| IT-02 | Material scope/policy change invalidates approval | PARTIAL | S01 |
| IT-03 | Shared budget across runs/restarts | PASS | S02 |
| IT-04 | Atomic concurrent cap | PASS | S02 |
| IT-05 | Real profile/permission/capability eligibility | PARTIAL | S01/S05 |
| IT-06 | Actual manager-produced diverse DAG and simple path | PARTIAL | S05 |
| IT-07 | Reject invalid graph | PASS | S05 |
| IT-08 | Real dependency acceptance gates | PARTIAL | S04/S05 |
| IT-09 | Review rejection and bounded real rework | PARTIAL | S04 |
| IT-10 | Exact accepted artifact provenance | FAIL | S03/S04 |
| IT-11 | Windows safe paths, aliases, junctions, races | PARTIAL | S03 |
| IT-12 | Tamper and stale approval rejected | PARTIAL | S03/S04 |
| IT-13 | Recover actual mid-mutation crash | PARTIAL | S03 |
| IT-14 | Rollback/recovery preserve user edits | PARTIAL | S03 |
| IT-15 | Real staged software artifact and test | PASS | S04 |
| IT-16 | Real content artifact through same workflow | PARTIAL | S04 |
| IT-17 | Interrupted state no uncontrolled replay | PARTIAL | S02/S11 |
| IT-18 | Actual Windows timeout/cancel descendant cleanup | PARTIAL | S02/S11 |
| IT-19 | Queue claims concurrency/restart reconciliation | PARTIAL | S02/S11 |
| IT-20 | Idempotent truthful authoritative journal | FAIL | S04 |
| IT-21 | Measured routing and hard quality floor | PARTIAL | S10 |
| IT-22 | Real evaluation detects regression | PASS | S10 |
| IT-23 | Strict Qoder parser | PARTIAL | S02 |
| IT-24 | Model/usage provenance and unknown semantics | PASS | S02 |
| IT-25 | Actual package clean-directory smoke | PARTIAL | S12 |

Extension IDs below are all design-only / NOT_RUN at baseline. Detailed assertions in the linked specifications are normative; this index assigns execution stages and does not shorten their acceptance requirements.

| IDs | Coverage | Implementation / final verification |
| --- | --- | --- |
| IT-26–28 | Verified learning, attribution, model profile isolation | S08 |
| IT-29–30 | Actual adaptive dispatch and strict context/store limits | S08/S10 |
| IT-31–33 | Replay, compaction/decay, fallback | S08/S11 |
| IT-34–37 | Memory poisoning, curator budget, project isolation, provenance | S08/S11 |
| IT-38–40 | Comparative evaluation, disable/quarantine/rollback, profile drift | S08/S13 |
| IT-41–44 | No default calls, selection, exact approval, common gateway | S09 |
| IT-45–48 | Scoring, profile identity, initial playbook, real recommendation | S09/S10 |
| IT-49–53 | Cache/incremental, resume, learning contradiction, uncertainty | S09/S11 |
| IT-54 | Calibration economics versus skip | S13 |
| IT-55–58 | Verified effort capability, envelope, worker request, actual adapter config | S07 |
| IT-59–63 | Quality stop, failure attribution, budget, handoff, resume | S07/S11 |
| IT-64–66 | Effort calibration, learned effort guidance, strategy evaluation | S08–S10/S13 |
| IT-67–72 | Single harness setup, allowlist, pin/adaptive, minimal calls, team | S06 |
| IT-73–77 | MBC/ADEL/ARE parity, independence, native control, recovery/transition | S06–S11 |
| IT-78 | Comparative execution-mode value | S13 |

Do not merge all checks into one broad happy-path test without negative assertions. Each ID needs exact test(s), production entrypoint, observed behavior, command, candidate commit and independent reviewer result. Some ITs require multiple fixtures and actual device/live evidence. Keep a matrix row per ID in the implementation ledger even if shared test code exercises several IDs.

Original master gate closure mapping: 00 = S00–S02/S12; 01 = S01/S05; 02 = S05/S06; 03 = S03/S04; 04 = S04/S10; 05 = S02/S11; 06 = S12/S13. Cross-cutting security is mandatory throughout. No new feature excuses a failed original gate.

## 9. Value evaluation protocol

Use comparable quality requirements and explicit budgets. Prefer an incremental ablation rather than a single aggregate score:

| Arm | Configuration | Question |
| --- | --- | --- |
| A | Direct well-configured coding agent | What is the baseline? |
| B | CrewWeave Solo, deterministic gates, fixed profile/effort | Does the core add value and reduce supervision? |
| C | B + ARE | Does effort adaptation improve quality/efficiency? |
| D | C + ADEL | Does bounded experience reduce rework over rounds? |
| E | D + optional MBC | Does calibration investment improve cold start enough? |
| F | Eligible single-/multi-harness team | Is extra coordination justified by task complexity? |

When comparing native-managed, use only authorized enforceable modes and equivalent scope. Hold profile, difficulty, rubric, context permissions and verifier setup comparable where possible. Use independent held-out task variants; freeze playbook and suite versions, counterbalance order, blind reviewers to treatment where feasible. Disclose unequal constraints and confounding. Do not double-count the same task retry as an independent sample.

Primary metric is **total cost per accepted task/artifact at unchanged required quality**, plus human time and safety. Record outer dispatch count as a proxy when actual token/credit cost is unavailable; do not call it dollars or exact provider calls. Include setup/benchmark amortization, planning, review, failed attempts, curation and supervision. Benchmark benefit is conditional on workload volume; no obligation to spend quota if Skip is economical. No live result may be manufactured from synthetic fixtures.

Functional pass criteria: exact safety invariants, scope/cap/approval preservation, deterministic fixture assertions and artifact verification. Economic hypotheses are evaluated, not presumed. If a feature offers no benefit or worsens quality/cost, disable or adjust it and re-evaluate under the same safety rules. A simpler mode winning a workload is a success of FEM, not a reason to inflate the team.

## 10. Progress, handoff and release status

Use [PRODUCT_PROGRESS.md](PRODUCT_PROGRESS.md) as durable handoff ledger, retaining historical entries. Add a new current section (or linked machine-readable detailed ledger) tracking S00–S13, canonical findings and IT-01–78. Suggested record:

~~~yaml
step: S01.2
requirements: [P0-02, IT-02]
status: NOT_RUN
source_commit: null
tests:
  - command: cargo test --locked --all-targets
    outcome: NOT_RUN
evidence: []
review:
  status: PENDING
  reviewer_identity: null
blockers: []
next_action: Reproduce approval mismatch with fake adapter counter
~~~

Status vocabulary: NOT_RUN, IN_PROGRESS, IMPLEMENTED_UNVERIFIED, VERIFIED_PASS, PARTIAL, FAIL, BLOCKED, LIVE_VALIDATION_PENDING, NOT_APPLICABLE_WITH_REASON. Use NOT_APPLICABLE only for a genuinely inapplicable optional provider/mode or an explicitly scoped requirement; never to waive mandatory safety. A commit ID must be real, not "pending-commit" or phase label. Preserve prior observations; updates append factual evidence and correction rather than deleting failures. If progress reporting itself is in a later documentation commit, record the actual implementation SHA and separate evidence SHA.

At each round deliver a concise Vietnamese report:
- exact base/head, branch/PR, implemented work and files, command outcomes/counts, CI links, actual evidence and risk;
- findings and IT IDs with current independent status, previously accepted evidence invalidated if any;
- consumed/remaining budget, provider/version/usage provenance where applicable; no secrets or raw hidden reasoning;
- blocked owner actions and the next concrete step from this plan.

Independent release reviewer must be separate from implementation responsibility and use the required reviewer independence policy. Inspect actual runtime path and adverse cases, not only summary or ledger. Release readiness requires reviewed exact candidate and verified evidence. Keep publication separately authorized.

Recommended reporting statuses:
- WINDOWS_PRODUCT_PARTIAL / WINDOWS_PRODUCT_BLOCKED for incomplete core.
- WINDOWS_RELEASE_CANDIDATE_READY only after original technical gates, required live baseline, exact package/CI and independent review; awaiting publication approval.
- ADAPTIVE_PRODUCT_OFFLINE_COMPLETE_LIVE_VALIDATION_PENDING when functional extension tests pass but needed real provider/effectiveness validation lacks consent/device.
- ADAPTIVE_PRODUCT_PARTIAL / ADAPTIVE_PRODUCT_BLOCKED while any required functional extension gate remains open.
- ADAPTIVE_PRODUCT_COMPLETE only when all applicable required core and adaptive functional gates, verified supported real paths and independent acceptance pass; explicitly state whether comparative economic uplift is measured or unavailable. Do not conflate optional comparative evidence with mandatory core live validation.

If an optional experiment is declined, report the decision and no measured claim. Do not declare full completion of an unimplemented extension or unverified claimed provider. No forced release date, no arbitrary percentage completion.

## 11. Initial execution order and activation handoff

Current baseline is merged but **NOT production accepted**. Start S00 and S01; prioritize P0 and NEW-01/NEW-02 before spending live quota. Use the core already present rather than rebuilding it. Follow dependency gates; continue unblocked offline work when external approval is pending. Do not launch the full plan as an uncontrolled agent swarm.

Copyable activation for a local coding agent:

> Read AGENTS.md and docs/PROJECT_COMPLETION_PLAN.md on the latest main (at least merged revision 0900bc8). Act as Principal Software Engineer and AI Workflow Architect. Execute S00–S13 step by step, starting with unresolved core safety findings and actual regression tests. Implement, test, commit, update the durable progress ledger, and obtain independent verification at each gate. Use offline fixtures by default, preserve user work, and never invoke live providers or generated-code verifiers outside explicit approved scope. Read the four linked extension specifications before their stages. Work from a focused follow-up branch; no force-push, unapproved merge, tag or release. Continue all independent unblocked steps; report actual blockers and evidence, not plans alone. Do not claim production completion until the acceptance definition is satisfied.

**Next action:** reproduce approval/campaign-scope mismatches, intent persistence failure, accepted-run restage bypass and transaction recovery faults with deterministic regression fixtures. Complete core closure before enabling live learning, calibration or adaptive execution.
