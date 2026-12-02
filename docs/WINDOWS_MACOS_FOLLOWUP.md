# Goal — complete the remaining local compatibility checks

Start from the latest feat/technical-mvp head, not the old c3cd0f0 checkout. Preserve the two Windows validation commits and review the current provider policy. Run the locked test, fmt and Clippy gates first.

## Windows: official native Qoder

The official [CLI installation guide](https://docs.qoder.com/cli/installation) recommends a standalone native build for x64 Windows. Have the owner review and install it manually; never run an installer, authenticate, or change the user's account automatically. Retain existing credentials in their original provider runtime. Check Get-Command qoder -All and where.exe qoder. If a shim remains first in PATH, find the trusted native executable installed by the official installer and use --path qoder=ABSOLUTE_PATH on scan and run. Do not execute npm shims through cmd.exe or PowerShell. Do not guess executable paths or modify system PATH without approval.

In a disposable project, verify scan --probe qoder, compare available model IDs and effort with official CLI output, and request explicit consent for a tiny live report-only run with --live qoder --native-review --max-calls 3. Confirm plan/work/review submitted, unchanged external project files, and hash-checked human acceptance. Keep quota unknown where no official evidence is available. Do not deliberately spend quota to simulate failures.

## macOS: deterministic and real-provider checks

Run the same locked deterministic gates on the actual Mac. Probe installed Codex and Qoder separately, with explicit owner authorization; verify the path, CLI version and exact model list. Use a disposable project for three-call report-only workflows (Codex read-only; Qoder native-review only with explicit approval). Check resume, no unintended project writes, artifact integrity, and error normalization. If a provider is not installed or not authorized, record BLOCKED rather than assuming compatibility.

## Antigravity

The prior single-call and model-list smoke were successful, but the multi-step work result was invalid. Current policy is human handoff only; do not invoke agy through CrewWeave or another coding agent. If the original non-sensitive output file still exists, use crewweave diagnose antigravity FILE. Send only the redacted diagnostic object (encoding, status, error category, byte lengths and optional token counts), never the full prompt, response or conversation ID. If the output was not saved, report the diagnostic unavailable; no new live call is needed.

## Evidence and merge

Record platform and CLI versions, exact source revision, actual results, redacted output shape and CI URL. A green mock/CI suite does not establish real-provider compatibility. Document partial or blocked runs accurately, commit fixes with tests and Conventional Commits, and update PR #1 without rewriting history. Do not claim production readiness or merge before the applicable acceptance gates are met.
