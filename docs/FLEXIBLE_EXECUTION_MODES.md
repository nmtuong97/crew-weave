# Flexible Execution Modes (FEM)

**Status:** Proposed product extension — not implemented or accepted by this document.
**Design date:** 2026-12-02.
**Scope:** CrewWeave, Windows x64 first, Rust-first, local-first, provider-agnostic.
**Companion designs:** [Model Benchmark & Calibration (MBC)](MODEL_BENCHMARK_CALIBRATION.md), [Adaptive Delegation & Experience Learning (ADEL)](ADAPTIVE_DELEGATION_EXPERIENCE_LEARNING.md), [Adaptive Reasoning Effort & Hierarchical Escalation (ARE)](ADAPTIVE_REASONING_EFFORT.md).
**Related requirements:** [Roadmap](ROADMAP.md), [Agent instructions](../AGENTS.md), [Security policy](../SECURITY.md), [Windows product completion GOAL at reviewed revision](https://github.com/nmtuong97/crew-weave/blob/b7696156286d5341938f8f957b95ff5d75078495d212289a3b452031a1160ecb/docs/WINDOWS_PRODUCT_COMPLETION_GOAL.md).

**Product principle: Single Agent First, Multi-Agent When Needed.**

This document records the flexible execution proposal, including single coding agent operation, shared orchestration, model pinning, native orchestration boundaries and quality controls. P1-12 and IT-67–IT-78 are proposed extension requirements. Publishing this design does not merge PR #1, authorize live inference, close existing independent-review findings, expand supported providers/platforms or change the current release gate.

## 1. Executive summary (Tiếng Việt)

CrewWeave không nên bắt buộc người dùng cài nhiều coding agent hoặc mua nhiều subscription. Người dùng chỉ có Codex, Claude Code, GitHub Copilot hoặc Qoder vẫn có thể khai thác workflow, kiểm thử, checkpoint, ngân sách, thinking thích nghi và kinh nghiệm tích lũy, nếu adapter tương ứng thực sự được hỗ trợ và phê duyệt.

Cần phân biệt một coding agent CLI, một model và một worker. Một CLI có thể cung cấp nhiều model từ nhiều nhà phát triển. Một model có thể phục vụ nhiều vai trò trong những phiên khác nhau, nhưng không mặc nhiên tạo ra review độc lập về năng lực.

Đề xuất bốn preset trên cùng Rust Runtime:

- **Solo Fixed Model:** một coding agent, một model được khóa, một worker tại một thời điểm; có thể điều chỉnh thinking trong phạm vi ARE được duyệt.
- **Solo Adaptive Model:** một coding agent, một danh sách model được phép, một worker tại một thời điểm; có thể chọn hoặc chuyển model phù hợp trong phạm vi đã duyệt.
- **Single Provider Team:** nhiều vai trò/phiên thực thi trong cùng một coding agent, có thể dùng một hoặc nhiều model; chỉ chạy song song khi policy và môi trường hỗ trợ.
- **Multi-provider Team:** nhiều coding agent và model, chỉ dùng khi phù hợp với công việc và ngân sách.

Single Provider Team là cách gọi dễ hiểu ở giao diện; trong contract kỹ thuật nên dùng single-harness để tránh nhầm một CLI với nhà cung cấp model thực tế.

Solo Mode không phải phiên bản rút gọn chất lượng. Rust Runtime xử lý những trách nhiệm điều phối xác định, không bắt buộc gọi riêng Architect, Manager, Specialist hoặc Reviewer. Một nhiệm vụ đơn giản có thể chỉ cần một lượt coding agent và deterministic verifier. Nhiệm vụ khó có thể chia thành checkpoint, thực hiện tuần tự, tăng thinking hoặc chuyển model đã duyệt. Khi không còn phương án được phép, chuyển giao cho người dùng; không tự thêm provider/model hoặc tăng quota.

MBC chỉ benchmark những profile người dùng chọn và duyệt. ADEL sử dụng playbook ngắn, có bằng chứng, qua Adaptive Delegation Compiler ngay cả khi không có Manager AI. ARE kiểm soát effort, retry và handoff. Tất cả sử dụng chung Unified Gateway, campaign budget, workspace/evidence pipeline, quality gates và cơ chế recovery.

Cần phân biệt CrewWeave-managed với native-managed. Native subagent của CLI là khả năng tùy chọn, không được bật mặc định nếu chưa kiểm soát được quyền, danh sách model, concurrency và ngân sách. Một lần gọi CLI có thể chứa nhiều inference nội bộ; không được coi đó là một lượt inference thực tế nếu thiếu telemetry.

Không tự động hạ tiêu chuẩn nghiệm thu khi chỉ có một coding agent. Self-check, deterministic verification, separate-session review và independent review là những mức kiểm chứng khác nhau. Nếu thiếu reviewer đáp ứng policy, yêu cầu human review hoặc block.

Ưu tiên triển khai bằng mock/fake adapter và Qoder hiện có bằng chứng hoạt động. Codex cần kiểm chứng riêng; Claude Code và Copilot là mục tiêu tích hợp adapter tương lai, không phải tính năng hiện có hoặc điều kiện bắt buộc để FEM hoàn thành. Không thêm yêu cầu macOS/Linux hoặc provider mới vào phạm vi release Windows hiện tại.

## 2. Motivation and product value

CrewWeave must add value to a single agent before claiming value from a complex agent team. Users should not pay mandatory coordination overhead for tasks a well-configured coding agent can complete directly.

| User / environment | Potential value |
| --- | --- |
| Individual developer with one subscription | Reuse existing coding agent, automated quality and recovery, less setup. |
| New user | Small configuration surface and explainable defaults. |
| Quota-constrained user | Pinned model or restricted model selection, bounded effort and minimal mandatory inference. |
| Power user with one multi-model CLI | Role/model routing and review within the permitted harness. |
| Development team | Select sequential or parallel workflow per task and risk. |
| Organization with approved-tool policy | Enforce allowed coding-agent harnesses, model identities, permissions and audit trail. |

ADEL and MBC create reusable operational knowledge, ARE controls effort, and FEM controls topology. Together they should make the orchestration cost proportional to the task, not to the number of features in the product.

A simpler workflow is a valid outcome of planning. Do not require multi-agent execution, native subagents, benchmark inference, semantic curation or an independent AI review where the approved task/risk policy does not need them. When policy does require independent review or stronger verification, retain the requirement.

These are product hypotheses, not measured adoption, cost savings or commercial valuation. Evaluate against direct use of a well-configured coding agent.

## 3. Terminology and orthogonal policy dimensions

Do not equate the following concepts:

| Concept | Meaning |
| --- | --- |
| Coding agent / harness | The supported CLI or adapter through which execution is requested (e.g. Codex, Qoder). |
| Model provider | Organization/service supplying a model; may differ from the harness vendor. |
| Model profile | Requested model, provider-reported actual identity when available, relevant version, effort and mode, with provenance. |
| Worker | An active execution slot carrying a task and an attempt identity. |
| Role | Logical responsibility (planning, implementation, review, etc.), not necessarily a separate AI invocation. |
| Session | Native conversation or execution state with explicit lifecycle and capability constraints. |
| Review independence | Policy-defined separation from contributors, not merely a new role name or session. |

The core should represent independent policy axes rather than four separate hard-coded engines:

- Harness policy: one pinned allowed harness or an explicit multi-harness allowlist.
- Model policy: a pinned model/profile constraint or approved adaptive set within each harness.
- Execution topology: solo or team.
- Concurrency: maximum active execution slots and aggregate resource limits.
- Coordination ownership: CrewWeave-managed or explicitly authorized native-managed execution.
- Reasoning policy: fixed effort or ARE bounded adaptive effort.
- Quality policy: required verifiers, semantic review independence and human acceptance.
- Learning policy: optional MBC campaign and scoped ADEL learning/curation.
- Handoff policy: allowed escalation targets, root human handoff and termination.

Requested model identity is not proof of actual identity. A model alias or automatic model-selection mode is not a strict pin unless the adapter can enforce the required identity constraint. If strict actual-model identity is mandatory and cannot be verified/enforced, block rather than promise it. Distinguish an approved requested-model pin from actual identity attestation.

## 4. Existing integration and provider scope

At the inspected integration revision [ba185bf](https://github.com/nmtuong97/crew-weave/commit/ba185bf5dc4b2c0e0117277f75dfbc09a365a66a630554717f71cfd07ea361da), the [adapter registry](https://github.com/nmtuong97/crew-weave/blob/ba185bf5dc4b2c0e0117277f75dfbc09a365a66a630554717f71cfd07ea361da/src/adapters/mod.rs) contains Codex, Qoder and Antigravity plus the trusted external adapter mechanism. The [runtime policy](https://github.com/nmtuong97/crew-weave/blob/ba185bf5dc4b2c0e0117277f75dfbc09a365a66a630554717f71cfd07ea361da/src/runtime.rs) already carries approved providers and a review-independence setting. The [DAG planner](https://github.com/nmtuong97/crew-weave/blob/ba185bf5dc4b2c0e0117277f75dfbc09a365a66a630554717f71cfd07ea361da/src/dag.rs#L320-L370) has a simpler path for a one-role team or small call budget.

These are useful foundations, not proof of complete FEM. A one-provider allowlist or small DAG does not establish full model pinning, all-path authorization, quality, native subagent controls or production-ready solo recovery. Current core review issues remain applicable.

| Harness | Design direction and limitation |
| --- | --- |
| Qoder | First Windows verification baseline because prior native execution evidence exists; do not infer that every mode/profile is already verified. |
| Codex | Existing adapter implementation; verify supported local CLI version, model/effort settings, execution/session and permission behavior before claiming live FEM support. |
| Claude Code | Candidate future adapter; documented native agents and programmatic interfaces are integration opportunities, not CrewWeave support today. |
| GitHub Copilot CLI | Candidate future adapter; multi-model access and native/custom agents are integration opportunities, subject to actual plan, policy, CLI version and capability verification. |
| Antigravity | Human-handoff-only; no automated inference or automated benchmark path. |
| External adapter | Trusted explicit registration only; must satisfy the same execution, identity, quality and budget contracts before use. |

Provider capabilities and names change. During implementation, consult official documentation and validate installed versions rather than inferring flags, model availability, session compatibility, subscription entitlements or native-agent restrictions from these examples. No automatic installation, credential extraction, unsupported interface use or provider-policy bypass.

Official documentation entry points for future adapter research: [Codex](https://developers.openai.com/codex/), [Claude Code](https://code.claude.com/docs/), [GitHub Copilot](https://docs.github.com/en/copilot). They are background references, not integration acceptance evidence.

## 5. Four execution presets

| Preset | Allowed harnesses | Model policy | Active workers | Intended use |
| --- | --- | --- | --- | --- |
| Solo Fixed Model | Exactly one | Pinned model | At most one | Minimal overhead; preferred model; strict model selection. |
| Solo Adaptive Model | Exactly one | Explicit approved model set | At most one | Serial work with evidence-based model choice and fallback. |
| Single Provider Team (single-harness team) | Exactly one | Pinned or approved set | Approved bound | Multiple logical roles/sessions in one CLI ecosystem. |
| Multi-provider Team | Explicit multiple allowlist | Approved sets per harness | Approved bound | Complex work benefiting from diverse capabilities or parallelism. |

Every preset uses the same shared Core. MBC, ADEL and ARE are optional/compatible, not prerequisites to starting a solo run. Team mode may also be serial; parallelism is a separately approved capacity, not a defining requirement. A solo worker may plan and implement in one invocation or use sequential checkpoints and reviews. There must be no mandatory additional AI manager/architect/reviewer call simply because the original graph template expects those roles.

Solo Fixed never changes the selected model on its own. An approved effort change for that model does not violate the model pin, but it is a new execution profile for calibration and learning. If the pinned profile is not available, stop or request approval; do not select a substitute or provider automatically.

Solo Adaptive may select a different approved model for a new task or bounded repair if useful, but never expands the allowed model/harness set. Single-harness team may assign different approved models to roles, subject to actual identity and independence policy. Multi-provider team does not automatically authorize every discovered provider or model.

## 6. Shared architecture and solo workflow

~~~mermaid
flowchart TD
    H[Human goal / project policy] --> S[Setup and mode preview]
    S --> A[Approved execution scope]
    A --> F[FEM topology and profile constraints]
    F --> X{Execution topology}
    X -->|Solo| D[Deterministic task controller]
    X -->|Team| T[Validated team and task graph]
    D --> R[Eligible model selection / pin]
    T --> R
    M[MBC compatible calibration] --> R
    R --> C[ADEL instruction compiler and ARE effort policy]
    C --> G[Unified execution gateway]
    G --> W[Authorized agent invocation]
    W --> Q[Staging, verifier and required review]
    Q -->|Verified result| O[Acceptance / approved promotion]
    Q -->|Useful in-scope repair| C
    Q -->|Blocked or exhausted| U[Handoff / human decision]
    Q --> J[Durable attempt and outcome journal]
    J --> L[ADEL bounded learning]
~~~

Use one execution/state model and one authorization boundary. A solo plan can be represented as a single bounded task or a minimal serial DAG with deterministic gates. Do not create a direct adapter fast path bypassing staging, provenance, policy or campaign accounting.

### Solo path

1. Inspect project and goal; determine required task scope, artifacts, risk and gates.
2. Preview/persist the selected harness, allowed model/effort and mode. Reuse compatible evidence; default to zero benchmark calls.
3. Approve the exact execution scope and budget. A deterministic controller prepares the task from project constraints. If useful, the same worker can perform bounded planning within its authorized work; material graph/scope changes still follow the normal approval rules.
4. Compile instructions using compatible ADEL experience; select or validate the model pin and ARE envelope.
5. Dispatch through the Unified Gateway. Record reservation, request identity and attempt intent before launch.
6. Validate submitted output, immutable staged artifact, required deterministic verification and review. Do not treat CLI success or model self-report as acceptance.
7. If the required gates pass, continue to acceptance and separate promotion approval as applicable. Otherwise repair, escalate effort, switch approved model only in adaptive mode, or hand off when no useful authorized action remains.
8. Finalize authoritative outcome and deterministic learning; semantic curation is optional, sequential and budgeted.

In strict solo mode, cap concurrent AI execution across worker, optional semantic review, planner and curator to one active slot under the approved scope. Do not run background AI work that makes the effective topology a hidden team. Deterministic verification may use local tools as authorized; it does not create another AI agent. Across campaigns, enforce the applicable global concurrency and budget limits as well.

## 7. Setup, configuration and approval

Setup should be usable when only one supported harness is present. Discovery may report other tools, but must not invoke them for inference or include them in a selected single-harness scope. If the selected harness is unavailable or unsupported, report blocked/unavailable and explain how to configure a supported one; do not silently select a different tool.

Suggested setup decisions:
1. Select one coding agent or an explicit multiple-harness set from eligible inventory.
2. Select Solo Fixed, Solo Adaptive, single-harness team or multi-harness team.
3. Pin a model or choose allowed model profiles and supported efforts.
4. Select fixed/adaptive reasoning and required review policy.
5. Optionally preview MBC for selected profiles. Default Skip.
6. Review projected invocation limits, known/unknown usage, workspace permissions, native execution policy and quality gates before explicit approval.

Persist a project default; allow an explicit run/campaign override. Noninteractive execution must use an existing applicable approval or require explicit authorization, never infer consent from a project config. Do not run benchmark, AI team design, planner or curator merely to populate a preview.

Illustrative conceptual configuration (not an implemented schema or verified model catalog):

~~~yaml
execution:
  mode: solo
  provider_policy: single
  allowed_providers:
    - codex
  model_policy: adaptive
  max_workers: 1
  coordination: crewweave_managed
  allow_native_subagents: false

reasoning:
  strategy: adaptive
  max_attempts_per_task: 2

benchmark:
  mode: skip
  require_user_approval: true

experience:
  enabled: true
  scope: project
  max_rules_per_task: 3

quality:
  deterministic_verification: true
  review_policy: task_risk_based

handoff:
  on_exhausted: human
~~~

Here allowed_providers means coding-agent harness IDs; implementation should choose unambiguous names or a versioned migration. This example is incomplete until the owner approves exact model/effort allowlists, execution scope, task/graph, permissions, campaign constraints and quality policy. A pinned mode additionally requires an explicit model identity constraint and no model fallback. No config field alone constitutes authorization. A risk-based review policy must resolve to concrete required checks before execution.

Include FEM topology, native delegation mode, selected harness/executable identity, exact allowed profiles, pin/adaptive semantics, max active workers, resource limits, verifier/review authorization, context scope and fallback/handoff rules in the canonical approved execution scope. Revalidate all these constraints at each invocation.

## 8. ARE in solo and single-harness modes

A solo task can use the same Reasoning Envelope and deterministic effort controller as team execution. The human-approved policy and Rust controller replace the optional parent agent's control role; no parent inference is required.

- Select an appropriate initial effort, not always low and not always high. Use MBC/ADEL evidence where compatible.
- Stop after verified success. On failure, choose a bounded same-effort repair, higher supported effort, approved model switch (adaptive mode only), clarification or early handoff according to attribution and progress.
- Do not retry through every effort when the cause is missing permission, context, quota, unsupported capability, invalid provenance or environment failure.
- Default proposal remains one initial attempt plus at most one justified additional attempt. A three-attempt low/medium/high example requires explicit additional authorization and is not a mandatory sequence.
- A fixed model cannot be replaced at its effort ceiling without new approval. Unsupported/unknown effort ordering prevents automatic escalation; use the documented fixed/default mode or hand off.
- Preserve exact attempt identity, evidence, remaining budget and approved profile constraints across restart and mode changes. Do not reset retries by renaming the role or graph node.

Root-level handoff is to the human or an explicit blocked state, not an invented higher agent. If a separately approved team expansion is useful, present it as a new decision, with reason and cost.

## 9. Verification and review independence

| Check | Meaning | Independence limitation |
| --- | --- | --- |
| Worker self-check | Worker evaluates its own submission | Not independent. |
| Deterministic verification | Compiler, schema, trusted tests and rules | Independent of the model's assertion, limited to tested criteria. |
| Separate-session review | Fresh context reviews the immutable artifact | Context separation, not proof of different model or independent judgment. |
| Independent semantic review | Qualified distinct reviewer or human under explicit policy | Must meet the actual required independence and rubric, not merely a different role label. |

A separate session using the same model may find additional problems but can retain shared biases. A different model, even through another harness, is not automatically independent or qualified: compare against all contributors and relevant requested/provider-reported identities, as required by the approved policy. Unknown actual identity cannot prove independence when that is required.

Solo may use deterministic verification and human acceptance for work whose approved policy permits that combination. Optional sequential same-model review must be labeled accurately, budgeted and cannot satisfy a stronger independence requirement by itself. If independent semantic review is required but no eligible reviewer is available inside scope, block or await authorized human review; never weaken quality gates to make a solo run succeed.

Every mode preserves immutable attempt-bound artifacts, required verifier set, exact review/acceptance digests, explicit promotion, conflict-safe rollback and protected workspace paths. The safety requirements for executing generated code remain unchanged; a worktree or Job Object is not a security sandbox.

## 10. MBC and ADEL in solo operation

MBC:
- Only selected eligible harness/model/effort profiles are benchmark candidates. Full means the frozen approved set within that setup, not every installed tool.
- Reuse compatible general evidence. A single-model user may benchmark only one profile or a few explicitly approved effort variants; no requirement to compare against other vendors or spend quota.
- Do not use missing scores to disqualify a model. Evidence is advisory and scoped; calibration does not grant execution privileges.

ADEL:
- Compile compact model-specific guidance deterministically, even with no Manager AI.
- Learn from authoritative finalized outcomes, preserve model/profile/version and attribution, separate self-report from verified evidence.
- Curator is a logical responsibility. Deterministic processing has zero inference overhead; optional semantic curation may use an approved profile in the same harness. A solo fixed model's curator must not silently invoke a different model.
- Keep current ADEL playbook/injection limits and project-local defaults. A self-curated lesson remains a candidate until validated; do not treat the model's own retrospective as independent evidence.
- Avoid a separate learning loop for every attempt, review or curator call. Keep finalized-round replay idempotent and all learning work bounded.

The router may skip ranking when a single model is pinned, but must not skip eligibility checks. Team Builder should return a one-worker configuration without manufacturing additional roles/calls. Planner should use minimal deterministic decomposition where appropriate, not require an AI-generated graph for simple work.

## 11. CrewWeave-managed versus native-managed

Coding agents may themselves implement planning, tool loops, custom agents or subagents. CrewWeave should not recreate a costly outer hierarchy around a useful native workflow merely to satisfy its own architecture.

| Ownership | Responsibility |
| --- | --- |
| CrewWeave-managed (default) | CrewWeave owns task/attempt boundaries, profile selection, effort, budget, session/checkpoint tracking and external quality. Disable unapproved native subagents or nested autonomous delegation using verified adapter controls. |
| Native-managed (optional) | Delegate a bounded unit of work to an approved native coordinator, observe available telemetry and verify the resulting artifact externally. Use only when relevant constraints can actually be enforced. |

One launched CLI process may perform multiple model calls internally even without native subagents. Separate outer CrewWeave dispatch count from observable provider inference calls, tokens, credits and cost. Never present one invocation as exactly one provider inference. Charge the outer reservation conservatively and report internal usage as unknown unless reliable telemetry is available.

Before using either mode, verify the harness can enforce the applicable model pin/allowlist, permissions, native-agent restrictions and concurrency/resource constraints. If the required guarantee cannot be enforced, reject that execution profile rather than assume a prompt disabling subagents is a security boundary. Native-managed needs explicit consent and an appropriate bounded policy; do not claim hard internal call/token/money caps where the provider does not expose enforceable controls.

Avoid uncontrolled nested orchestration: no worker directly calling external coding agents, recursively spawning CLI invocations, switching accounts or expanding the approved provider/model set. Outer time/process limits, safe workspace, trusted verifier authorization and human approval remain mandatory. If native session continuation is supported, bind session identity to the approved task/attempt context; otherwise use new attempts with verified checkpoints. Do not assume every CLI can safely resume or change its model/effort mid-session.

## 12. Safe mode transitions, recovery and budgets

Modes are selected as project defaults and approved for each applicable run/campaign. Runtime may recommend a switch based on verified task complexity, failed attempts or available profiles. A recommendation does not change authorization.

- Pause at a durable safe boundary, reconcile in-flight attempts and record the current artifact/evidence state.
- Validate the new topology, approved profiles, concurrency, native coordination, review rules, remaining campaign allocation and scope. Obtain new approval for material changes outside the approved envelope; do not silently expand from solo to team or one harness to many.
- Preserve finalized tasks, immutable artifacts, checkpoint references, current quality state, consumed/uncertain reservations and prior attempt history. Invalidate only evidence affected by a material task/artifact change according to core rules.
- Replan unfinished work through the validated graph policy; reuse compatible verified results rather than restart the entire project.
- Resume must preserve the frozen mode and approved execution scope. No duplicate invocations, automatic retry of unknown external outcomes, budget reset, auto-replay after cancellation or hidden fallback.

Every invocation, including optional MBC, planning, review, repair, curator and handoff AI, uses the same Unified Gateway. Enforce the aggregate campaign cap and purpose/task allocations atomically. Account for concurrent campaigns sharing applicable resource constraints. Do not bypass provider limits, use a new account or start a new campaign to replenish spent quota.

## 13. Proposed engineering shape

Reuse current runtime, DAG, adapters, approval and persistence; do not introduce four execution engines.

~~~text
src/
  execution/
    mod.rs
    policy.rs          # topology, harness/model constraints, review and ownership
    presets.rs         # four presets compiled into shared policy
    transitions.rs     # safe-boundary proposal, approval and recovery
  team.rs              # minimal solo and constrained team configurations
  router.rs            # eligibility before pin/ranking
  delegation.rs        # bounded ADEL instructions
  reasoning/           # ARE controller
  benchmark/           # MBC selection respects approved scope
  experience/          # outcome-based learning
  gateway.rs           # common authorization and durable reservation
  dag.rs
  runtime.rs
  journal.rs
  adapters/
~~~

Names are proposals. Prefer existing contracts and narrow code changes when feasible. A new module is not implementation acceptance: trace actual CLI/setup -> mode policy -> plan -> eligible selection -> gateway -> adapter -> artifact/evidence -> acceptance/learning. Cover legacy entrypoints where supported or explicitly migrate them; no parallel weaker path.

Suggested CLI/skill UX (names not yet committed): setup with mode/profile preview, run with approved project default or explicit override, mode/status inspection, policy diff and authorized transition. Provide minimal examples for one Qoder/Codex harness and a mock team; only add Claude Code/Copilot examples labeled runnable after adapter verification. Avoid a GUI or new dependency as a prerequisite.

## 14. Evaluation and product economics

Compare direct use of a well-configured single coding agent, Solo Fixed, Solo Adaptive, single-harness team and multi-harness team where eligible. Native-managed versus CrewWeave-managed can be an additional authorized comparison. Keep tasks, difficulty, acceptance criteria, permissions, effective resource bounds and review policy comparable; report cases where a fair comparison is impossible.

Measure first-pass/final acceptance, rework, elapsed time, human supervision, time to usable setup, actual outer dispatches, observable internal usage, accepted artifacts per budget, context overhead and quality/safety regressions. Include all additional planning, review, learning and calibration overhead in the comparison. A simpler mode may win on routine work; a team may justify its cost on complex work. Do not assume the most complex topology is best.

Use held-out tasks, fixed rubrics, independent evidence, comparable model profiles and uncertainty reporting. Separate the effect of topology from effort, model changes and playbook improvements when evaluating. Offline fixtures can prove policy enforcement, transitions and low mandatory dispatch counts; they cannot prove real model quality or cost uplift. Live tests require separate owner authorization.

Product success means users with one supported coding agent can derive measurable value without mandatory extra subscriptions or agent calls, and can choose more elaborate execution only when it pays off.

## 15. Proposed acceptance extension (P1-12; IT-67–IT-78)

Preserve original IT-01–IT-25, ADEL IT-26–IT-40, MBC IT-41–IT-54 and ARE IT-55–IT-66. These twelve criteria extend the proposed roadmap; they are not retroactive release blockers.

| ID | Required observable behavior |
| --- | --- |
| IT-67 | With only one supported eligible harness, production setup can preview, skip benchmark, approve and complete a safe solo workflow without another provider or AI role. Report unavailable unsupported choices honestly. |
| IT-68 | Fake adapter counters and adversarial requests show no inference outside the approved harness/profile set across setup, planning, execution, benchmark, review, learning, retry, resume and fallback. |
| IT-69 | Solo Fixed preserves the explicit model pin across tasks, retries and restart; approved same-model effort changes remain bounded. Unavailable/mismatched identity blocks as policy requires; no silent model substitution. |
| IT-70 | Solo Adaptive can select or switch among explicitly approved profiles in one harness based on comparable evidence, without another harness or a concurrent second AI slot. Unapproved fallback is rejected. |
| IT-71 | For a suitable task, solo execution uses a minimal worker path plus required deterministic/human gates, without mandatory separate Manager/Reviewer inference. Verify actual dispatch count and preserve acceptance, artifact and promotion requirements. |
| IT-72 | Single-harness team supports multiple logical roles and isolated sessions, serial or approved parallel, including pinned or allowed model selection; actual invocations respect concurrency, dependencies and artifact provenance. |
| IT-73 | Enabled MBC, ADEL and ARE use shared contracts and production paths in solo mode: zero benchmark calls on Skip, bounded opt-in calibration, compact verified learning and authorized effort changes. Disabled features preserve safe baseline behavior. |
| IT-74 | Self-check and same-model separate-session review cannot satisfy a stronger independent-review requirement; unavailable qualified review leads to human handoff/block, not acceptance or weakened rubric. |
| IT-75 | Test native coordination policy, unsupported enforcement, nested-agent requests, model pin and internal-usage uncertainty. No uncontrolled agent spawning or claim that outer dispatch count equals actual provider inference count. |
| IT-76 | Mode, model policy, active slot bound, approved scope, reservations and attempt history survive restart/cancel/recovery; no duplicate or unauthorized invocation, reset budget or uncontrolled replay. |
| IT-77 | Mode transition occurs at a safe checkpoint with required approval, preserved accepted evidence and shared budget; affected unfinished work is revalidated. Rejected/unauthorized expansion leaves the old policy unchanged. |
| IT-78 | Evaluation compares direct single-agent use and eligible FEM presets under comparable quality/resource constraints; detects regressions and accounts for orchestration overhead. Live uplift only after separately approved real evaluation; otherwise pending. |

Exercise production CLI/runtime paths with mock/fake adapters, invocation counters, exact request capture, verifier failure and policy-bypass fixtures, concurrent reservation tests, crash/restart and mode transition faults. Existing quality and safety tests must remain effective in every preset. No live subscription in ordinary CI.

A live demonstration with one verified harness may establish that FEM works for that harness. It does not certify all providers or all presets; report provider-specific coverage and unavailable capabilities explicitly.

## 16. Implementation sequence and open decisions

| Stage | Work and prerequisite |
| --- | --- |
| FEM-0 | Close relevant core safety findings: scope binding, capability validation, durable budget/intent, artifact/quality, process/path safety and recovery. Define shared typed mode policy. |
| FEM-1 | Implement minimal Solo Fixed and Solo Adaptive through existing gateway and validated task/runtime path. Prove no mandatory extra inference and no unsafe fallback. |
| FEM-2 | Extend to constrained single-harness team and preserve multi-harness behavior. Bind topology/concurrency and safe mode transitions to approval. |
| FEM-3 | Integrate optional MBC/ADEL/ARE and accurate reports across modes. Add native-managed only where capability and enforcement are verified. |
| FEM-4 | Verify offline integration and separately authorized Windows live use; compare with direct single-agent baseline and document actual supported adapter/mode coverage. |

Implement mock/fake-adapter acceptance first. Use Qoder's verified baseline as the first live target if approved and relevant. Validate Codex independently; future Claude Code/Copilot adapters follow the normal adapter contract, official documentation, provider policy and explicit live verification. Do not require those new adapters or extra OS support to ship the core FEM policy.

Open questions: exact config and CLI naming, capability/telemetry of installed CLI versions, enforceability of native subagent and strict actual-model restrictions, per-task risk/review policy, concurrency limits and comparative value of native versus external orchestration.

**Definition of done:** a user can operate CrewWeave safely with a single supported coding agent, optionally pin one model or allow adaptive selection, with a minimal serial workflow and unchanged quality gates. Team presets use the same authorized runtime. Optional learning, calibration and reasoning controls work within the selected scope; recovery and mode transitions preserve evidence and resource accounting. Report offline acceptance separately from real provider verification and measured product benefits.

No live inference, new provider integration, code change or release authorization is granted by recording this design.
