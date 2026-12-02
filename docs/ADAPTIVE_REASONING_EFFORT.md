# Adaptive Reasoning Effort & Hierarchical Escalation (ARE)

**Status:** Proposed design / product extension — not implemented or benchmarked by this document.
**Design date:** 2026-12-02.
**Scope:** CrewWeave, Windows x64 first, Rust-first, local-first, provider-agnostic.
**Companion designs:** [Model Benchmark & Calibration (MBC)](MODEL_BENCHMARK_CALIBRATION.md), [Adaptive Delegation & Experience Learning (ADEL)](ADAPTIVE_DELEGATION_EXPERIENCE_LEARNING.md).
**Related requirements:** [Roadmap](ROADMAP.md), [Agent instructions](../AGENTS.md), [Security policy](../SECURITY.md), [Windows product completion GOAL at reviewed revision](https://github.com/nmtuong97/crew-weave/blob/b7696156286d5341938f8f957b95ff5d75078495d212289a3b452031a1160ecb/docs/WINDOWS_PRODUCT_COMPLETION_GOAL.md).

This proposal addresses how much reasoning effort to spend on a task, who may decide to change it, when to stop, and how to hand work back to a parent agent. It does not change the existing release gate, close independent review findings, authorize live inference or merge PR #1. P1-11 and IT-55–IT-66 are proposed extension requirements.

**Companion design:** [Flexible Execution Modes (FEM)](FLEXIBLE_EXECUTION_MODES.md) applies the Reasoning Envelope and deterministic controller to solo execution without mandatory parent-agent inference. A pinned model may change only approved effort settings, not model identity; adaptive model fallback stays within the approved set. Root handoff goes to the human or blocked state, and mode transitions cannot reset budgets, widen scope or weaken verification.

## 1. Executive summary (Tiếng Việt)

CrewWeave không nên mặc định dùng thinking cao cho tất cả nhiệm vụ, cũng không nên bắt mọi nhiệm vụ bắt đầu ở Low rồi tăng tuần tự. Mục tiêu là chọn mức suy luận vừa đủ để đạt tiêu chuẩn chất lượng, xét độ khó, rủi ro, năng lực model, chi phí, thời gian và kinh nghiệm đã kiểm chứng.

Hai hướng được phân tích:

- **Top-down:** agent tầng trên đánh giá nhiệm vụ, đề xuất model, thinking khởi điểm, các mức được phép, giới hạn attempt và ngân sách cho tầng dưới. Kiểm soát tốt nhưng có thể đánh giá sai độ khó hoặc trở thành nút thắt.
- **Bottom-up:** agent tầng dưới chủ động đề xuất tăng thinking khi có bằng chứng cần suy luận sâu hơn. Rust Runtime thực hiện attempt mới nếu nằm trong phạm vi được duyệt. Giảm tương tác không cần thiết với tầng trên nhưng cần chặn loop vô hạn, retry vô ích, phình context và vượt quota.

**Phương án chốt: Hybrid Reasoning Control.** Tầng trên quyết định chiến lược và phạm vi tự chủ (Reasoning Envelope); tầng dưới có quyền đề xuất tiếp tục trong phạm vi đó; runtime quyết định và thực thi qua Unified Gateway. Không cho worker tự gọi CLI, tự mở campaign hoặc tự tăng quyền. Mặc định đề xuất một attempt đầu và tối đa một lần tăng thinking có căn cứ; nhiệm vụ khó có thể được duyệt nhiều hơn hoặc bắt đầu ngay ở mức cao. Dừng khi đạt quality gate, hết ngân sách hoặc không còn tiến triển; chuyển giao ngay khi thiếu quyền, thiếu context ngoài phạm vi, lỗi môi trường hoặc cần replan, không bắt buộc dùng hết lượt.

Handoff phải cô đọng: mục tiêu, tiến độ đã kiểm chứng, chuỗi attempt/thinking, lỗi còn lại, phương án đã thử, artifact/evidence references, ngân sách còn lại và đề xuất tiếp theo. Không bàn giao raw chain-of-thought. Tầng trên chỉ nhận thông tin cần thiết để tiếp tục hoặc thay đổi chiến lược. Không gọi thêm Manager chỉ để báo cáo từng attempt nếu runtime có thể tổng hợp xác định.

MBC sẽ cung cấp bằng chứng sơ bộ về năng lực theo model × effort × task class trong campaign do user duyệt. ADEL học chiến lược chọn effort và escalation từ outcome thực tế, với giới hạn playbook/context đã có. Unknown usage không đồng nghĩa miễn phí. Chi phí của mọi lần thực hiện, review, rework và handoff phải được tính chung trong phạm vi được phép.

## 2. Existing integration reference and gap

At the reviewed integration revision b769615, the Model, Candidate and AgentRequest contracts already carry effort information. The [router](https://github.com/nmtuong97/crew-weave/blob/b7696156286d5341938f8f957b95ff5d75078495d212289a3b452031a1160ecb/src/router.rs#L166-L174) chooses a supported effort mostly through static role preferences:

| Role | Observed preference order |
| --- | --- |
| Architect / Reviewer | high, xhigh, medium, low |
| Manager / Specialist | medium, high, low |
| Assistant | low, minimal, medium |

The [gateway](https://github.com/nmtuong97/crew-weave/blob/b7696156286d5341938f8f957b95ff5d75078495d212289a3b452031a1160ecb/src/gateway.rs#L82-L89) validates an effort string against a static list; that alone does not prove it is supported by the particular model, adapter or approved scope. The [Codex adapter](https://github.com/nmtuong97/crew-weave/blob/b7696156286d5341938f8f957b95ff5d75078495d212289a3b452031a1160ecb/src/adapters/codex.rs#L212-L252) forwards a supplied effort as model_reasoning_effort configuration. This source inspection is not live confirmation that all models honor all settings. The main branch publication of this design does not imply that those integration implementations are present on main.

The key gap is adaptive, evidence-based attempt policy, not the absence of an effort field. A simple reviewer task does not automatically require high effort; a specialist investigating a concurrency defect may need a high initial effort. Reuse the current contracts and gateway rather than introduce a separate agent execution system.

Four linked decisions:
- Router: who is eligible and suitable?
- ADEL: what instruction pattern helps that profile?
- ARE: what effort, attempt strategy and resource envelope are justified?
- Hierarchical escalation: when and to whom should unfinished work be handed off?

## 3. Provider capability and terminology

Reasoning effort is a provider/model-specific execution parameter or mode, not a universal scale or an assurance of quality. Some providers expose multiple settings, some a fixed setting, some an automatic mode, and others no documented control. Values such as low, medium, high, xhigh, minimal, none or max are illustrative, not a common contract across every CLI.

Maintain an adapter-owned, versioned capability descriptor containing supported effort values, verified ordering when available, default/fixed/automatic mode, configuration mechanism, session continuation compatibility, source/provenance and freshness. Keep requested effort separate from provider-reported effective effort; report UNKNOWN if actual application is not observable. Never infer it from response length or an agent's self-report. A prompt asking a model to think harder is not equivalent to configuring provider reasoning effort.

Read current official provider/CLI documentation and test supported local adapter versions before implementation. Do not guess provider flags, hard-code a universal effort ladder, manipulate internal hidden reasoning, or assume a session supports mid-conversation effort changes. Prefer a new authorized attempt with verified checkpoint and bounded handoff unless safe, documented continuation is supported and validated. Do not extract or store raw chain-of-thought. Antigravity remains human-handoff-only.

If effort ordering is unknown, automatic escalation is not eligible. A fixed-effort model may still be useful; represent its fixed/unknown capability honestly, use appropriate rework or model handoff and never silently map a requested effort to a stronger setting. Unsupported requested settings must be rejected before dispatch rather than ignored.

## 4. Comparison of control strategies

| Criterion | Top-down | Bottom-up (runtime-mediated) |
| --- | --- | --- |
| Global planning and budget allocation | Strong; parent sees competing tasks | Needs delegated budget and hard boundaries |
| Knowledge of actual difficulty | May mispredict before execution | Worker can report concrete blockers and progress |
| Coordination overhead | Parent may need to decide after every failure | Routine local adjustments can avoid parent inference |
| Autonomy | Limited | High within approved envelope |
| Overthinking risk | High initial choice may waste resources | Repeated effort escalation may waste resources |
| Risk-sensitive work | Parent can enforce effort floors and review | Requires runtime to enforce floors, ceilings and quality |
| Parallel scalability | Parent can become a bottleneck | Better if reservations and termination are correct |
| Failure attribution | Parent may have limited local evidence | Worker self-assessment may be wrong or manipulated |

### Top-down control

Parent analyzes goal, task class, risk, acceptance criteria, compatible capability evidence and experience. It proposes a selected profile, initial effort, allowed alternatives, attempt limit and cost/time allocation. A fixed mode is valid for predictable or risk-sensitive tasks, or when the owner wants strict control. A parent may start high when complexity is evident instead of forcing low-effort failures.

### Bottom-up control

Worker submits an artifact or structured status with verified progress references and a reason for further work. It may request a different allowed effort, repair with the same effort, clarification or handoff. This request is data, not authorization. The runtime validates the cause and envelope, reserves another call, and performs the new invocation through the gateway. The worker never directly executes another provider invocation outside the gateway.

A worker claim of completion is a submission only. The relevant deterministic verifier, reviewer and human acceptance rules determine the actual outcome. A worker claim that it needs more reasoning is likewise insufficient by itself; inspect objective evidence and progress where possible.

## 5. Chosen architecture: Hybrid Reasoning Control

~~~mermaid
flowchart TD
    H[Owner-approved execution policy] --> P[Parent planner / manager]
    P --> R[Eligible profile and initial effort]
    R --> E[Validated Reasoning Envelope]
    E --> D[Adaptive delegation compiler]
    D --> G[Unified gateway: authorize and reserve]
    G --> W[Worker attempt at selected effort]
    W --> Q[Verification and failure classification]
    Q -->|Quality gate passed| S[Submit accepted evidence or required review]
    Q -->|Evidence supports more reasoning or repair| C[Deterministic effort controller]
    Q -->|Blocked or no useful progress| T[Compact handoff to parent]
    C -->|Allowed, affordable, useful| D
    C -->|Limit reached or request invalid| T
    T -->|Authorized replan / alternate profile| P
    Q --> J[Attempt journal and finalized outcome]
    J --> A[ADEL experience]
    B[MBC calibration] --> R
    A --> R
~~~

Parent proposes strategy; child reports actual evidence and requests; deterministic controller enforces limits. This applies recursively to any agent role that delegates, including managers and reviewers, but an agent cannot authorize itself or its descendants to exceed inherited permissions or budgets. Root-level unresolved issues return to the human or a blocked state.

ARE is a control component in Rust, not an additional mandatory model call. A parent inference for reassessment is optional and budgeted. The runtime may handle an already approved, deterministic next step without contacting the parent. Preserve the single-agent/simple-path option and allow ARE to be disabled in favor of an explicit fixed-effort policy.

## 6. Reasoning Envelope contract

Illustrative logical contract (not an implemented schema):

~~~json
{
  "schema_version": 1,
  "strategy": "hybrid",
  "profile_ref": "approved-profile",
  "initial_effort": "low",
  "allowed_efforts": ["low", "medium", "high"],
  "max_effort": "high",
  "max_attempts": 3,
  "max_effort_escalations": 2,
  "allow_self_escalation": true,
  "allow_same_effort_repair": true,
  "escalate_on_no_progress": true
}
~~~

The three-attempt example is a configurable upper bound, not the default. Proposed default: one initial attempt plus at most one additional attempt with evidence-backed justification (one effort increase when appropriate). Increase the limits only for an owner-approved more complex task. A limit is a ceiling, never a required number of attempts. Count all actual or conservatively charged attempts, not just successful ones.

The production envelope must additionally bind task and parent identities, approved task/graph/scope digest, eligible provider/model and exact allowed effort settings, risk-based floor if any, call allocation, timeout/deadline, concurrency limits, escalation/handoff and fallback policy, allowed context sources, verifier/review requirements and campaign reference. Represent strategies such as fixed/top_down, worker_adaptive and hybrid explicitly; do not confuse them with native provider automatic modes.

Validate initial effort, allowed set and transitions against the provider-specific capability descriptor and owner-approved scope. A child envelope cannot expand its parent's authority. The manager's proposal is not sufficient authorization. Revalidate the exact selected setting and request before every gateway invocation. Material changes outside the approved envelope require renewed approval.

A change of effort is a new execution profile for evidence and experience matching. Recompile only relevant advisory context for that profile, preserving the original approved task and verified checkpoint. Use the ADEL bounds, including at most three retrieved rules and 512 UTF-8 bytes / 200 measured tokens for the injected experience section. An effort change must not quietly expand permitted data, sandbox mode, files or tool access.

## 7. Initial effort selection and escalation policy

Choose effort using task class, complexity, risk, relevant calibration/experience, current availability and budget. The following are illustrative heuristics only, translated to real supported settings by the adapter:

| Task class | Possible starting effort | Possible ceiling |
| --- | --- | --- |
| Routine formatting or schema conversion | low, or deterministic local tool | medium |
| Ordinary implementation and unit tests | low/medium | high |
| Complex debugging and concurrency | medium/high | xhigh if supported and approved |
| Architecture / difficult design | high when difficulty is clear | xhigh if approved |
| Security-critical analysis | policy-defined risk floor | approved profile-specific ceiling |
| Simple review | low | medium |
| Complex independent review | medium/high | approved higher effort |

Do not assign high effort based solely on role seniority. Do not require all tasks to traverse low, medium and high in order. Skip an intermediate level where evidence and policy justify it. Reassess independently for each task; a successful high-effort attempt is not a reason to make all later tasks high effort. Low effort does not mean relaxed acceptance requirements.

Distinguish:
- **Vertical effort escalation:** same model, another allowed effort.
- **Same-effort repair:** correct instruction, context or artifact without increasing reasoning.
- **Horizontal model escalation:** select another eligible profile where expected utility is better.
- **Hierarchical handoff:** return to parent for clarification, decomposition, model choice or approval.
- **Block/terminate:** unsafe, unauthorized, exhausted or infeasible operation.

A small model at high effort is not necessarily better or cheaper than a more capable model at medium. Evidence, not tier labels, should drive this trade-off. Fallback cannot be used to circumvent provider quota, policy or user authorization.

### Failure classification and next action

| Observed cause | Preferred response |
| --- | --- |
| Reasoning difficulty; concrete progress but unresolved logic | Consider higher supported effort within envelope |
| Malformed schema or instruction mismatch | Targeted repair or clearer instruction, often same effort |
| Missing context within approved data scope | Supply bounded relevant context |
| Ambiguous requirements or unavailable required context | Handoff to parent/human; no blind retry |
| Task too broad or inconsistent dependencies | Replan/decompose under normal graph approval |
| Repeated equivalent failure or no progress | Change strategy/model or handoff early |
| Capability or effort unsupported | Select eligible approved alternative or block |
| Quota, authentication or permission failure | Stop or approved policy-compliant handoff; not a thinking failure |
| Tool, adapter, verifier or environment failure | Diagnose infrastructure; no automatic effort increase |
| Safety violation, destructive conflict, invalid provenance | Fail closed; report immediately |
| Unknown or contradictory evidence | Conservative block or parent decision, not unlimited exploration |

Use ADEL's root-cause categories. Separate quality-driven rework from infrastructure retry. Do not misattribute a provider refusal, unsupported interface or policy constraint to inadequate intelligence. Increasing thinking must not be used to overcome a safety refusal or to bypass authorization.

Progress signals should come from objective checks when available (fewer failing tests, resolved reproducer, verified artifact diff, newly satisfied acceptance criteria), not merely longer explanations or self-reported percentages. Detect duplicate artifact digests, repeated failure signatures and oscillating strategies. Bound same-effort retries and effort changes by the same attempt budget. Stop early when no permitted useful action remains.

## 8. Attempt state, verification and handoff

A single logical task may have multiple attempts. Each attempt has immutable identity, selected profile, requested/effective effort provenance, request and context digest, reservation ID, workspace/checkpoint identity, timeout, output/evidence references and verified outcome. Record the reason for selecting or changing effort. Persist state before launching; do not overwrite prior attempt evidence.

Suggested decision statuses (separate from authoritative task acceptance state):

| Status | Meaning and action |
| --- | --- |
| COMPLETED | Worker claims result ready; submit for required verification/review |
| NEEDS_MORE_REASONING | Request a higher effort with concrete blocker and progress |
| NEEDS_CONTEXT | Request missing data; check approved scope |
| NEEDS_REPLAN | Ask parent to revise task/dependencies |
| NO_PROGRESS | Stop equivalent retries; alternate strategy or handoff |
| EFFORT_LIMIT_REACHED | No more permitted effort escalation |
| ATTEMPT_BUDGET_EXHAUSTED | No remaining authorized attempt allocation |
| BLOCKED | Cannot safely or usefully continue |
| INTERRUPTED_UNKNOWN | Reconcile state and charge conservatively; do not replay automatically |

Example structured worker request:

~~~json
{
  "status": "needs_more_reasoning",
  "reason_code": "complex_root_cause",
  "current_effort": "medium",
  "requested_effort": "high",
  "verified_progress_refs": ["evidence-reproducer"],
  "remaining_problem": "Synchronization invariant unresolved"
}
~~~

The runtime validates the schema, attempt and evidence identities, not just the model's description. Failed attempts remain failed even if a later attempt succeeds. Acceptance and promotion remain bound to the exact artifact and review/verifier digests. If partial artifacts from earlier attempts are reused, stage and verify them through the existing immutable artifact pipeline; do not overwrite the active project or rely on mutable shared worker directories.

Resume uses the original approved envelope and frozen attempt/experience snapshot. Completed attempts are not replayed. An interrupted attempt with unknown external outcome is marked conservatively, reconciled and never automatically duplicated. Cancellation, deadlines and attempt limits must apply to the whole escalation chain, not reset when effort or parent changes.

### Compact hierarchical handoff

When work is accepted or local autonomy ends, produce a deterministic summary whenever possible, with additional semantic summarization only if required and authorized. Do not invoke the parent just to relay routine progress; notify/dispatch it when a decision is actually needed.

~~~yaml
task_id: synthetic-concurrency-task
status: EFFORT_LIMIT_REACHED
attempts:
  - effort: low
    outcome: failed
  - effort: medium
    outcome: partial
  - effort: high
    outcome: partial
verified_progress:
  - Reproducer confirmed
  - Shared-state conflict identified
remaining_problem:
  - Synchronization invariant unresolved
evidence_refs:
  - attempt-1-result
  - attempt-2-verifier
  - attempt-3-staged-artifact
recommendation: Replan or select an eligible expert profile
remaining_budget:
  worker_calls: 0
  parent_reserve_available: true
~~~

This synthetic example assumes three authorized attempts, not the default. In production the runtime generates attempt history, verified status, artifact digests and remaining budget from authoritative records. The model may suggest a next action; it cannot certify the remaining budget itself.

Include original goal/scope reference, acceptance criteria still unmet, what was tried and which approaches failed, current verified checkpoint, blocking cause, risks, remaining allowed calls/time and a concise recommendation. Preserve evidence references rather than include raw logs, secrets or hidden reasoning. A proposed ordinary handoff budget is 500–800 measured tokens with a hard maximum of 3,200 UTF-8 bytes, including metadata rendered into the handoff; enforce the lower applicable limit and use references for overflow. Keep required safety-critical status and identifiers intact; if a bounded handoff cannot safely communicate necessary information, mark it incomplete and require scoped evidence retrieval or human review.

Parent may accept a valid completed result, issue clarified instructions, authorize an in-scope next step, replan, select another eligible profile, request owner approval or terminate. Do not force the child to exhaust effort or calls before early handoff. Root-level handoff and the final report distinguish accepted work, unresolved work, failed attempts, escalation decisions and actual resource usage.

## 9. Hierarchical budget and quota accounting

A parent assigning five workers three attempts each could consume 15 worker calls before any review or planning. Maintain inherited budgets across campaign, run, parent and task. Atomically reserve from the common campaign cap and applicable child allocation before every inference; charge attempted, failed and uncertain calls conservatively. Transfer unused allocations only through an explicit authorized runtime operation, never by resetting limits or opening a new campaign.

Illustrative 20-call allocation:

| Purpose | Calls |
| --- | ---: |
| Parent planning | 2 |
| Worker execution and local escalation | 12 |
| Independent review | 3 |
| Parent handoff/replan contingency | 3 |
| Total | 20 |

Worker self-escalation cannot consume protected reviewer or contingency allocations. If a required independent review can no longer be afforded, block further optional work rather than produce unreviewable artifacts. Parallel workers, nested delegation, restart, fallback and parent replan share the same hard campaign accounting. No recursive unlimited escalation and no quota bypass. Apply explicit time and context caps as well as call caps.

Provider effort settings are not a reliable hard token or monetary cap. Show unknown actual usage honestly; reject requirements for hard caps the provider/adapter cannot enforce. Record effort-specific elapsed time, observable usage and provenance, and known cost only where comparable. Never equate zero reported Qoder tokens with zero cost.

### Expected-cost reasoning

Simplified illustration: low-effort attempt costs L, high-effort attempt costs H, and p is the probability a low attempt passes the same quality gate. Low followed by high on failure has expected cost L + (1-p)H. Relative to high immediately, the simplified break-even is p > L/H.

For L=1, H=3 and p=0.7, the adaptive expected cost is 1.9 rather than 3 units. This is illustrative, not observed pricing or a measured gain. The formula assumes high solves remaining cases to equivalent quality; it ignores repeated context, review, handoff, delay and unequal success rates. A real policy should optimize cost and latency per accepted task under a quality constraint, accounting for failed tasks and all overhead. If costs or probabilities are unreliable, use conservative bounded heuristics rather than invented numerical estimates.

## 10. Integration with MBC and ADEL

### MBC: capability × effort calibration

An explicit MBC campaign may evaluate selected model/effort profiles on comparable role-relevant fixtures. Do not automatically expand every selected model into every effort × task-class combination. Start with an approved baseline effort, then choose informative comparisons where the expected downstream value justifies additional calls. Full mode covers only the exact frozen owner-approved profiles and declared suite.

Keep requested/effective effort and compatibility metadata in calibration records, along with independent task groups, rubric, quality, latency, calls and measured usage. Compare profiles on identical acceptance standards and comparable cases; avoid benchmark leakage. Distinguish unknown from unsupported and unmeasured from failed. Example: formatting may show little gain from higher effort while debugging may benefit, but this remains a hypothesis until verified for the particular profile. Never publish invented capability scores.

### ADEL: effort experience

Use the shared profile/evidence contracts and bounded playbook rather than another independent memory system. Example candidate rules (illustrative, not findings about named models):
- Routine structured output may pass at the lowest tested effort.
- For a verified complex debugging class, a higher starting effort may avoid repeated rework.
- Increasing from high to a higher setting may offer little marginal gain; consider another profile.
- A concrete checklist may improve acceptance more than effort escalation.
- Repeated identical failure is a reason to change strategy, not automatically raise effort again.

Retain actual sequence of efforts, attempt outcome, verifier/reviewer verdict, attribution, first-pass vs final acceptance, rework, context, elapsed time and total calls. Never label a task that passed at attempt three as first-pass success. Keep failed/interrupted/infrastructure outcomes distinct. Record observed improvement after a change without assuming the effort caused it; instruction, context and artifact changes may confound the comparison.

ADEL learns from authoritative finalized outcomes only and can contradict, decay or quarantine provisional MBC/ARE experience. Retrieved advice must remain within existing rule and context budgets. Experience may recommend a starting effort or handoff policy but cannot expand allowed effort settings, budgets, permissions or quality requirements. No mandatory curator call for each attempt; process finalized rounds deterministically, batch novel evidence within approved budget.

## 11. Safety prerequisites and source integration

The open review issues at the reference revision remain independent prerequisites for live ARE: complete approval binding, actual provider/model/capability/effort eligibility, durable campaign reservations and intent, immutable artifact provenance, safe path/staging/rollback, required verifier/review gates, accurate journal outcomes, Windows containment, cancellation, restart and queue consistency.

An adapter metadata list and a valid effort string are not authorization. Before enabling automatic effort changes, the gateway must verify the approved profile, effort and transition against trusted adapter capability and the full execution scope. Every path (legacy where supported, DAG, planner, reviewer, retry, MBC and ADEL curator) uses the same budgeted execution boundary. No new direct adapter invocation or agent-managed CLI loop.

Suggested Rust layout (names are proposals):
~~~text
src/
  reasoning/
    mod.rs
    contracts.rs       # ReasoningEnvelope, attempt decisions and handoff
    policy.rs          # bounds, inheritance, supported transitions
    estimator.rs       # task difficulty / evidence-based heuristics
    controller.rs      # deterministic next-attempt and stop decisions
    escalation.rs      # parent handoff and approved profile alternatives
    evaluation.rs      # policy fixtures and comparison
  benchmark/           # MBC effort calibration
  experience/          # ADEL evidence and compact playbooks
  delegation.rs        # compile selected profile and guidance
  router.rs
  gateway.rs
  budget.rs
  journal.rs
  dag.rs
  runtime.rs
  adapters/
~~~

Reuse the current Rust contracts, adapter metadata, scheduler and storage. Do not add a new inference agent just to implement the controller. Preserve fail-closed path/process policy, no live inference in ordinary CI, no auto-install of CLIs, no added provider or platform requirement. Provide an inspectable effort plan and attempt/handoff trace; exact CLI flags should follow project conventions. Offline fixed-effort fallback and explicit disablement must work.

## 12. Evaluation

Compare the following strategies on held-out comparable tasks with the same model eligibility, acceptance gates, data scope and resource ceilings:
1. Fixed high effort (where available and authorized).
2. Top-down parent-selected effort with parent-controlled changes.
3. Bottom-up runtime-mediated worker escalation.
4. Hybrid envelope and bounded worker escalation.
5. Optionally fixed default/low and single-agent baselines to detect unnecessary orchestration.

Measure final quality, first-pass acceptance, accepted tasks per budget, calls per accepted task (including reviews and parent handoffs), quality-driven rework, time to completion, supervision time, context overhead and observed cost/usage with provenance. Record failure causes, effort transition frequency, wasted/no-progress attempts and task classes where starting high is preferable. Do not choose the strategy with the lowest raw cost if it lowers acceptance quality or violates risk policy.

Freeze benchmark/fixture versions, effort-profile compatibility and rubrics, use independent tasks/repetitions, counterbalance order where practical and report uncertainty/negative results. Separate efficacy of effort adaptation from instruction improvements and model switching. Offline fake adapters can prove controller semantics and exact invocation settings, not real quality uplift. Live comparisons require owner-approved campaign plans; do not claim savings before measuring them.

## 13. Proposed acceptance extension (P1-11; IT-55–IT-66)

Preserve the original IT-01–IT-25, ADEL IT-26–IT-40 and MBC IT-41–IT-54. The following twelve criteria extend the proposed roadmap, not the already reviewed release scope.

| ID | Required observable behavior |
| --- | --- |
| IT-55 | Discover versioned provider/model effort support, ordering and provenance; fixed/unknown/unsupported values cannot be silently escalated or misrepresented as applied. |
| IT-56 | Parent proposes initial effort and Reasoning Envelope; validate against owner scope, role, risk and budget. Changes outside scope fail closed; difficult tasks may start high. |
| IT-57 | Worker structured requests can trigger bounded runtime-mediated escalation, same-effort repair or early handoff; no worker-direct provider call or self-authorization. |
| IT-58 | Capture actual adapter request/config in a fake executable and prove a new allowed effort reaches the provider invocation; unsupported effort is rejected before subprocess launch. Real effective effort remains unknown unless provider reports it. |
| IT-59 | Stop local attempts on verified success and follow required reviewer/acceptance gates; do not perform extra escalation just to exhaust a limit. Self-reported completion alone cannot pass. |
| IT-60 | Test reasoning difficulty, missing context, schema failure, repeated no-progress, quota/auth, tool failure and unsafe cases; choose appropriate repair/handoff/block instead of blindly increasing effort. |
| IT-61 | Concurrent and nested workers enforce effort ceiling, attempt/deadline limits, inherited and shared campaign budgets; preserve reviewer/contingency allocation; failed/unknown calls are accounted for. |
| IT-62 | Compact handoff conveys authoritative attempt history, artifact/evidence identities, unresolved criteria, resource state and recommendation; enforce byte/token bounds, redaction and no raw chain-of-thought. |
| IT-63 | Resume/cancel/restart preserves frozen request, effort history, reservations and evidence; completed attempts not replayed, uncertain external outcomes reconciled rather than duplicated. |
| IT-64 | MBC can preview and score explicitly selected model/effort combinations with shared approval and budget; no automatic Cartesian expansion or fabricated scores. |
| IT-65 | ADEL learns scoped effort/transition experience from verified outcomes, including first-pass vs final acceptance, contradictions and attribution; fallback retrieves compatible advice without expanding authority. |
| IT-66 | Evaluation compares fixed high, top-down, bottom-up and hybrid under equal quality/resource constraints; fixture regression can fail, live economic/quality uplift reported only after authorized comparative evaluation. |

Tests must exercise actual production entrypoints and the common gateway, not only helper functions. Use fake adapter counters and request capture, fault injection, parallel reservation tests, malformed request/unsupported effort fixtures, no-progress and early-success cases, recovery/cancellation tests and protected-review budget assertions. Test that an attempt at increased effort cannot promote an unreviewed artifact or overwrite evidence. Normal CI must not consume live quota.

## 14. Implementation sequence and open decisions

- **ARE-0 — Safety closure and contracts:** resolve relevant core findings; bind provider-specific effort capability and exact execution envelope to approval; ensure authoritative attempt outcomes and durable budget.
- **ARE-1 — Top-down policy:** initial effort selection, fixed/adaptive strategy, parent proposals, risk floors and explicit allowed transitions; deterministic decision trace and safe fixed baseline.
- **ARE-2 — Bottom-up loop and handoff:** validated structured requests, bounded repair/escalation, early termination, compact reports, runtime-controlled retry, nested budgets and safe resume.
- **ARE-3 — MBC/ADEL integration:** selected effort calibration, compatible profile retrieval, effort-specific metrics and compact validated experience.
- **ARE-4 — Evaluation and controlled rollout:** offline integration acceptance, separately authorized real comparisons and evidence-backed policy adjustment.

These are proposed delivery stages, not extra current release blockers. Avoid implementing a complex optimizer before the deterministic bounded controller works. User configuration and measured outcomes should drive actual risk floors, attempt ceilings, supported effort mapping, no-progress thresholds, handoff limits and economic selection. Unknown provider semantics, version changes and cost telemetry remain open implementation/evaluation questions.

**Definition of done:** the accepted task scope controls every effort change; the actual selected setting is passed through the provider adapter; verified progress determines whether to stop, repair, escalate or hand off; all attempts are durably accounted for; the parent receives compact actionable evidence; ADEL/MBC learn or calibrate only within approved bounds. Report offline functional verification separately from live evidence of better quality or lower cost. Do not claim measured benefits, provider compatibility or production readiness without evidence.

No live inference, code changes or release authorization is granted by this document.
