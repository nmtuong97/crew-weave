# Adaptive Delegation & Experience Learning (ADEL)

**Status:** Proposed design / product extension — not implemented or accepted by this document.
**Design date:** 2026-12-02.
**Scope:** CrewWeave, Windows x64 first; Rust-first, local-first, provider-agnostic.
**Reference revision:** [b769615](https://github.com/nmtuong97/crew-weave/commit/b7696156286d5341938f8f957b95ff5d75078495d212289a3b452031a1160ecb), PR #1, Independent Review round 2.
**Related contracts (reviewed integration revision):** [Architecture](https://github.com/nmtuong97/crew-weave/blob/b7696156286d5341938f8f957b95ff5d75078495d212289a3b452031a1160ecb/docs/ARCHITECTURE.md), [Adapter contract](https://github.com/nmtuong97/crew-weave/blob/b7696156286d5341938f8f957b95ff5d75078495d212289a3b452031a1160ecb/docs/ADAPTER_CONTRACT.md), [Windows product completion GOAL](https://github.com/nmtuong97/crew-weave/blob/b7696156286d5341938f8f957b95ff5d75078495d212289a3b452031a1160ecb/docs/WINDOWS_PRODUCT_COMPLETION_GOAL.md), [Roadmap](ROADMAP.md), [Verification](https://github.com/nmtuong97/crew-weave/blob/b7696156286d5341938f8f957b95ff5d75078495d212289a3b452031a1160ecb/docs/VERIFICATION.md), [Security policy](../SECURITY.md), [Agent instructions](../AGENTS.md).

This design was first published independently of PR #1. The linked implementation and verification documents are pinned to the reviewed integration revision; integration of that candidate into main does not implement or validate ADEL.

ADEL is the refined design of the earlier Model Experience Learning (MEL) proposal. This document records the motivation, critical review, architecture, constraints, implementation direction and evaluation plan. It does not change the existing release gate, close review findings, authorize inference or assert measured gains. P1-09 and IT-26–IT-40 below are proposed extension requirements, not retroactive failures of the original GOAL.

**Companion design:** [Model Benchmark & Calibration (MBC)](MODEL_BENCHMARK_CALIBRATION.md) specifies optional initial calibration, capability evidence and provisional playbook seeding before final team approval, plus owner-authorized incremental recalibration. Use the shared profile/evidence contracts below; benchmark observations do not automatically become active rules.

**Companion design:** [Adaptive Reasoning Effort & Hierarchical Escalation (ARE)](ADAPTIVE_REASONING_EFFORT.md) extends profile-aware delegation with bounded effort selection, runtime-mediated self-escalation and evidence-bound handoff. Record requested/effective effort, attempt sequence, verified outcomes and attribution; learn compact effort guidance within the existing playbook budget. Advice cannot expand the approved Reasoning Envelope. Do not count a later successful attempt as first-pass acceptance.

**Companion design:** [Flexible Execution Modes (FEM)](FLEXIBLE_EXECUTION_MODES.md) requires experience retrieval and deterministic instruction compilation to work with a single worker and no mandatory Manager inference. Scope optional curator calls to the same approved harness/model policy, enforce solo concurrency, and do not treat self-curation as independent evidence. Existing memory and quality limits remain unchanged.

## 1. Executive summary (Tiếng Việt)

CrewWeave không chỉ cần biết **giao việc cho model nào**, mà còn cần biết **giao việc như thế nào để model đó đạt chất lượng cao nhất**.

Sau mỗi round có kết quả đáng tin cậy, một vai trò Experience Curator chịu trách nhiệm nhận diện cách giao việc hiệu quả, điểm mạnh, lỗi có xu hướng lặp lại, biện pháp sửa đã có tác dụng và phương pháp kiểm chứng phù hợp. Ưu tiên xử lý xác định bằng Rust; chỉ gọi AI khi cần phân tích điều mới hoặc mâu thuẫn, có phê duyệt và ngân sách.

Kinh nghiệm phải được phân loại đúng nguyên nhân: lỗi model, cách giao việc của Manager, thiếu context dự án, reviewer, adapter/runtime hoặc chưa xác định. Không biến lỗi quota, lỗi parser CLI, thiếu quyền hay yêu cầu mơ hồ thành định kiến về năng lực model.

Mỗi model profile có một playbook nhỏ, mặc định tối đa 8 rule; chỉ chọn 1–3 rule phù hợp với task. Mục tiêu tối đa 400 token cho playbook đã render và 200 token kinh nghiệm mỗi task nếu có tokenizer chính xác. Nếu không có tokenizer, sử dụng giới hạn byte xác định. Không nạp toàn bộ lịch sử hoặc mọi playbook vào context của Manager. Metadata/evidence được lưu riêng.

Manager có thể nhận một bản tóm tắt khi đã biết model cấp dưới sẽ thực hiện task. Nếu lựa chọn model xảy ra muộn hoặc fallback, Adaptive Delegation Compiler sẽ bổ sung chỉ dẫn từ playbook tương ứng trước khi dispatch. Kinh nghiệm chỉ là tư vấn; không được thay đổi TaskSpec đã duyệt, quyền hạn, phạm vi dữ liệu, ngân sách hay tiêu chí nghiệm thu.

ADEL phải học từ evidence được xác minh, hỗ trợ phản chứng, giảm độ tin cậy khi model thay đổi và không tự động chia sẻ dữ liệu dự án. Giá trị cần chứng minh bằng first-pass acceptance, rework, thời gian giám sát, chất lượng cuối cùng, inference calls và chi phí đo được nếu có. Không đánh giá thành công bằng số lượng rule lưu được.

**Ưu tiên:** đóng các safety gate và sửa journal đang ghi Accepted quá sớm trước khi bật học tự động. Giữ Windows x64 và Qoder làm nền tảng kiểm chứng; không yêu cầu thêm provider, GUI, cơ sở dữ liệu vector hoặc huấn luyện lại model.

## 2. Product motivation and value

The existing product architecture separates execution, team design, task orchestration, quality gates and model routing. Performance metrics answer "who should do this task?". ADEL answers "how should we delegate and verify this task for the selected model?".

| Layer | Purpose |
| --- | --- |
| Provider adapters and execution | Reuse available authorized agent CLIs without coupling the core to a vendor. |
| Team builder and DAG | Organize the right responsibilities and dependencies for a goal. |
| Evidence-based quality | Distinguish submitted output from verified and accepted work. |
| Performance journal and router | Select eligible candidates using measured outcomes and conservative heuristics. |
| ADEL | Retain compact, transferable instruction and verification patterns learned from outcomes. |

Potential value:
- Better first-pass acceptance and fewer correction cycles through model-appropriate instructions.
- Less manual prompt tuning and supervision; higher value than merely minimizing inference calls.
- Reusable operational knowledge when managers change, providers are replaced or similar tasks recur.
- Strong fit for repeated software, content and research workflows: e.g. history audio production, language lesson QA, reverse documentation and narrative consistency. These are illustrative use cases, not verified product deployments.
- A potential open-source differentiator: the combination of provider-neutral CLI execution, evidence-bound learning, bounded context and adaptive delegation. Memory, routing and multi-agent workflows individually are not unique.
- Long-term organizational value may come from accumulated, validated playbooks and review methods. Code and ideas can be copied; evidence-backed operational knowledge may take effort to reproduce. This is a hypothesis, not an established competitive moat.

Possible future product positioning: **Adaptive AI Workforce Engine — Your agents. One adaptive team.** A local open-source core with optional team governance or enterprise self-hosted control-plane services is a possible business direction, not a commitment to new features or a financial valuation. Validate the personal workflow first; business adoption and willingness to pay remain unmeasured.

The most important counterexample: if one well-configured coding agent completes the same goal better and cheaper, CrewWeave should select that simpler path. Neither a multi-agent round nor a Curator inference is mandatory for every task.

## 3. Critical review and design decisions

| Failure mode in a naive learning design | ADEL response |
| --- | --- |
| Record only model mistakes | Learn successful conditions, instruction patterns, decomposition and verification as well. |
| Blame model for every failed task | Separate model behavior from delegation, project, runtime, provider and reviewer causes; allow Unknown. |
| Treat model names as stable identities | Use a versioned execution profile; distinguish requested, provider-reported and unknown actual identities. |
| Give every manager every model's memory | Select a model first, retrieve a small relevant subset, compile at dispatch. |
| Ask an expert agent to summarize every response | Deterministic processing each completed round; optional batched semantic curation. |
| Learn from exit code, self-reported PASS or hash alone | Require authoritative evidence and appropriate terminal quality outcomes. |
| Count repeated retries as independent evidence | Deduplicate by attempt and independent task group; record opportunities and contradictions. |
| Grow notes indefinitely | Strict rendered-context, record-count, storage and retention budgets. Merge and retire low-value rules. |
| Allow model-generated instructions to gain authority | Typed action vocabulary, strict validation, explicit trust scope and immutable system policy. |
| Assume cross-project transfer is safe | Project-local by default; global promotion opt-in with sanitized transferable rules and consent. |
| Assume a rule caused an improvement | Separate observational association from evaluated intervention effectiveness; use controlled comparisons. |
| Optimize on cost regardless of output | Hard capability, quality, permission and safety gates precede ranking and learning. |

### Non-goals

No model weight updates, fine-tuning, unbounded conversational memory, embeddings or vector database requirement, self-editing security policy, automatically expanded permissions, hidden paid inference, background service by default, or mandatory new provider. No claim that the feature guarantees learning gains, reduces costs, replaces review or eliminates human supervision.

## 4. Learning boundary and dependencies

The reference review at b769615 found material gaps in the current execution, quality, workspace and persistence boundaries. ADEL must not use those gaps as learning inputs or bypass them.

Required prerequisites before enabling live learning or automatic application:
1. P0-01/P0-02/P1-03: approved execution scope, full eligibility/capability/permission checks, campaign reservation and durable execution intent.
2. P0-03/P0-04/P0-05 and P1-04/P1-08: immutable artifact provenance, strict digest-bound verification/review, safe staging and transaction boundaries. Promotion approval remains distinct from acceptance.
3. P1-05/M02/M03: record accurate attempt outcomes and full model/usage provenance. Do not write Accepted at adapter-response time; finalize acceptance only after required quality gates. Invalid, failed, rejected and interrupted work must not be represented as successful.
4. P1-06/P1-07: reliable recovery, idempotent events, process containment and cancellation.
5. P1-01/P1-02: approved team as source of truth, validated task specifications and production-connected planning/replanning.

Offline contracts and fixtures may be implemented in parallel with hardening. Enabling production ADEL requires the relevant prerequisites to be verified, not merely the presence of modules or green unit tests. Keep the original P0/P1 findings and IT-01–IT-25 unchanged.

## 5. Architecture and execution flow

~~~mermaid
flowchart TD
    H[Human goal and approved scope] --> T[Team builder and planner]
    T --> S[Validated TaskSpec]
    S --> R[Eligible model router]
    R --> C[Adaptive delegation compiler]
    S --> C
    E[Bounded experience store] --> C
    C --> G[Unified execution gateway]
    G --> W[Worker or approved local operation]
    W --> Q[Verification and review]
    Q --> O[Authoritative outcome events]
    O --> J[Performance journal]
    O --> P[Deterministic experience processor]
    P --> V[Validated experience update]
    P -->|Novel or contradictory evidence; authorized budget| U[Optional curator agent via gateway]
    U --> V
    V --> E
    J --> R
~~~

### Responsibility boundaries

- **Team builder / manager:** produces a provider-independent TaskSpec with explicit scope, goal, expected artifacts and acceptance criteria. If the selected subordinate profile is known, the manager may receive a compact experience summary when composing the instruction. It cannot change approved policy.
- **Router:** first filters hard eligibility and quality constraints. Ranking uses task-class-specific measured evidence with conservative cold-start heuristics. Playbook size or rule count is not an eligibility or competence signal.
- **Adaptive Delegation Compiler (ADC):** deterministic retrieval and rendering after candidate selection. Adds only relevant, safe guidance. It does not change approved task semantics. On a fallback, regenerate guidance for the replacement profile under the same authorized scope or require renewed approval if scope expands.
- **Unified Gateway:** sole authorized inference dispatch boundary, including optional AI curation, team design and planning. Revalidate final request context and profile, reserve campaign budget, persist intent, isolate workspaces and validate result identity.
- **Quality / evidence layer:** emits authoritative, digest-bound outcomes. Reviewer independence and required verifier results remain mandatory where policy requires them.
- **Experience Curator:** logical responsibility independent of a vendor or fixed agent tier. Proposes structured observations and rule changes; cannot directly mutate active memory, change approval or self-authorize calls.
- **Deterministic processor/store:** validates, classifies, deduplicates, scores, merges, activates, quarantines and persists rules transactionally.

The decision trace for each attempt includes selected profile, task class, experience store version, rule IDs/versions, rendered-guidance digest and the final prompt/request digest. Record digests and references rather than duplicating raw private prompts. Freeze the selected rule snapshot and request for the attempt; resume must not silently recompile an in-flight request. A new explicitly authorized attempt may select a new snapshot and records the change.

### Learning round

A round is an explicitly identified set of related tasks with sufficiently resolved outcomes, not a single provider response. For example, implementation plus verification/review and the disposition of any rework. Emit a stable RoundFinalized event after the relevant outcome state is persisted. An interrupted or unresolved round is pending and cannot count as acceptance evidence. Failure observations may be eligible if the failure and attribution evidence are verified; a verified failure is not a successful example.

Process every finalized round, including a deterministic no-change result when appropriate. Use one stable event/observation identity per logical outcome. Replaying the event must not increase sample counts or produce duplicate rules. Recovery must reconcile journal and store updates before learning resumes.

## 6. Experience categories and attribution

| Root cause | Destination |
| --- | --- |
| Model behavior or effective instruction for a model | Model playbook |
| Ambiguous instructions, task size, coordination | Delegation playbook |
| Missing domain context or project conventions | Project-local experience |
| Wrong/insufficient acceptance criteria | Task specification feedback requiring authorized revision |
| Reviewer error or inconsistent rubric application | Review/delegation experience; independent evidence required |
| Adapter output parsing, tool or environment failure | Runtime/adapter issue; not a model capability penalty |
| Authorization, authentication, quota or provider policy | Provider state/policy; no capability penalty |
| Multiple plausible causes / insufficient evidence | Unattributed observation; not active model guidance |

Observations may have several plausible causes and explicit uncertainty. For instance, Qoder's skill-notice-before-JSON incident was an adapter compatibility problem, not evidence that a worker model is poor at implementation. Similarly, an agent reporting completion before real integration may reflect model behavior, vague delegation or inadequate verification; attribution must be supported rather than assumed.

Record strengths and reliable completion conditions as well as weaknesses. Prefer an actionable instruction, such as "For integration tasks, require a CLI-to-runtime evidence trace", to an unhelpful label such as "bad at coding". Learn which decomposition, output schema, examples and verification requests reduce errors. Do not penalize a model simply because it was assigned disproportionately difficult tasks.

## 7. Knowledge layers and model profile

| Layer | Contents | Authority and scope |
| --- | --- | --- |
| L0 Core rules | System/security/provider policy and approved execution constraints | Immutable to learning; highest authority |
| L1 Model playbook | Compact action patterns for model behavior, strengths and common failure modes | Advisory; execution-profile-specific |
| L2 Delegation playbook | Task decomposition, communication, coordination and review strategies | Advisory; task-class/domain-specific |
| L3 Project experience | Local architecture/domain conventions and lessons | Advisory; isolated to approved project context |

Profile key (versioned canonical representation):
- Provider / adapter ID and relevant adapter/CLI version.
- Requested model ID or alias.
- Actual model identity reported by provider, if available; preserve provenance, not an independently verified attestation.
- Reported model version/revision, or Unknown.
- Reasoning effort and relevant execution mode.
- Task class and applicable domain/risk context on each rule, not an unbounded Cartesian product of duplicated playbooks.

Use a hierarchy: base model guidance -> exact execution-profile differences -> task-class applicability -> project-local refinements. Prefer exact compatible profile matches. Do not assume an alias (e.g. a provider tier such as Efficient) refers to a stable underlying model. If the underlying identity is unknown, key observations to the observed alias/provider/version context; never silently merge them into a named model's global history. A meaningful version, effort or alias change causes revalidation, decay or quarantine. A new model starts with safe generic task guidance, not invented behavioral traits.

Base rules can be reused only when their scope and evidence support reuse. Do not transfer a profile-specific failure pattern to every provider or reasoning effort. Limit the number of retained inactive profiles and sparse overrides to prevent metadata proliferation.

## 8. Compact rule and evidence contracts (proposed)

Prefer small typed actions rendered by trusted Rust templates, not arbitrary curator-generated prompt text. Example action vocabulary: ClarifyScope, RequireOutputSchema, RequestEdgeCaseChecklist, RequestIntegrationTrace, SplitTaskProposal, RequestEvidenceReferences, RequestSelfCheck. Actions suggesting decomposition or verifier emphasis are advisory; a graph/policy change still requires the normal validated planning and approval process. An action cannot authorize a new executable, verifier, path, permission or data disclosure.

Illustrative serialized rule (synthetic example; not a finding about a real model):

~~~json
{
  "schema_version": 1,
  "rule_id": "integration-trace",
  "revision": 2,
  "profile_key": "synthetic-profile-v1",
  "task_classes": ["implementation", "integration"],
  "category": "verification_pattern",
  "action": {
    "kind": "request_integration_trace"
  },
  "scope": "project",
  "state": "candidate",
  "evidence": {
    "independent_task_groups": 3,
    "opportunities": 5,
    "support_count": 3,
    "contradiction_count": 1,
    "intervention_evaluations": 0,
    "references": ["local-evidence-ref-1"]
  },
  "confidence": "provisional"
}
~~~

Production contracts should also store a stable observation/round identifier, timestamps, outcome and attribution provenance, compatibility/version constraints, creation/update/expiry metadata and reason for activation/retirement. Keep evidence references local and bounded, with no raw agent transcript inside the playbook. Unknown values remain unknown.

### Context and storage limits

Proposed conservative defaults, subject to benchmarking and owner configuration within safety limits:

| Resource | Default |
| --- | --- |
| Active rules per model profile, across applicable layers | At most 8 |
| Rendered full model playbook | At most 400 tokens when a compatible tokenizer exists; always at most 1,600 UTF-8 bytes |
| Relevant rules per dispatch | Normally 2; at most 3 |
| Complete rendered experience addition per task | At most 200 measured tokens when available; always at most 512 UTF-8 bytes |
| Aggregate manager experience summary per round | At most 400 measured tokens when available; always at most 1,600 UTF-8 bytes |
| Raw prompt or response stored as a playbook entry | None |
| Active profiles, pending observations, archived metadata and evidence reference counts | Explicit bounded configuration, with deterministic retention/compaction; no unbounded append |
| AI curator calls | Zero by default unless explicitly authorized in the campaign; batch novel evidence |

Token counts are tokenizer-dependent. Byte limits are hard independent bounds, not a claim of exact token equivalence. Count the entire injected experience section, including labels, headings and separators. Apply the smaller applicable bound, select complete rules and drop lower-priority entries instead of truncating UTF-8 or structured instructions. If no relevant rule fits, dispatch with no experience guidance. Preserve all original TaskSpec requirements and context limits; experience does not displace required acceptance criteria.

Metadata may exceed prompt budget because it is not injected, but storage remains bounded by separate record, byte, age and per-profile caps. Preserve required authoritative evidence and audit records under the main runtime retention policy; compacting advisory memory must not erase acceptance provenance. Eviction of advisory observations must be observable.

## 9. Rule lifecycle, confidence and retrieval

Lifecycle: Observation -> Hypothesis -> Candidate -> Validated -> Active -> Retired or Quarantined.

1. Extract a concrete observation from a finalized evidence-backed round. Count opportunities, support and contradiction; repeated retries of one task are not independent examples.
2. Classify cause with explicit uncertainty. Unattributed data is not eligible for automatic active guidance.
3. Propose a bounded typed action and applicability conditions. A single observation is insufficient to infer a persistent model habit.
4. Validate schema, scope, allowed actions, evidence references, privacy and compatibility. Deduplicate semantically equivalent typed actions.
5. Require independently supported observations and evidence that the proposed intervention is useful before normal active promotion. As an initial heuristic, consider one independent observation as a candidate, two as provisional and three or more as eligible for evaluation, not proof of causality or automatic high confidence. Apply candidate experiments only under explicit bounded experimental policy; do not silently activate them.
6. Measure actual use, outcome and counterexamples. Decay confidence with contradictory evidence, version changes or staleness. Repetition of a rule by an agent is not new evidence of its effectiveness.
7. Merge redundant rules, retire low-utility or stale rules and quarantine unsafe or disputed rules. Never resolve conflicting rules by just concatenating both.

Retrieval must use task class, compatibility, project visibility, action safety and lifecycle state as hard filters. Rank eligible rules deterministically by evidence strength, intervention usefulness, applicability and recency; prefer short rules with higher value per context byte. Explicit conflict handling and stable tie-breaking are required. Default to no guidance on missing or corrupt memory; safety gates and baseline quality checks remain unchanged. Do not allow corrupt memory to trigger unbounded inference or unsafe writes.

Selection bias and confounding: a frequently selected model has more opportunities to collect evidence, whereas a rarely selected model may lack recent counterexamples. Distinguish task difficulty, project, rubric and execution profile where possible. Do not equate sparse data with poor capability. Controlled, opt-in exploration and held-out evaluation are preferable to automatic random live dispatch. Negative evidence must remain scoped to the comparable task class.

## 10. Curation and cost policy

Deterministic round processing is mandatory when enabled; inference is optional:
- Known event or existing rule: validate and update counters without AI.
- Ordinary success with no novel observation: no change or update verified opportunity/outcome counts.
- Novel failure, effective correction or contradiction: queue a minimal redacted evidence package for curation.
- Batch across related observations within context/privacy limits; choose an eligible inexpensive curator where adequate. Escalate only for justified complexity and under approved budget.
- If approval is missing or budget exhausted, preserve bounded pending observations and continue baseline operation. Do not start a fresh campaign, bypass the gateway or switch accounts.
- A review agent may propose a retrospective in its existing approved response schema when appropriate. Its self-report is not proof; the deterministic processor still validates provenance and evidence.
- No recursive learning loop that triggers curation of every curator invocation; record curator quality separately and bound all learning work per round/campaign.

If a workflow uses three inference calls and one additional curator call, raw call count increases by one third. Learning has value only if subsequent savings or quality gains justify this overhead. Even call counts are not comparable monetary cost when models or tariffs differ. Track curation calls, context bytes/tokens (where measurable), latency, rework and time spent by the human. Do not label Qoder's zero/unavailable usage as free.

## 11. Security, privacy and failure isolation

Trust order: system/security/provider policy > human-approved execution scope > project rules and approved TaskSpec > advisory experience > agent-generated data.

Treat all experience candidates and agent outputs as untrusted. A worker or curator cannot add a rule that skips review, relaxes path policy, reveals secrets, executes arbitrary commands, changes model eligibility or expands a campaign. Use schema allowlists and trusted rendering, rather than trusting a natural-language instruction merely because it was stored in memory. Keep learning store outside agent-writable staging, enforce path/reparse-point policy and restrict writes to validated core operations. A local directory and Job Object are not security sandboxes; do not promise protection against arbitrary code running under the same Windows identity.

- Minimize curated data; redact and inspect evidence for credentials, raw sensitive prompts, private paths, user/account identifiers and project-specific data. Prefer typed categories and references rather than free-text fragments. Treat uncertain data sensitivity as a reason not to share.
- Store project memory locally by default. No automatic remote sync, uploads, cross-account aggregation or cross-project data transfer.
- Global candidates must be sanitized generic actions, transferable across project contexts. Require opt-in and explicit approval before global promotion; do not transfer file names, source, business logic, evidence content or raw project context. Retain only permitted, non-identifying aggregate provenance in the shared record.
- Validate store schema, scope, size, compatibility and integrity on load. Use crash-consistent persistence, ownership-aware locks and stable event IDs. Support quarantine, disable, inspection, reset and rollback of advisory rule revisions; changes remain auditable. Do not let an experience rollback alter accepted artifact or campaign history.
- Final rendered context must stay within the owner-approved data scope. Approvals should bind permitted experience sources/action kinds and the policy limits; each invocation binds exact rule/prompt digests. A change outside the scope requires new approval. Never treat a new playbook as authority to expand it.
- Preserve no-experience baseline behavior on optional learning failure; fail closed for any authorization, budget, verifier or artifact safety failure.

## 12. Storage, components and integration

Suggested Windows-first layout; actual paths and file naming may be adapted to existing safe storage contracts:

~~~text
<owner-controlled local CrewWeave data directory>/
  experience/
    global/                  # opt-in sanitized playbooks only
    global-index.json
<project>/.crewweave/local/
  journal.jsonl             # authoritative outcome-derived metrics
  experience/
    profiles/
      <safe-profile-id>.json
    delegation.json
    observations.jsonl      # bounded, redacted
    revisions/              # bounded advisory history
    quarantine/
<project>/.crewweave/runs/<run-id>/
  ...                       # existing evidence and attempt provenance
~~~

Do not use raw model IDs or untrusted text as filesystem paths. Use a canonical digest or validated safe identifier. Keep private runtime state out of version control and release packages. Do not store the same raw transcript in multiple memory layers. Reuse core evidence references rather than duplicating evidence.

Suggested Rust integration (names are proposed, not claims that files exist):

~~~text
src/
  experience/
    mod.rs
    contracts.rs            # ProfileKey, Observation, ExperienceRule
    attribution.rs          # cause classification / uncertainty
    processor.rs            # finalized-round handling, replay safety
    curator.rs              # structured proposal via gateway
    store.rs                # validated persistence, revisions, quarantine
    retrieval.rs            # applicability, top-k, context budgets
    compaction.rs           # merge, decay, retirement, bounded retention
    evaluation.rs           # deterministic tests and experiment records
  delegation.rs             # deterministic instruction compiler
  journal.rs                # authoritative outcomes / measured routing
  router.rs                 # eligibility then ranking
  gateway.rs                # sole inference authorization and dispatch
  dag.rs                    # selected-profile delegation and round events
  runtime.rs                # legacy-path parity or explicit migration
~~~

Use narrow Rust types and existing serialization/hash/locking primitives where suitable. No mandatory server, embedding service or external dependency. Audit every production entrypoint: CLI -> approved task/team -> router -> experience retrieval/compiler -> gateway -> adapter -> evidence -> verified outcome -> learning. The module alone is not a completed feature.

Possible CLI surface, exact names to be finalized with existing command conventions: experience status/show/inspect, experience enable/disable, experience quarantine/rollback, experience review/promote-global, experience eval. Inspection/preview never invokes inference by default. ADEL should be independently disableable; offline fixtures must work without installed providers.

## 13. Evaluation and value validation

Compare three baselines where possible, not just two:
A. One well-configured eligible coding agent.
B. CrewWeave with the same orchestration and quality gates, ADEL disabled.
C. CrewWeave with ADEL enabled.

B vs C estimates incremental delegation value; A vs C tests whether the complete system creates value over a simpler workflow. Control profile, task class, complexity, time limits, authorized calls, rubric, verifier setup and comparable context. Use independent held-out task variants, avoid training/evaluation leakage, randomize or counterbalance order when practical, and blind reviewers to treatment where possible. Freeze evaluation rubric and playbook versions before comparing. Report sample sizes, selection method, uncertainty and negative results. Do not claim causal improvement from retrospective correlation or one small demonstration.

| Metric | Definition / guardrail |
| --- | --- |
| First-pass acceptance | Accepted on the first eligible attempt divided by comparable finalized tasks. Do not count merely submitted responses. |
| Rework rate and count | Quality-driven corrective attempts, separate from infrastructure/auth/quota failures. |
| Final quality | Same objective tests/rubric across arms; no hidden weakening of acceptance. |
| Calls per accepted task | Include planning, workers, review, repairs and curator calls; retain failures in cost accounting. |
| Context overhead | Measured token count when tokenizer available; bytes otherwise, including all rendered experience content. |
| Human supervision time | Time spent reviewing, clarifying and recovering tasks; record method and uncertainty. |
| End-to-end latency and throughput | Include curation, orchestration, retries and verification. |
| Cost per accepted task | Only comparable, documented usage/cost signals; unknown is not zero. |
| Rule effectiveness | Outcomes for comparable exposed/unexposed cases, support, contradiction and independent evaluation. |
| Operational safety | No expansion of permissions, budget, protected paths, acceptance scope or sensitive-data sharing. |

Illustration only: 100 tasks, one initial call each, 35 vs 20 rework calls, five additional curator calls. Total calls are 135 vs 125, a net saving of 10 calls (about 7.4%). This excludes other planning/review calls, unequal call costs and context overhead, and is not a CrewWeave benchmark. ADEL breaks even on raw calls in this simplified model when saved rework calls equal added curator calls. The full economic test must include human time, quality and all overhead.

Deterministic fixtures can prove retrieval, boundedness, attribution, integrity, replay safety and correct evaluation behavior. They cannot prove that real model quality improves. Live evaluations require separate owner consent, exact eligible profiles, safe disposable tasks, bounded campaigns and no provider-policy bypass. If approval or comparable cost data is unavailable, report LIVE_EVALUATION_PENDING or unknown metrics; never manufacture savings.

## 14. Proposed acceptance extension (P1-09; IT-26–IT-40)

P1-09 — Adaptive Delegation & Experience Learning is a proposed product enhancement after core safety closure. Preserve the original review IDs and IT-01–IT-25. Do not mark this enhancement complete merely because playbook files or unit tests exist.

| ID | Required scenario and observable acceptance |
| --- | --- |
| IT-26 | Finalized verified outcomes produce eligible observations; Submitted, fake success, tampered evidence and unresolved outcomes cannot count as accepted learning. |
| IT-27 | Attribute equivalent-looking failures to model, delegator, project, runtime, reviewer or Unknown; adapter/quota/auth failures do not become model weaknesses. |
| IT-28 | Compatible model profiles retrieve their own evidence; unrelated provider/version/effort profiles do not inherit unsupported traits. |
| IT-29 | Through production dispatch using a fake adapter counter/request capture, show that selected safe rules appear in the actual subordinate instruction and preserve the approved TaskSpec. Show manager summary access when model is known. |
| IT-30 | Enforce rule, byte, token-when-measurable, manager-summary, store and retention limits; oversized Unicode entries cannot cause invalid truncation or context growth. |
| IT-31 | Replay finalized-round events, resume and concurrent update tests; no duplicate evidence counts or rule activation. |
| IT-32 | Contradiction, stale evidence and repeated observations drive the specified merge/decay/retirement transitions; no self-confirmation from mere rule reuse. |
| IT-33 | Fallback dispatch recompiles for the replacement profile and never carries incompatible guidance; unchanged attempt resume preserves snapshot. |
| IT-34 | Inject malicious or sensitive candidate data; reject arbitrary commands, secret transfer, review skipping, unsafe paths and permission changes. |
| IT-35 | Deterministic processing spends no inference. All optional curator calls use the same authorized campaign gateway; exhaustion blocks launch, and replay cannot replenish budget. |
| IT-36 | Project A memory cannot be retrieved from project B by default. Global promotion requires sanitized action, correct visibility and explicit approval. |
| IT-37 | Attempt trace contains profile/rule revisions and exact rendered guidance/request digests; changed content/scope is rejected or reauthorized; no raw sensitive prompt duplicated in playbook. |
| IT-38 | Evaluation harness compares single-agent and CrewWeave with/without ADEL; regression injection can fail. Live uplift is reported only after authorized controlled tests; otherwise pending. |
| IT-39 | Disable, quarantine and rollback change only advisory memory; baseline execution and existing acceptance/campaign history remain intact. Corruption is bounded and handled safely. |
| IT-40 | Model/adapter version or alias changes trigger compatibility checks, decay or quarantine; no unsupported transfer and no invented actual model identity. |

Tests must exercise production CLI/runtime or public production entrypoints, not only isolated storage utilities. Include Windows concurrency, interruption, malformed input and adversarial memory fixtures. Preserve existing quality and safety gates even when ADEL is disabled. No live subscriptions in normal CI.

## 15. Implementation sequence and definition of done

| Stage | Work and gate |
| --- | --- |
| A — Safety closure | Resolve relevant open review findings; authoritative outcome and approval contracts verified before automatic learning. |
| B — Experience foundation | Typed profiles, attribution, event IDs, local bounded store, evidence validation and privacy. Default off / offline-only. |
| C — Adaptive delegation | Integrate profile retrieval and deterministic compiler at actual dispatch; manager summaries and fallback; prove context limits and unchanged safety. |
| D — Round processing and curator | Deterministic processor, optional gateway-mediated batch curation, lifecycle/compaction, replay, quarantine and manual inspection. |
| E — Evaluation and controlled rollout | Run fixtures, then approved live comparison; measure full quality/cost/time; enable selectively only when evidence supports it. |

Keep scope small. Reuse current Rust runtime; no new external infrastructure unless necessary and separately approved. Additional adapters and macOS/Linux live support are not required for the Windows-first design. Global transfer, more complex causal analysis and team/enterprise features may be deferred without pretending they are implemented.

For future implementation, retain a progress ledger with requirement IDs, exact commit SHA, actual tests, changed entrypoints, observed results, blockers and remaining risks. Follow AGENTS.md and existing security, consent and Git rules. Require independent review before claiming production readiness.

**Done means** relevant core safety prerequisites are closed, IT-26–IT-40 are dispositioned with actual evidence, the feature is connected to dispatch and authoritative round outcomes, context remains bounded, baseline behavior is preserved when disabled, and no unauthorized memory update or inference occurs. Report functional offline readiness separately from live effectiveness; if IT-38 lacks real evidence, do not claim measured uplift or completed live validation.

## 16. Research context (not implementation dependencies)

The design is consistent with research into learning from experience without retraining model weights, such as [Reflexion](https://arxiv.org/abs/2303.11366) (2023) and [ExpeL](https://arxiv.org/abs/2308.10144) (2023 preprint, AAAI 2024). These are background references, not evidence that this architecture or any particular CrewWeave model profile will achieve the reported research results. Independently evaluate the proposed mechanism under CrewWeave's own workload, constraints and threat model.

## 17. Summary of recorded decisions and open questions

- Proposed: compact, evidence-backed, model-profile-aware adaptive delegation; project-local by default; deterministic-first Curator; no hidden costs or authority expansion.
- Proposed defaults: 8 active rules, at most 3 injected rules, measured-token and hard byte limits; all subject to validation and owner configuration.
- Unresolved: precise profile compatibility when a provider hides its model version, appropriate evidence thresholds per task class, store retention defaults, reliable cost telemetry, actual live uplift and human supervision savings.
- Not authorized here: new live inference, changing release acceptance scope, merging PR #1, implementation or activation of ADEL.
- Strategic intent: build a small, valuable operational knowledge base rather than a large memory. Retain what helps the next manager delegate better, retire what does not, and prove that the complete system outperforms a simpler baseline.
