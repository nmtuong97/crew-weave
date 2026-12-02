---
name: crewweave-builder
description: Use CrewWeave to inspect a local project and discover installed coding-agent CLIs, then propose a provider-neutral team and model routing without implicitly authorizing live agents.
---

# CrewWeave builder

Run from the intended trusted project root. Confirm CrewWeave is installed or use cargo run -- in its checkout with --project PATH. Read the project brief and policies first.

1. Run crewweave init --goal with the user's goal. Review detected executable paths and project signals.
2. Distinguish detected, adapter_required, verified and blocked. Do not execute unknown CLI candidates or install adapters automatically.
3. With explicit approval of the provider names and paths, use crewweave scan --probe PROVIDERS to retrieve official model metadata. Never extract credentials.
4. Run crewweave recommend. Explain the recommended primary and fallback models, uncertain quota, native permission limits, heuristic scores and any missing capabilities. Prefer deterministic tools for trivial work.
5. Keep device metadata local. Obtain explicit approval before a live run; do not treat a recommendation as permission.
