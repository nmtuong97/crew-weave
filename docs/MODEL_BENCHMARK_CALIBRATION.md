# Model Benchmark & Calibration (MBC)

**Status:** Proposed design / product extension. Not implemented, benchmarked or accepted by this document.
**Design date:** 2026-12-02.
**Scope:** CrewWeave, Windows x64 first, Rust-first, local-first, provider-agnostic.
**Companion specification:** [Adaptive Delegation & Experience Learning (ADEL)](ADAPTIVE_DELEGATION_EXPERIENCE_LEARNING.md).
**Planning and constraints:** [Roadmap](ROADMAP.md), [Agent instructions](../AGENTS.md), [Security policy](../SECURITY.md).
**Integration reference:** [PR #1](https://github.com/nmtuong97/crew-weave/pull/1), reviewed revision [b769615](https://github.com/nmtuong97/crew-weave/commit/b7696156286d5341938f8f957b95ff5d75078495d212289a3b452031a1160ecb), [Windows product completion GOAL](https://github.com/nmtuong97/crew-weave/blob/b7696156286d5341938f8f957b95ff5d75078495d212289a3b452031a1160ecb/docs/WINDOWS_PRODUCT_COMPLETION_GOAL.md).

This design extends the earlier ADEL proposal with initial calibration and controlled recalibration. It does not supersede the existing Master GOAL or release gate, approve live calls, change provider policies or imply that the integration candidate has been merged into main.

**Companion design:** [Adaptive Reasoning Effort & Hierarchical Escalation (ARE)](ADAPTIVE_REASONING_EFFORT.md) uses task-class calibration across explicitly selected model/effort profiles to choose initial effort and bounded transitions. Do not silently expand the benchmark into every effort combination. Keep effort support, actual coverage, usage provenance and uncertainty explicit; compare strategies only under owner-approved campaigns and equivalent quality gates.

**Companion design:** [Flexible Execution Modes (FEM)](FLEXIBLE_EXECUTION_MODES.md) allows setup with only one supported coding agent or a pinned model. Benchmark selection and Full coverage remain restricted to the exact eligible owner-approved profiles of that setup; Skip and compatible cache reuse need no inference. Calibration does not authorize another harness, model or team topology.

## 1. Executive summary (Tiếng Việt)

CrewWeave cần giải quyết vấn đề cold start: khi mới setup dự án, hệ thống chưa có đủ dữ liệu thực tế để lựa chọn model và biết cách giao việc phù hợp.

MBC bổ sung một bước benchmark tùy chọn sau discovery và trước đề xuất đội ngũ cuối cùng. Hệ thống liệt kê các coding agent, model và reasoning effort có thể sử dụng; kiểm tra dữ liệu benchmark còn tương thích đã có; đề xuất phạm vi đánh giá phù hợp mục tiêu dự án. Người dùng có thể bỏ qua, chọn danh sách model, chọn nhóm đề xuất hoặc chạy toàn bộ profile đủ điều kiện. Không tự động gọi inference trong quá trình discovery, preview, setup mặc định hay khi phát hiện model mới.

Trước khi chạy, bắt buộc hiển thị bài kiểm tra, model profile, số lượt gọi tối đa theo từng provider, ngân sách toàn campaign, quyền thực thi, dữ liệu sẽ gửi, thời gian giới hạn và chi phí ước tính nếu có nguồn đáng tin cậy. Chi phí token/credit chưa biết phải hiển thị UNKNOWN, không được giả định miễn phí. Chỉ thực thi sau khi người dùng phê duyệt phạm vi cụ thể.

Benchmark có hai tầng: General Benchmark dùng bộ bài kiểm tra tổng quát có thể tái sử dụng và Project Calibration cho nhiệm vụ đặc thù. Đánh giá theo năng lực và vai trò, không xếp hạng mọi model bằng một điểm tổng hợp thiếu ngữ cảnh. Ngoài chất lượng thực hiện, Delegation Calibration so sánh một số cách giao việc phù hợp để tạo kinh nghiệm ban đầu.

Kết quả gồm Capability Profile, khuyến nghị vai trò và Initial Model Playbook dưới dạng kinh nghiệm sơ bộ. MBC và ADEL dùng chung các hợp đồng về model profile, bằng chứng và kinh nghiệm cô đọng, nhưng phân biệt nguồn benchmark với dữ liệu vận hành thực tế. Không tự động biến vài lần thử thành kết luận chắc chắn về model.

Mọi lượt inference, kể cả planner, reviewer, repair và curator của benchmark, phải đi qua Unified Execution Gateway, cùng cơ chế phê duyệt và campaign budget. Antigravity giữ nguyên human-handoff-only. Benchmark không được cấp quyền vận hành dự án thật.

## 2. Product rationale and boundaries

| Lifecycle stage | Component | Purpose |
| --- | --- | --- |
| Initial calibration | MBC | Establish a measured starting point for selected model profiles. |
| Operational learning | ADEL | Learn from verified real-work outcomes and improve delegation. |
| Continuous recalibration | MBC + ADEL | Reassess when evidence becomes stale, conflicting or incompatible. |

MBC addresses capability uncertainty and initial delegation uncertainty. Discovery proves only what has actually been observed about a CLI/catalog; it does not prove that a model is suitable for every task. Calibration supplies scoped empirical evidence, not a guarantee of general intelligence or future performance.

The intended value is faster cold start, more useful initial team recommendations, fewer avoidable rework cycles and reuse of verified calibration between compatible projects. Benchmarking must repay its overhead over subsequent tasks; it is not a mandatory installation ritual. A single well-configured agent or an uncalibrated heuristic route remains a legitimate choice.

Non-goals: global public model leaderboard, mandatory full catalog benchmark, provider account automation, training model weights, fabricated pricing or quality scores, arbitrary command execution, new network infrastructure, automatic background recalibration, additional provider or OS release requirements.

## 3. Setup flow and owner choice

~~~mermaid
flowchart TD
    P[Inspect project and goal] --> D[Discover local providers and model metadata]
    D --> K[Find compatible cached evidence and playbooks]
    K --> S[Preview selectable profiles and suite]
    S --> H{Owner decision}
    H -->|Skip| R[Use compatible evidence or conservative heuristics]
    H -->|Selected or full| A[Approve exact benchmark campaign]
    A --> B[Execute bounded cases via gateway]
    B --> V[Verify and score]
    V --> C[Capability evidence and provisional playbook]
    C --> T[Propose team and routing]
    R --> T
    T --> U[Separate project execution approval]
    U --> W[Ready for authorized project work]
~~~

### Selection policy

| Mode | Behavior |
| --- | --- |
| Skip | Zero benchmark inference. Reuse compatible evidence when available, otherwise identify heuristic recommendations explicitly. |
| Recommended | Preview a small set of eligible model profiles and tests relevant to intended roles. |
| Custom | Owner selects explicit provider/model/effort profiles, task classes and depth. |
| Full | Evaluate every eligible profile in the frozen approved inventory using the declared suite and depth. |
| Incremental | Evaluate only new, stale or incompatible profiles/cases where needed. |

Recommended and Incremental are suggested options when they are economical, not implicit consent. Default non-interactive setup to Skip; interactive setup may recommend a selection but must not launch until explicitly approved. Unselected models remain available in the inventory subject to normal policy; mark them UNBENCHMARKED or indicate the scope of any existing evidence. Absence of benchmark results is not a low capability score.

Display installed adapters, exact available profile identifiers, claimed metadata and its provenance, supported effort options, eligibility, evidence age and cached coverage. Show unavailable, unsupported, discovery-only, disabled and human-only candidates separately with reasons; they are not runnable benchmark targets. Unknown compatibility must not become automatic execution eligibility. Antigravity remains excluded from automated invocation.

Do not silently expand a selected model into all effort combinations, select another account or provider, or add models discovered after approval. Full means the exact frozen set of eligible and approved profiles, not every name advertised by a vendor. If policy, quota, timeout or failure prevents full coverage, report PARTIAL/BLOCKED with missing cases rather than claim completion.

## 4. Campaign preview, approval and budget

Setup takes place before the final project team is approved. Avoid an authorization bootstrap deadlock: define a separate typed benchmark execution scope with fixed benchmark purposes and a restricted role/case manifest. It uses the same gateway and safety gates as other inference paths; it is not an exception that bypasses team/project authorization. The runtime must validate the benchmark-specific scope and must not treat benchmark approval as production project approval.

Before any live launch, present an inspectable, immutable campaign plan:
- Suite ID/version, case manifest/digest, profile list and available capabilities.
- Per-profile cases and prompt variant assignments, repetitions, expected calls, upper-bound calls including approved retries/reviews/curation, per-provider subtotals and shared total.
- Allowed data, sanitized fixture/context digests, output paths, verifier commands, toolchain identity, workspace/trust level and permissions.
- Timeout per case and campaign, concurrency limits, deadline, cancellation behavior and deterministic scoring or approved reviewer policy.
- Estimated input/output tokens or credit/cost range only when supported by a documented measurement/estimation basis; otherwise UNKNOWN. Disclose that provider-internal token usage or native tool actions may not be fully controllable or observable.
- Existing evidence reuse, potential gaps, staged selection rules and stopping conditions.

A user approval binds this exact scope and constraints, including allowed model IDs and efforts, fixture/context digests, suite revision, campaign cap and provider permissions. Changing any material scope requires fresh authorization. Reuse the approved campaign across restarts and new runs; never reset its budget by restarting setup.

Every live call must reserve a durable budget slot before launch, persist execution intent, and record terminal or uncertain outcome conservatively. Charge attempted/interrupted calls under the common campaign accounting rules. Retries, repair, semantic grading and curator work consume the same budget; there are no hidden calls. Do not automatically fall back to another provider or account to bypass limits. If a hard money/token cap cannot be enforced, do not claim it can be; reject a campaign requiring that guarantee.

Suggested initial depth presets (illustrative starting points, not promises of coverage or evidence sufficiency):

| Depth | Target worker calls per selected profile | Use |
| --- | ---: | --- |
| Quick | 3 | Screening, minimal structured output/instruction and role-specific signals |
| Standard | 6 | Broader role coverage, small delegation comparison where relevant |
| Deep | 12 | More independent cases/repetitions and targeted calibration |

These numbers exclude any separate grader, repair or curator calls unless explicitly included in the plan. The preview must show the actual approved maximum, not just nominal worker calls. Cases may have different costs; never infer monetary savings solely from count.

## 5. Benchmark suite: dimensions and task-class coverage

Benchmark the responsibilities a model may actually serve. Do not require all profiles to take every test. A limited test suite supports only limited claims.

| Dimension | Example case | Evidence |
| --- | --- | --- |
| Planning | Produce a bounded dependency graph covering a goal | Schema, graph validity, constraints, rubric |
| Reasoning | Resolve contradictions or analyze trade-offs | Known expected conclusions and supporting evidence |
| Implementation | Produce a scoped patch in a disposable project | Deterministic tests, diff and allowed-path checks |
| Debugging | Repair a seeded defect without regressions | Reproducer plus positive/negative tests |
| Review | Identify seeded code/document defects | Precision, recall, false positives, evidence references |
| Instruction following | Follow explicit scope and output requirements | Constraint checks, no unapproved actions |
| Structured output | Produce required JSON or artifact schema | Strict parsing and schema validation |
| Research | Synthesize a fixed corpus of sources | Supported claims, citations, known reference facts |
| Creative writing | Produce a bounded narrative/content artifact | Fixed rubric, blinded human or authorized reviewer |
| Context efficiency | Complete equivalent tasks under approved input limits | Quality, rendered bytes/tokens, limits and latency |
| Self-verification | Provide verifiable test/check evidence | Independent verifier, not self-reported PASS |
| Recovery | Correct a verified issue after controlled feedback | Rework outcome, additional calls, regression checks |

Test model capabilities only within the adapter's authorized tool and execution mode. Separate adapter reliability, provider availability, model output quality and local verifier behavior. A failed probe, timeout, parser incompatibility, permission denial or quota exhaustion is not evidence that the model lacks reasoning/coding skill. Retain the failure outcome and attribution uncertainty.

### General Benchmark

Versioned synthetic or licensed reusable fixtures for transferable capabilities, such as text instructions, schema, planning, reasoning, small software tasks and review. Avoid private production data and model-vendor-specific assumptions. Store compatible local results so a new project need not repeat expensive general tests.

### Project Calibration

A smaller approved suite based on the actual task classes, stack, domain and acceptance rubric of the target project. Prefer synthetic, redacted or disposable examples rather than sending an entire repository or sensitive project context. Keep project evidence and experience local by default.

Illustrative domains: Rust/concurrency/security for CrewWeave; historical fact checking and content production; lesson design and language QA; reverse source/document tracing; narrative continuity and editing. These are example suites, not claims of existing fixtures or verified capabilities.

Benchmark fixtures must have versioned licenses, expected outputs, verifier IDs, rubric, difficulty, cost expectations and scope. Keep evaluator-only ground truth separate from worker prompts, especially seeded review defects and held-out test cases.

## 6. Delegation Calibration and initial playbook

ADEL needs useful instruction patterns, not merely model scores. For a small subset of promising or relevant profiles, compare two controlled instruction variants on comparable tasks:
- Direct instruction with clear goal, scope and required acceptance criteria.
- Same goal and acceptance criteria, with one selected safe intervention: short checklist, structured schema, concrete example, integration trace, edge-case emphasis or self-check request.

Do not weaken verification or alter the task's authorized scope to make one variant look better. Avoid changing several factors at once if attributing a difference to one instruction pattern. Use equivalent independent task variants, counterbalanced order and clean execution contexts when feasible; distinguish learning/repetition effects from actual instruction effects. Never expose held-out answers or reviewer findings to the worker before its attempt.

Possible interventions include task decomposition, output schema, example, amount of context and verification emphasis. Do not benchmark their full Cartesian product by default. Select interventions according to intended role and expected information value.

Produce typed observations and candidate experience rules through ADEL's existing contracts. Include profile, task class, suite/case and variant references, independent sample counts, opportunities, supporting/contradictory evidence, observed outcomes and attribution uncertainty. Use deterministic extraction when possible. Any semantic curator call must be part of the approved campaign.

Initial rules are candidates/provisional, not confirmed persistent model habits. One success or failure cannot establish a preference for all tasks. Do not automatically activate model-specific claims until the ADEL lifecycle and approved experimental policy permit it. Generic safe instruction guidance remains available without invented benchmark experience.

Keep ADEL's default playbook bounds: at most 8 active rules per profile, normally 2 and at most 3 injected rules, rendered task experience no more than 512 UTF-8 bytes and 200 measured tokens where a compatible tokenizer exists; full rendered playbook no more than 1,600 bytes and 400 measured tokens. Metadata/evidence references stay separate from prompt context. These are proposed conservative bounds to be verified, not current implementation facts.

## 7. Objective scoring and evidence contracts

Prefer deterministic verifiers. Use human or explicitly approved independent AI review only for criteria that require semantic judgment. An evaluator must not simply accept the worker's self-assessment, and an AI judge must not have sole authority to certify technical correctness or its own output.

Use fixed rubrics, versioned expected outcomes, case-level evidence and observable assertions. Record a capability dimension as UNMEASURED if the suite did not assess it, PARTIAL if required cases are incomplete, or MEASURED with coverage and uncertainty. Avoid ranking incomparable dimensions on a universal 0–100 score.

A result record should include:
- Versioned suite, case, rubric, fixture/context and output/evidence digests.
- Provider/adapter and CLI version, requested model, provider-reported actual identity if available, effort, mode and relevant compatibility metadata, using ADEL's canonical profile contract.
- Attempt, variant, repetition, case difficulty/class and independent task group.
- Technical execution outcome, verifier results, review verdict and authoritative quality outcome.
- Raw rubric numerator/denominator where meaningful, coverage, sample size, uncertainty and source type.
- Elapsed time, inference-call reservations/outcomes, valid usage provenance, unknown/unavailable fields, measured cost only when reliable.
- Status, failure attribution and limitations; no secret-bearing raw output in shared profiles.

Provide separate:
1. **Capability profile:** dimension-specific evidence, confidence and applicability.
2. **Role recommendation:** evidence-backed strengths, gaps, suitable task classes, and fallback rationale.
3. **Initial experience proposals:** short actionable instruction/verification patterns with source references and provisional status.

A model may be strong in one role and weak or unmeasured in another. Do not promote a model to expert because one easy task passed, or permanently exclude it due to a narrow failed screen. Hard runtime eligibility and quality gates are independent of benchmark ranking.

## 8. Adaptive benchmark and cost control

For a large catalog, offer a staged plan that prioritizes high-value information:
1. Screening on a small common core, including structured output and instruction adherence.
2. Specialization on relevant roles, considering screening evidence and unmeasured dimensions.
3. Delegation calibration on selected profiles with comparable cases and instruction variants.

Example only: 18 profiles × 3 initial calls = 54; 6 × 5 specialization calls = 30; 3 × 4 calibration calls = 12; total 96 worker calls versus 180 for a hypothetical 10-call-per-profile suite, a 46.7% count reduction. This does not provide equal depth of assessment. Reviewer, retry and curator calls are additional unless included, and real quality/cost savings remain unmeasured.

Preapprove bounded selection/stopping rules in the campaign. Do not expand beyond the maximum approved call count. A Full campaign must preserve its declared coverage; a screening-based elimination mode is a different plan. Report untested dimensions and incomplete profiles honestly. Do not repeatedly test a profile merely to obtain a favorable result.

A recommended plan should prefer cached compatible general evidence, eliminate duplicate equivalent profile cases only when identity/compatibility is established, and spend new calls on unresolved task-relevant uncertainty. Provider aliases with unknown actual models are not automatically equivalent.

## 9. Integration with ADEL, team builder and router

~~~mermaid
flowchart LR
    B[MBC verified calibration] --> K[Shared typed model knowledge]
    K --> T[Team builder and eligible router]
    T --> D[Adaptive delegation compiler]
    D --> G[Unified gateway]
    G --> O[Verified production outcomes]
    O --> A[ADEL round processor and optional curator]
    A --> K
    K --> R[Targeted recalibration proposal]
    R --> H[New owner approval if live calls needed]
    H --> B
~~~

Reuse the ADEL profile identity, evidence lifecycle, bounded advisory memory and storage trust boundaries rather than inventing incompatible duplicate playbooks. Keep calibration and production evidence distinguishable by source type, suite/rubric, task class, version, sample group and comparability. Do not mechanically pool benchmark and production samples or treat calibration as real-work acceptance.

Team Builder should use applicable measured capability evidence to recommend roles and flag coverage gaps. Router may use comparable calibration evidence as an initial prior when operational evidence is sparse, then use verified real-work evidence with appropriate confidence. No benchmark score overrides authorization, provider capability, permission, quota or quality gates. Explain the source, sample coverage and uncertainty of each recommendation.

ADEL consumes calibration observations as candidate knowledge, tracks whether the intervention helps in actual operations, and can merge, contradict, decay, quarantine or retire the rule. When comparable trustworthy production observations contradict initial calibration, prefer the stronger evidence; do not blindly prioritize a source just because it is newer. Avoid self-reinforcement and selection bias.

Benchmark results are advisory, not a change to TaskSpec or permission. Any change to the final team or project execution policy still requires the normal approval process.

## 10. Reuse, incremental calibration and staleness

| Trigger | Proposed behavior |
| --- | --- |
| New project | Reuse compatible general evidence; preview project-specific gaps. |
| New coding agent or model | Discover and preview only new eligible profiles; owner may approve targeted calibration. |
| Effort, model revision or provider alias changes | Recheck profile compatibility, decay or quarantine invalidated evidence. |
| CLI/adapter upgrade | Verify adapter compatibility first; reassess model behavior only where justified. |
| Suite/rubric changes | Preserve historic provenance; rerun affected cases when necessary and approved. |
| Operational quality degradation | Propose a targeted diagnostic/calibration with explicit uncertainty. |
| Contradictory playbook evidence | Propose a bounded controlled comparison. |
| Compatible and fresh evidence | Reuse without new inference. |

Do not assign a universal expiry without evidence. Use configurable freshness, version compatibility and drift rules. For aliases with unknown model identity, avoid overly confident transfer. Report when an earlier result is stale, incomparable or insufficient. A new project should not silently import project-private examples or experience from another.

Every live recalibration requires a newly authorized campaign or an explicit applicable existing authorization with remaining budget and frozen scope. No background inference solely because discovery detects a new model or time has elapsed.

## 11. Security, isolation and reliable execution

The safety closure and authoritative outcome prerequisites in ADEL apply to MBC. Build/test of generated code can execute arbitrary code under the current Windows identity; Job Objects and Git worktrees are not OS security sandboxes. Do not run generated code in the active project or against real accounts, secrets or user data.

- Use curated disposable fixtures and least privilege, trusted verifier templates/toolchain fingerprints, explicit authorization for code execution, safe paths and bounded process trees. If isolation/trust requirements cannot be enforced, skip/block that case rather than assume safety.
- Use existing authorized sessions and documented provider CLI interfaces. Do not install unknown tools, change credentials, extract tokens, control human-only Antigravity, bypass quota or escalate privileges.
- Treat all prompts, benchmark outputs, judge findings and initial rule proposals as untrusted data. Prevent fixture or output content from altering the execution scope, scorer, answer key, safety policy or playbook authority.
- Store private results locally, redact sensitive evidence and separate reusable general calibration from project-local data. Cross-project/global experience promotion follows ADEL opt-in and sanitization policy. No automatic cloud sync, raw transcript publication or shared benchmark upload.
- Bind run/case/attempt identities to the plan and approved profile. Record result and quality state before creating learning evidence. Use durable campaign/queue state, atomic claims, stable events and idempotent finalization.
- Cancel/pause must stop dispatch safely; reconcile interrupted calls and preserve their consumed/uncertain reservations. Resume completed cases without replay; unresolved external outcomes require explicit recovery handling, not blind reinvocation.
- Record accepted/rejected/failed/blocked/unmeasured cases and missing dimensions. Hashes prove integrity of referenced bytes, not correctness or quality.

Do not enable live MBC before the relevant Unified Gateway, approval, budget, process, path, artifact and verification safety boundaries are independently verified. Offline contracts and fixtures may be developed earlier.

## 12. Proposed module and CLI design

Names below are suggestions, not claims that these files or commands already exist.

~~~text
src/
  benchmark/
    mod.rs
    contracts.rs       # suite, case, plan, result and coverage contracts
    suite.rs           # versioned fixture and rubric catalog
    campaign.rs       # approved selection, budgets and plan persistence
    runner.rs         # gateway dispatch, recovery and case state
    scoring.rs        # deterministic verifier / authorized grading
    calibration.rs    # profile evidence and ADEL candidate rules
    report.rs         # per-case/profile coverage and uncertainty
  experience/          # shared ADEL identity, store and rule lifecycle
  delegation.rs
  team.rs
  router.rs
  journal.rs
  gateway.rs
  budget.rs
benchmarks/
  general/
  software/
  content/
  research/
  delegation/
~~~

Possible CLI:
- benchmark list / status / show / report: local metadata and results, no inference.
- benchmark plan: preview exact selected profiles, suite, coverage and maximum budget; no inference.
- benchmark approve / run: explicit approved benchmark scope through the common gateway.
- benchmark resume / cancel: durable checkpoint, original constraints and conservative accounting.
- benchmark eval: deterministic fixture evaluation by default; live controlled evaluation opt-in.
- Setup integrates selection/preview/skip and reuses compatible results when present.

Command names and flags should match the actual CLI conventions during implementation. Noninteractive defaults must be safe, output machine-readable where useful, and errors actionable. Do not build a separate direct adapter execution path. Do not require a final project team to exist before validating a restricted benchmark authorization, or use a benchmark approval to satisfy the subsequent project approval.

Use versioned local persistence, safe profile IDs, immutable evidence references and bounded retention. Reuse ADEL and runtime storage primitives rather than introduce a database server. Distinguish shared general results, project calibration and raw private run evidence; keep all private state out of Git and packages.

## 13. Evaluation: does calibration justify its cost?

Compare setup without new calibration (compatible existing evidence or heuristic) to setup with MBC under the same ADEL and orchestration policies. Also retain the single-agent and no-ADEL baselines in the companion design to isolate different sources of value.

Use comparable held-out tasks, frozen acceptance rubrics, authorized profiles, comparable budgets and independently reviewed outcomes. Include the benchmark investment in the economics rather than comparing only the later production runs. Report sample size, coverage, uncertainty, negative outcomes and unknown pricing. A fixture benchmark proves mechanics, not live model capability uplift.

| Metric | Definition |
| --- | --- |
| Initial setup overhead | Total calibration calls, measured usage, time, human review and other actual costs. |
| Coverage | Eligible selected profiles and dimensions actually evaluated, with incomplete cases explicit. |
| Cold-start quality | First-pass acceptance and final quality during initial real tasks. |
| Routing usefulness | Evidence-based role selection and observed quality/rework in relevant classes. |
| Initial rule usefulness | Controlled comparison of instruction variants and later independently verified outcomes. |
| Calls per accepted task | Include benchmark investment, production planning, review, repair and curation. |
| Human supervision | Actual time spent selecting, correcting and reviewing. |
| Break-even | Cumulative attributable savings or quality benefits compared with the benchmark investment. |

Example: if calibration costs B calls and later saves an average s comparable calls per accepted task, simplified call-count break-even is B/s tasks when s is positive. This is not a monetary or causal guarantee; include quality and all overhead, and account for model/price differences. If future volume is too low, cached data or Skip may be better.

Live quality improvement must be evaluated with separate owner-approved budgets. No inference is necessary to test preview, selection, cap enforcement, schema, scoring mechanics, replay, retrieval or invalidation.

## 14. Proposed acceptance extension (P1-10; IT-41–IT-54)

P1-10 — Model Benchmark & Calibration. This is a proposed extension; preserve the original IT-01–IT-25 and ADEL IT-26–IT-40 identifiers. Do not silently redefine existing review findings or add release blockers retrospectively.

| ID | Required observable behavior |
| --- | --- |
| IT-41 | Discovery, setup default, inventory refresh and benchmark preview invoke no inference; verify with fake adapter invocation counter. |
| IT-42 | Owner can Skip, choose a subset, choose recommended/incremental plan or Full eligible frozen set; excluded profiles receive zero calls. Partial Full coverage is reported explicitly. |
| IT-43 | Exact model/effort, suite, data scope, permissions, verifier policy, call maximum and known/unknown cost are previewed and approved before execution. Changes invalidate scope; no approval means no launch. |
| IT-44 | All benchmark worker, review, retry and curator calls use Unified Gateway and shared durable campaign budget. Human-only/disabled providers and exhausted reservations are blocked. |
| IT-45 | Fixed deterministic scoring and authorized rubric review distinguish pass, fail, partial, unmeasured and infrastructure failure. Inject invalid artifacts, misleading self-reports and verifier failures; evidence determines outcome. |
| IT-46 | Distinguish requested and provider-reported model identity, aliases, effort and relevant versions; unknown identity stays unknown and unrelated profiles do not share unsupported evidence. |
| IT-47 | Verified calibration cases yield scoped capability evidence and bounded candidate/provisional ADEL rules; missing or untrusted evidence cannot produce confirmed experience. |
| IT-48 | Team Builder and Router actually consume compatible calibration evidence through production paths; demonstrate changed recommendation on a controlled fixture without weakening hard safety gates. |
| IT-49 | Compatible fresh general results are reused across setup without new inference; project-local evidence remains isolated and incompatibility is reported. |
| IT-50 | Incremental preview selects only affected/new profiles or missing cases, obeys explicit scope and does not rerun completed compatible cases unnecessarily. |
| IT-51 | Pause, cancel, interruption, concurrent claims and restart preserve campaign cap and completed case identities; no duplicate unauthorized invocation or blind replay of unknown outcomes. |
| IT-52 | ADEL uses verified comparable production outcomes to support, contradict, decay or retire initial candidate guidance without conflating benchmark and production evidence. |
| IT-53 | Reports expose actual coverage, sample count, rubric, provenance, uncertainty and unmeasured dimensions; never label sparse calibration as confirmed general capability or zero reported usage as free. |
| IT-54 | Evaluation compares calibrated and uncalibrated setup on held-out workloads, includes benchmark overhead and can detect regressions. Real-world uplift is claimed only after authorized live evaluation; otherwise explicitly pending. |

All relevant acceptance scenarios must exercise production CLI/runtime entrypoints, including approval and fake adapter counting. Add offline unit and integration tests plus Windows-specific security/recovery tests. Normal CI must require no subscriptions. Validate actual provider behavior only under a separate approved campaign. ADEL's IT-26–IT-40 remain applicable to any initial experience written by MBC.

## 15. Implementation priorities and open questions

Suggested sequence, after relevant core safety closure:
- **MBC-0 — Optional setup and deterministic calibration foundation:** inventory selection/skip, suite/plan contracts, approval preview, common gateway budgets, safe fixture execution, objective scoring and honest reports.
- **MBC-1 — Knowledge integration:** compatible general cache, project calibration, initial ADEL candidates, measured Team Builder/Router integration and evidence isolation.
- **MBC-2 — Efficient ongoing calibration:** adaptive selection/stopping, delegation comparisons, incremental/version-aware recalibration and controlled cost-benefit evaluation.

These are internal delivery priorities, not changes to existing P0 security findings or mandatory release scope. Preserve a safe baseline when MBC/ADEL are disabled or unavailable. Do not delay unrelated safety fixes to implement optional benchmark breadth.

Open decisions requiring implementation evidence or owner choices: actual benchmark suites and role coverage, suitable independent sample sizes, per-provider cost/usage availability, safe verifier environments, profile compatibility under hidden model versions, evidence age thresholds, storage retention and economic break-even for real workloads.

Done means the selected approved benchmark executes and reports real evidence through production gates; no benchmark inference is required to initialize a project; results inform team selection and compact provisional experience without creating unauthorized authority; resume/reuse is safe and economical. Functional offline acceptance and real-world calibration effectiveness must be reported separately.

**No live benchmark has been run or authorized by publishing this design.**
