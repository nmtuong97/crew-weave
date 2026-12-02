# CrewWeave agent instructions

## Source of truth

Read README.md, docs/PROJECT_BRIEF.md, docs/ARCHITECTURE.md, docs/ADAPTER_CONTRACT.md and docs/ROADMAP.md before substantive implementation. Follow CONTRIBUTING.md and SECURITY.md. Keep proposed designs distinct from implemented behavior.

## Engineering rules

- Keep core provider-agnostic. Provider-specific commands, output parsing, model identifiers and policy quirks belong in adapters or configuration.
- Use explicit capability and availability states. Unknown is not supported; discovery is not authorization.
- Preserve user ownership and approval gates. Do not automatically install or execute unknown CLIs/plugins or bypass sandbox, provider policy, quotas or authentication.
- Make deterministic operations code-driven. Use mocks and fixtures for normal tests; never require live subscriptions in CI.
- Use scoped workspaces and bounded processes. Validate artifacts independently of an agent's completion claim.
- Keep project configuration portable; device paths, credentials, account metadata and private runtime state remain local.
- Implement narrow, testable changes; prefer clear types and explicit errors over speculative abstractions.
- For Rust, run fmt, clippy and tests. Avoid unnecessary dependencies, unchecked unwrap/expect in production paths, and shell-string interpolation of untrusted input.
- Use Conventional Commits, meaningful PR descriptions and honest evidence. Never fabricate author identity, signatures, test results, approvals or release status.
- Do not rewrite unrelated files or force-push shared history. Do not add undocumented network or quota-consuming actions.
