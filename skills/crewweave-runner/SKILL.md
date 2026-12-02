---
name: crewweave-runner
description: Run and review CrewWeave's bounded sequential or adaptive DAG workflows, stage/promote verified artifacts, track shared campaign budgets, and resume checkpointed work with explicit human approval.
---

# CrewWeave runner

1. Validate setup offline first: `crewweave run --mock --dag --goal "..."` and `crewweave eval --mock`.
2. Initialize a shared campaign budget before multi-run work: `crewweave budget init --max-calls 12` (survives restarts and new runs; never resets on new run).
3. For live runs on Windows, obtain explicit owner approval for provider, `--native-review` (required for Qoder), and `--max-calls N`:
   `crewweave team approve --yes --live qoder --native-review --max-calls 3 --goal "..."`
   `crewweave run --dag --live qoder --native-review --max-calls 3 --timeout 120 --goal "..."`
   Antigravity is human-handoff-only and must never be invoked automatically.
4. Inspect progress with `crewweave status RUN_ID` or `crewweave inspect RUN_ID`; cancel pending tasks with `crewweave cancel RUN_ID`; supervise offline queues with `crewweave queue add|run|pause|cancel|status`.
5. For real file changes, stage bundles into isolated run staging (`crewweave stage RUN_ID --bundle bundle.json`), verify hashes/tests, and promote only after explicit human approval (`crewweave promote RUN_ID --digest SHA256 --yes`, reversible via `crewweave rollback RUN_ID --yes`).
6. Accept deliverables only after reviewing artifacts against the goal: `crewweave accept RUN_ID --yes`. Resume with the exact original policy; recover stale locks with `--recover-lock` only after confirming no runner process remains.
