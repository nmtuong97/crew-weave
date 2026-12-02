# Verification and target-device handoff

Status: source implemented; evidence pending. Do not label any test as passed before observing its output. The authoring environment did not have a Rust toolchain or network access for Git clone and did not have authenticated provider CLIs. GitHub CI and local validation are required.

## CI evidence (first attempt)

[Run 46805945557](https://github.com/nmtuong97/crew-weave/actions/runs/46805945557) failed on all three operating systems before compilation: checkout attempted a missing synthetic PR merge ref ("couldn't find remote ref"). Subsequent lint and formatting failures were caused by the absent checkout, not observed Rust compilation errors. The second attempt ([run 46806128876](https://github.com/nmtuong97/crew-weave/actions/runs/46806128876)) also failed at checkout: the server uses SHA-256, but actions/checkout initialized a SHA-1 repository. The workflow now initializes Git with the event SHA's object format, fetches the public source ref, and verifies its exact event SHA before compiling. Neither attempt reached the Rust tests.

## Build gate (macOS, Windows, Linux)

~~~sh
cargo generate-lockfile
cargo fmt --all
cargo fmt --all -- --check
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
~~~

Review and commit the generated Cargo.lock and any formatting/compile fixes before merge. CI initially generates the lock because the bootstrap lock predates dependencies. Once committed, switch CI to --locked and remove automatic lock generation. Do not suppress warnings merely to pass.

## Mock and recovery

~~~sh
cargo run -- init --goal "Create a report"
cargo run -- run --mock --goal "Create a report"
cargo run -- status RUN_ID
cargo run -- resume RUN_ID --mock
~~~

Confirm three accepted mock artifacts, no external agent invocation, unchanged call count on resume. Modify a copied artifact in a disposable test project and confirm accept/resume rejects the changed hash. Restore or discard the test run. For interrupted runs, verify the original process and descendants stopped before using --recover-lock; retry only with explicit --retry and the same original policy.

## Live device checklist

Use a disposable, non-sensitive project, not production code. Do not install or authenticate providers automatically. Use existing account sessions and inspect provider terms and settings. Run discovery without probes; verify paths manually. Then probe one provider at a time with --probe PROVIDER, confirm exact IDs, version and model list, and compare output to official CLI. Do not disclose account or token details in PRs.

For Codex use a three-call read-only report workflow. For Qoder and Antigravity native review is opt-in: verify native permissions and run only on safe prompts. Antigravity requires manual-provider consent. If a CLI cannot enforce requested restrictions, do not execute. Check model identity, structured output parsing, error normalization, usage fields, timeout behavior, and no changes outside the intended runtime directories. Test quota/auth failures using synthetic fixtures; do not deliberately exhaust subscriptions.

| Gate | Evidence |
| --- | --- |
| Formatting, compile, lint, unit/integration tests | CI URLs and exact commit |
| macOS discovery + provider smoke | Redacted report and CLI versions |
| Windows discovery + provider smoke | Redacted report and CLI versions |
| Remove/disable a provider | Candidate excluded without changing project roles |
| Quality gate | Tamper test rejects; live only submitted until human accepts |
| Failure/recovery | Call limit, interruption and stale-lock handling |
| Security | Confirm no secrets committed or provider policy bypass |

## Completion criteria

A green CI matrix, committed lockfile, at least one verified real adapter per claimed platform, redacted smoke evidence and reviewed known limitations. Do not call the full product complete until adaptive planning, isolated file-edit execution, measured routing, external plugins and stronger process-tree containment are designed and independently tested.
