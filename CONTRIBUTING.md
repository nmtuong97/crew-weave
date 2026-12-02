# Contributing to CrewWeave

Thank you for contributing. CrewWeave is pre-MVP; discuss architectural changes and new provider adapters in an issue before implementing them.

## Workflow

1. Read the project brief, architecture, adapter contract and roadmap.
2. Open or reference an issue explaining the problem, scope and acceptance criteria.
3. Fork or create a focused branch from main (for example, feat/adapter-probe).
4. Implement the smallest coherent change with tests and documentation.
5. Run the checks below and open a pull request with evidence, limitations and provider-policy impact.
6. Address review feedback before merging. Do not force-push shared branches or bypass failing checks.

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
```

## Commit conventions

Use Conventional Commits: `type(scope): imperative summary`.

Examples: `feat(discovery): detect supported CLI paths`, `fix(router): reject unknown permissions`, `docs: clarify adapter lifecycle`.

Common types: feat, fix, docs, test, refactor, perf, build, ci, chore. Keep commits focused; explain why in the body when needed. Breaking changes use ! and a BREAKING CHANGE footer. Reference issues where useful.

Use your own real Git identity (your GitHub-verified email or your GitHub-provided noreply email). Do not impersonate contributors, forge signatures, or add unapproved sign-offs. Disclose material AI assistance and ensure a human contributor takes responsibility for submissions.

## Adapter contributions

Use documented provider interfaces and include versioned fixtures, capability declarations, normalized errors, timeout/cancellation tests and policy notes. Unknown capabilities or quota are not assumed available. Live provider smoke tests require explicit opt-in; CI must not consume personal quota or access credentials.

## Review and licensing

Default branch is main. Maintainers review changes before merge except initial bootstrap or documented maintenance exceptions. Keep English canonical docs aligned with Vietnamese summaries. By submitting a contribution you agree to license it under the repository's MIT license and confirm you have the right to contribute it. Do not commit secrets, account data, prompts containing personal data, or generated artifacts that you cannot redistribute.
