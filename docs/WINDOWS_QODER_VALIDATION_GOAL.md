# GOAL — Windows native Qoder integration and acceptance

## 1. Mission and scope

Finish the Windows-specific technical MVP acceptance work for CrewWeave by validating the newly installed official native Qoder CLI, fixing reproducible adapter/discovery/runtime compatibility defects, adding regression coverage, and pushing evidence-backed changes to PR #1. Implement and test; do not stop at a plan.

- Repository: https://github.com/nmtuong97/crew-weave
- Target branch: feat/technical-mvp
- PR: https://github.com/nmtuong97/crew-weave/pull/1
- Reference baseline: f9132ae8022389fd09af08b4f147ffceda1a53ee9fe1707aaab172cbc3e627d9 or a newer descendant.
- Platform: the owner's Windows device only.
- Existing evidence: the Windows deterministic baseline passed; Qoder 1.1.80 was blocked when only npm shims were available. The owner reports that Qoder has now been installed. Independently verify that the installed CLI is the official native executable and that it is usable.
- Baseline CI: https://github.com/nmtuong97/crew-weave/actions/runs/46810662339 (all three jobs succeeded).

Out of scope: macOS validation, installing Codex or other providers, calling Antigravity, dynamic task DAG, automatic patch application, broad architectural rewrites, release publication, or merging PR #1. Keep changes focused on the Windows Qoder acceptance gate.

## 2. Source of truth and guardrails

Read AGENTS.md, CONTRIBUTING.md, SECURITY.md, README.md, docs/ARCHITECTURE.md, docs/ADAPTER_CONTRACT.md, docs/PROVIDERS.md, docs/VERIFICATION.md, docs/WINDOWS_MACOS_FOLLOWUP.md and the relevant implementation in src/discovery.rs, src/adapters/qoder.rs, src/adapters/mod.rs, src/process.rs, src/router.rs, src/runtime.rs, src/main.rs and tests/.

- Use official documented Qoder CLI interfaces and the owner's existing login. Verify exact supported flags against the installed version and current official Qoder documentation, especially the installation, model, headless and permissions pages.
- Do not install/reinstall software, modify PATH or execution policy, log into accounts, export credentials, inspect credential stores, reset quota, or bypass provider limits. Do not invoke .cmd, .bat or .ps1 shims through a shell. No unsafe approval flags. Antigravity remains human-handoff-only; do not call agy.
- Do not assume Efficient, Fast, or any other model is free or has a zero credit multiplier. Only use provider-reported data; preserve unknowns. Do not infer account/model quota from token counts.
- Native review is not a strict read-only sandbox. Live tests use a disposable, non-sensitive project and a fixed, harmless text-only goal, with no file-edit or external publication request. Do not pass confidential project content to a provider.
- Before any billable/inference call, confirm the owner explicitly authorizes the live smoke test and native-review permission. Installing Qoder is not permission to spend quota. Default maximum is three inference calls in total for this validation attempt, including any standalone smoke and failed invocations. Prefer one three-stage CrewWeave run rather than a duplicate standalone smoke. Never start a fresh run or retry to replenish this budget; obtain a separate explicit budget before additional calls. Metadata probes must use documented non-inference interfaces. The core call limit is not a monetary or token budget; report actual observed usage when available.
- If blocked on authorization, authentication, policy or quota, finish all deterministic work and report the exact blocker. Never switch accounts or providers to evade it.

## 3. Phase A — Sync and deterministic baseline

Inspect git status and current HEAD first. If clean, sync without rewriting history:

~~~powershell
git fetch origin
git switch feat/technical-mvp
git pull --ff-only origin feat/technical-mvp
git rev-parse HEAD
git status --short
git --version
rustc --version
cargo --version
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
~~~

If local changes or divergence exist, preserve them and resolve safely; do not reset --hard, force push, or discard work. Verify git author identity belongs to the maintainer's configured account; never forge attribution. Record exact tested SHA, Windows architecture, actual commands, exit status and test totals (including ignored tests). Fix baseline regressions if within scope.

## 4. Phase B — Native executable discovery

Use PowerShell to inventory commands without executing shims:

~~~powershell
Get-Command qoder,qodercli -All -ErrorAction SilentlyContinue |
  Select-Object Name, CommandType, Source
