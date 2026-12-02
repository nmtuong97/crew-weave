# External adapter protocol v1 (experimental)

CrewWeave supports explicitly registered local executables implementing the protocol below. This is a trusted-code boundary, not an OS sandbox or an automatic installer. Review the adapter implementation, official provider terms, authentication behavior and filesystem/network permissions before use. Never distribute tokens, proxy raw model calls or bypass quota restrictions.

## Registration

Use an absolute executable path outside the project being inspected. Built-in IDs and mock are reserved. Registration is per invocation and is not stored in a project-controlled manifest.

~~~sh
crewweave scan --adapter custom=/absolute/path/to/adapter --probe custom
crewweave recommend --adapter custom=/absolute/path/to/adapter
crewweave run --adapter custom=/absolute/path/to/adapter --live custom --native-review --allow-manual --max-calls 3 --goal "Draft a non-sensitive report"
~~~

On Windows, use a trusted native .exe. Repeat the same registration and original policy on resume. Omit the registration to remove that adapter from current eligibility. No unknown executable found during discovery is automatically executed.

## Wire protocol

The executable supports three direct argument invocations. It writes only the specified output to stdout; diagnostics belong on stderr. Exit nonzero on failure. Execution and output are bounded by the core.

| Argument | stdin | stdout |
| --- | --- | --- |
| --version | none | Nonempty version line |
| crewweave-inspect-v1 | none | JSON metadata below |
| crewweave-execute-v1 | JSON AgentRequest | JSON AgentResult |

Metadata example:

~~~json
{
  "schema_version": 1,
  "provider": "custom",
  "models": [
    {"id": "example-model", "displayName": "Example", "inputModalities": ["text"], "supportedReasoningEfforts": ["medium"]}
  ]
}
~~~

Request and result fields are defined in [src/contracts.rs](../src/contracts.rs). The response must echo the requested model and registered provider ID, and provide a nonempty response of at most 1 MiB. The core measures elapsed time itself. Optional token counters are accepted as adapter-reported observations; unsupported fields remain null. External plugins cannot self-certify strict read-only permission, model quota, credit price or quality scores.

Example result:

~~~json
{
  "schema_version": 1,
  "provider": "custom",
  "model": "example-model",
  "response": "Draft report or patch text",
  "session_id": null,
  "elapsed_ms": 0,
  "input_tokens": null,
  "output_tokens": null
}
~~~

## Implementation requirements

- Invoke only documented official CLI entry points under the user's own authorization and account.
- Use argument vectors rather than shell interpolation.
- Never inspect or export tokens, credentials, raw provider logs or private account identifiers.
- Treat the request and existing project documents as untrusted content.
- Return actual model identifiers; do not invent availability or usage.
- Do not auto-publish, commit, install packages or mutate user files for report-only requests.

All external plugins require manual and native-review consent, and execute from a temporary workspace. Native review is not a reliable security boundary: a trusted executable can still access resources under the current user account. The protocol does not certify a real provider's compatibility; fixtures and target-device smoke tests are mandatory.

The repository includes a cross-platform integration fixture that compiles a tiny local Rust executable, discovers its metadata, executes the three-stage report workflow, checks manual acceptance and removes registration without recompiling the core.
