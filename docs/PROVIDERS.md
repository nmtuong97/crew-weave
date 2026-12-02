# Provider integration notes

Documentation checked 2026-12-02. Source implementations are not certifications against installed versions. Provider terms, version, account settings and model access must be rechecked before live use.

| Adapter | Discovery | Execution | Permission profile |
| --- | --- | --- | --- |
| Codex | app-server initialize/initialized + model/list | exec --json, pinned model, read-only sandbox | ReadOnly (workspace-write interface exists but is not exposed in MVP workflow) |
| Qoder | --list-models, case-insensitive JSON/text parser | -p --output-format json --permission-mode default (trailing JSON result line) | ProviderNativeReview; explicit opt-in |
| Antigravity | agy models, tab/space slug/label parser | Human-only advisory handoff; offline JSON diagnostics | No automated generation, including with --allow-manual |
| Mock | Deterministic fixture | No subprocess | ReadOnly |

Metadata probes may require an existing login. Missing or unrecognized responses are blocked. Do not extract OAuth tokens, impersonate official clients, proxy raw models, or route around usage restrictions. No credential or raw log inspection is performed. Codex optionally reads the default account rate-limit windows using account/rateLimits/read; it retains only window percentages, duration and reset timestamps, not identity or reset-credit IDs. Account pressure is a soft routing signal, not model-specific quota. Qoder retains a reported JSON price_factor only if the official list command actually emits it. Missing cost, quota, modalities and parameters remain unknown. Token counts are optional; actual money spend is not inferred. No quota reset endpoint is called.

Sources: [Codex CLI reference](https://learn.chatgpt.com/docs/cli/reference), [Codex app-server](https://learn.chatgpt.com/docs/app-server), [Qoder model documentation](https://docs.qoder.com/cli/model), [Qoder headless](https://docs.qoder.com/cli/run-in-scripts), [Qoder permissions](https://docs.qoder.com/cli/permissions), [Antigravity headless](https://antigravity.google/docs/cli/headless/).

To add an adapter, implement AgentAdapter in src/adapters, register it, add versioned fixture tests and document permissions. Do not put provider command flags or response parsing in the core. Provider removal is a config change or removal from registry. The discovery-only name registry includes additional known coding tools; it cannot discover every possible unknown installation or IDE-only extension. Windows .cmd/.bat shims are not executed because direct argv does not guarantee shell safety; on Windows, npm-installed `qodercli` (which only exposes `.cmd`/`.ps1` shims) is therefore blocked unless a trusted native `.exe` is provided.

## Windows native Qoder and Antigravity handoff

Qoder's [official installation guide](https://docs.qoder.com/cli/installation) recommends a native standalone CLI for Windows x64; npm remains the legacy channel. Install or migrate manually after reviewing the official installer. Inspect Get-Command qoder -All and use the trusted native executable with --path qoder=ABSOLUTE_PATH if it is not on PATH. Discovery now prefers a launchable native executable over earlier shims, while an explicit path never falls back silently. Do not run .cmd/.bat/.ps1 shims through a shell or automatically install anything.

Antigravity's [headless documentation](https://antigravity.google/docs/cli/headless/) documents structured CLI output, but the public [FAQ](https://antigravity.google/docs/faq/) variants and consumer-plan guidance are inconsistent about third-party orchestration. CrewWeave adopts a conservative policy: Antigravity is discoverable for human architect handoff only; the automated runtime refuses it even with --allow-manual. A human may use the official product independently under the applicable account terms and review its advisory output. Do not treat a previous single-call smoke test as permission to automate.

The historical work-step invalid_output has not been reproduced from its raw envelope. If an already saved, non-sensitive JSON output file exists, run crewweave diagnose antigravity PATH_TO_FILE. It supports UTF-8, UTF-8 BOM, UTF-16 LE/BE BOM, validates the documented single terminal envelope, and reports safe structural errors, response byte count, and optional input/output token counts. It never invokes a provider, prints response text or conversation IDs, or accepts an artifact. Do not repeat expensive live calls to guess the root cause.
