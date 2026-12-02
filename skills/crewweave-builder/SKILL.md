---
name: crewweave-builder
description: Use CrewWeave to inspect a local project, discover installed coding-agent CLIs, propose a versioned provider-neutral team, and record digest-bound approval without implicitly authorizing live agents.
---

# CrewWeave builder

Run from a trusted project root (or pass `--project PATH`). Read [AGENTS.md](../../AGENTS.md) and [SECURITY.md](../../SECURITY.md) first.

1. Run `crewweave init --goal "..."` to inspect project manifests/signals without executing any external CLI.
2. Run `crewweave scan` (no probes) and review `detected`, `adapter_required`, `verified`, and `blocked` states. Never auto-execute unknown CLIs or Windows `.cmd`/`.ps1` shims.
3. With explicit approval, run `crewweave scan --probe qoder` (or `--path qoder=/absolute/path/to/qodercli.exe`) to retrieve official model metadata. Never extract credentials.
4. Run `crewweave team show` / `crewweave team refresh --goal "..."` and `crewweave recommend` to review roles, primary/fallback models, heuristic vs measured scores, and unknown quota/cost fields.
5. Approve the proposal explicitly with `crewweave team approve --yes` (any material change to goal, roles, or budget invalidates prior approval).

## Portable install / uninstall (Windows x64)
- **Install:** Extract `crewweave-windows-x64.zip` into a local folder (e.g., `%LOCALAPPDATA%\CrewWeave\`) and invoke `crewweave.exe` directly or add that folder to your user `PATH`.
- **Uninstall:** Delete the extracted folder and remove it from your user `PATH`; remove `.crewweave\local\` in projects if desired.