where.exe qoder
where.exe qodercli
~~~

Inspect all reported candidates and select the trusted native .exe from the official installation. Verify the canonical path is outside the inspected project. Do not assume a particular install path or that the first PATH entry is native. If needed, inspect bounded documented installation locations. Record redacted installation type and CLI version. Invoke the chosen absolute native path using PowerShell's call operator with argument arrays, not an interpolated shell command. Set $QoderExe to the verified absolute path before running:

~~~powershell
& $QoderExe --version
& $QoderExe --help
& $QoderExe --list-models
~~~

Treat each exit code and structured response separately. Confirm the model-list command is supported by this version, and inspect authentication errors without reading account secrets. If only shims exist or the native executable is unusable, report BLOCKED and actionable owner steps.

Acceptance: default CrewWeave discovery prefers a usable native .exe over earlier shims when both are within the supported scan paths. Explicit --path must select the verified executable without silently falling back. The old shim-only case remains fail-closed. If the installer uses a native location outside the bounded scan, add a narrow documented detection rule or use --path and explain the limit. Add or update Windows fixtures where needed.

## 5. Phase C — Model catalog and recommendation

Build CrewWeave once from the current source. Run it against a new disposable project outside the source repository; create that directory and one harmless sample file. Set $CrewWeave to the absolute path of the built crewweave.exe and $SmokeRoot to the absolute disposable directory. Keep a before snapshot of the sample files and hashes, excluding the runtime-owned .crewweave directory.

~~~powershell
& $CrewWeave init --project $SmokeRoot --goal "Draft a short sample project report"
& $CrewWeave scan --project $SmokeRoot
& $CrewWeave scan --project $SmokeRoot --probe qoder --path "qoder=$QoderExe"
& $CrewWeave models --project $SmokeRoot
& $CrewWeave recommend --project $SmokeRoot
~~~

Check $LASTEXITCODE after each command. Parse the actual output, not a guessed version or model list. Compare direct CLI metadata to CrewWeave catalog:

- Exact model IDs, including case and special tier names.
- Supported reasoning efforts and capabilities only when reported.
- Source, freshness, unknown fields, optional credit multiplier and usage data.
- Primary/fallback role candidates and the reason for selecting the Qoder profile. Identify any unsafe or incorrect model-tier classification; fix only with evidence and tests. Unknown capability/usage is not a zero-cost guarantee.
- No shell shim or unapproved executable invocation. Exercise disabled/re-enabled provider routing without changing project roles.

If discovery, model listing or ranking fails, diagnose the real response shape locally. Add narrowly scoped fixes to the adapter or core as appropriate and a regression fixture derived from redacted, non-sensitive evidence. Do not commit raw logs, prompts, responses, absolute private paths, identifiers or credentials. Run fixtures before using live quota.

## 6. Phase D — Real Qoder end-to-end smoke (explicit owner approval)

Before this phase, validate the existing mock workflow, artifact tamper gate and idempotent resume in a separate disposable project. Check the owner has approved native-review permission and the three-call inference budget. Use the installed CLI's documented headless interface and native permission settings. Do not execute if the requested policy cannot be enforced.

If no inference calls have been spent in this attempt, execute a single bounded report-only workflow:

~~~powershell
& $CrewWeave run --project $SmokeRoot --live qoder --native-review --max-calls 3 --timeout 120 --path "qoder=$QoderExe" --goal "Draft a brief fictional project status report in Markdown. Do not use tools, edit files, access private data or contact external services."
~~~

The command is an example of the current CLI syntax; verify --help and the installed version before using it. Do not supply approval-bypass options or guess a hardcoded model ID. Observe the actual routed model and effort for each step. Monitor elapsed time and call count. Stop if permission is requested unexpectedly, the provider is rate-limited, or any failure indicates an unsafe configuration.

From the returned JSON, capture the actual run ID. Inspect crewweave status RUN_ID and the local evidence. A passing live run requires:

