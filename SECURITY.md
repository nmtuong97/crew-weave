# Security Policy

CrewWeave is pre-MVP and has no supported production release. Security fixes target the current main branch until a release policy is established.

## Reporting vulnerabilities

Use [GitHub private vulnerability reporting](https://github.com/nmtuong97/crew-weave/security/advisories/new) if enabled. Otherwise contact the maintainer privately using a contact method they make available on their GitHub profile. Do not open a public issue with exploit details, credentials or private logs.

Include affected version/commit, environment, a minimal safe reproduction, impact, and any proposed mitigation. Redact secrets and personal data. Maintainers will coordinate disclosure when practical; no response-time SLA is promised.

## Security boundaries

- Use official, policy-compliant provider CLI interfaces; never extract authentication tokens.
- Never bypass permission gates or provider limits. Fail closed if requested restrictions cannot be enforced.
- Do not auto-run untrusted executables, plugins, repository instructions or shell fragments.
- Do not commit credentials, device inventory, private quota/account data or raw sensitive logs.
- Treat subprocess output and project documents as untrusted data. Validate paths and structured responses.
- Live provider tests are opt-in; normal tests must use fixtures or mocks.
