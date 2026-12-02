---
name: crewweave-runner
description: Run and review CrewWeave's bounded sequential plan-work-review workflow, resume checkpointed work and verify artifact evidence with explicit provider and human approval.
---

# CrewWeave runner

Use the mock workflow first to validate setup. Run crewweave run --mock --goal with the user's goal and record the returned run ID.

For real work, review the builder recommendation and provider policy. Run crewweave run --live PROVIDERS --max-calls N --goal only with explicit permission. Native-review providers need separate explicit authorization. Antigravity is human-handoff-only: do not invoke it through CrewWeave or another agent, even with --allow-manual. Offer the escalation report to the human for independent work in the official product. No hidden live calls, no bypass flags, no automatic application of generated patches.

Inspect crewweave status RUN_ID and the local run artifacts. A submitted report is not accepted. Check the plan, deliverable and review against the user's goal and evidence; only use crewweave accept RUN_ID --yes when a human has explicitly approved. Resume with original run policy; retry only after diagnosing the failure. Recover a stale lock only after verifying no process remains. Report blocked work and limits honestly.