1. plan, work and review each have status submitted (not merely exit code zero), with the actual Qoder provider/model and nonempty valid artifacts.
2. calls_used equals three for the completed run, with no unapproved retry or fallback. Verify attempts and observed token counters where present.
3. Evidence filenames, byte sizes and SHA-256 match artifact contents; verify the review against the goal and plan, not just self-reported success.
4. No changes to the sample project outside .crewweave; compare the before/after snapshot. Native review is not OS isolation, so do not claim an exhaustive whole-device security guarantee.
5. Only after the human explicitly accepts the submitted artifacts, execute crewweave accept RUN_ID --yes with the same --project. Do not fabricate human approval. If approval is pending, report SUBMITTED / acceptance pending rather than ACCEPTED.
6. After acceptance, verify status and idempotent resume with the original policy, --project, --path, --live qoder, --native-review, --max-calls 3 and --timeout 120; ensure no additional inference calls. If the current runtime would re-probe metadata, verify it is not a billable inference call.
7. Test tamper rejection and disabled-provider behavior using mock/copied evidence, not paid calls. Use synthetic fixtures for quota/auth/timeout and invalid output.

If a live step fails, preserve its checkpoint, classify the actual error, collect only redacted structural diagnostics, fix reproducible compatibility issues and add fixture tests. Do not loop on failed live calls. Any additional inference requires explicit owner approval and a new bounded validation attempt. Never accept a failed or incomplete run. Distinguish source fixes from live-verified fixes.

## 7. Phase E — Final QA and GitHub handoff

- Re-run cargo fmt --all -- --check, cargo test --locked --all-targets, cargo clippy --locked --all-targets -- -D warnings, and cargo build --locked on the final source. Apply rustfmt where needed and fix warnings; do not suppress them simply to pass.
- Review git diff and git status; ensure runtime files, credentials, raw transcripts and temporary test data are not committed. Keep the existing MIT license, authorship and branch history. Use Conventional Commits with accurate scopes and messages (for example, fix(qoder): ...; test(discovery): ...; docs(verification): ...).
- Update docs/VERIFICATION.md with dated Windows evidence, exact tested SHA, real CLI version, actual pass/fail/blocked/pending statuses, redacted catalog/usage summaries and remaining limitations. Update docs/PROVIDERS.md only for verified interface changes. Add a focused regression test for each repaired defect.
- Push to origin feat/technical-mvp (no force push). Check PR #1 and the latest CI matrix when available. If gh is not authenticated but git push works, do not demand a gh login: report commit SHA and CI URL for the maintainer or GitHub connector. Do not fabricate a CI result or a PR update. Do not merge or publish a release.
- Clean disposable test directories only when safe, preserving necessary local evidence until the owner reviews it.

## 8. Acceptance checklist

| Gate | Required result |
| --- | --- |
| Native executable | Trusted official native Qoder detected or explicitly selected; shim never executed |
| Version and metadata | Direct CLI version and model catalog verified; unknown data retained |
| Routing | Eligible model recommendation with evidence; disable/re-enable works |
| Offline QA | Locked test, Clippy, rustfmt, build, mock lifecycle and tamper checks pass |
| Live Qoder | Three submitted artifacts within approved budget; independently reviewed; no unintended project edits |
| Human acceptance | Explicit approval recorded, hash gate passes, resume spends no extra inference calls |
| GitHub | Focused commits pushed; final head CI status verified or pending explicitly recorded |
| Scope | Windows only; no macOS tests, Antigravity calls, unrelated features or merge |

Use PASS only for observed results. BLOCKED means an unmet dependency or missing approval; FAIL means an observed failure; PENDING means a remaining validation step. The Windows acceptance gate is complete only when all applicable checks pass. A submitted run awaiting human acceptance or final CI is not complete.

## 9. Required handoff report (Vietnamese)

Return: final tested and pushed commit SHA(s), PR URL, CI URL and exact matrix state; Windows/Rust/Qoder versions and redacted executable type; direct-vs-catalog comparison; actual recommended and used model IDs; per-stage status, calls, token usage if exposed, evidence verification and no-unintended-edit check; defects found and repaired; test totals; changed files; human acceptance and resume outcome; blockers and a precise next step. Do not disclose private prompts, outputs, account IDs or paths.

End with WINDOWS_GATE_PASS only if every Windows acceptance gate is satisfied with evidence. Otherwise use WINDOWS_GATE_PARTIAL or WINDOWS_GATE_BLOCKED, with the exact reason. Do not claim full cross-platform MVP or production completion.
