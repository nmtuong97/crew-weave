# Provider integration notes

Documentation checked 2026-12-02. Source implementations are not certifications against installed versions. Provider terms, version, account settings and model access must be rechecked before live use.

| Adapter | Discovery | Execution | Permission profile |
| --- | --- | --- | --- |
| Codex | app-server initialize/initialized + model/list | exec --json, pinned model, read-only sandbox | ReadOnly (workspace-write interface exists but is not exposed in MVP workflow) |
| Qoder | --list-models, conservative JSON/text parser | -p --output-format json --permission-mode default | ProviderNativeReview; explicit opt-in |
| Antigravity | agy models, slug/label parser | -p, JSON envelope, default mode, sandbox, timeout | ProviderNativeReview; explicit opt-in + manual consent |
| Mock | Deterministic fixture | No subprocess | ReadOnly |

Metadata probes may require an existing login. Missing or unrecognized responses are blocked. Do not extract OAuth tokens, impersonate official clients, proxy raw models, or route around usage restrictions. No credential or raw log inspection is performed. The usage fields report only known token counts; actual credits, account rate limits and prices are not implemented.

Sources: [Codex CLI reference](https://learn.chatgpt.com/docs/cli/reference), [Codex app-server](https://learn.chatgpt.com/docs/app-server), [Qoder model documentation](https://docs.qoder.com/cli/model), [Qoder headless](https://docs.qoder.com/cli/run-in-scripts), [Qoder permissions](https://docs.qoder.com/cli/permissions), [Antigravity headless](https://antigravity.google/docs/cli/headless/).

To add an adapter, implement AgentAdapter in src/adapters, register it, add versioned fixture tests and document permissions. Do not put provider command flags or response parsing in the core. Provider removal is a config change or removal from registry. The discovery-only name registry includes additional known coding tools; it cannot discover every possible unknown installation or IDE-only extension. Windows .cmd/.bat shims are not executed because direct argv does not guarantee shell safety.
