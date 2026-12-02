# Provider integration notes

Documentation checked 2026-12-02. Source implementations are not certifications against installed versions. Provider terms, version, account settings and model access must be rechecked before live use.

| Adapter | Discovery | Execution | Permission profile |
| --- | --- | --- | --- |
| Codex | app-server initialize/initialized + model/list | exec --json, pinned model, read-only sandbox | ReadOnly (workspace-write interface exists but is not exposed in MVP workflow) |
| Qoder | --list-models, case-insensitive JSON/text parser | -p --output-format json --permission-mode default | ProviderNativeReview; explicit opt-in |
| Antigravity | agy models, tab/space slug/label parser | -p, JSON envelope, plan mode, sandbox, timeout | ProviderNativeReview; explicit opt-in + manual consent |
| Mock | Deterministic fixture | No subprocess | ReadOnly |

Metadata probes may require an existing login. Missing or unrecognized responses are blocked. Do not extract OAuth tokens, impersonate official clients, proxy raw models, or route around usage restrictions. No credential or raw log inspection is performed. Codex optionally reads the default account rate-limit windows using account/rateLimits/read; it retains only window percentages, duration and reset timestamps, not identity or reset-credit IDs. Account pressure is a soft routing signal, not model-specific quota. Qoder retains a reported JSON price_factor only if the official list command actually emits it. Missing cost, quota, modalities and parameters remain unknown. Token counts are optional; actual money spend is not inferred. No quota reset endpoint is called.

Sources: [Codex CLI reference](https://learn.chatgpt.com/docs/cli/reference), [Codex app-server](https://learn.chatgpt.com/docs/app-server), [Qoder model documentation](https://docs.qoder.com/cli/model), [Qoder headless](https://docs.qoder.com/cli/run-in-scripts), [Qoder permissions](https://docs.qoder.com/cli/permissions), [Antigravity headless](https://antigravity.google/docs/cli/headless/).

To add an adapter, implement AgentAdapter in src/adapters, register it, add versioned fixture tests and document permissions. Do not put provider command flags or response parsing in the core. Provider removal is a config change or removal from registry. The discovery-only name registry includes additional known coding tools; it cannot discover every possible unknown installation or IDE-only extension. Windows .cmd/.bat shims are not executed because direct argv does not guarantee shell safety; on Windows, npm-installed `qodercli` (which only exposes `.cmd`/`.ps1` shims) is therefore blocked unless a trusted native `.exe` is provided.
