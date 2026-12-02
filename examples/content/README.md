# Content Project Example

## Offline Mock Walkthrough (No Quota)

```powershell
crewweave init --project . --goal "Draft release notes and verify facts"
crewweave team show --project .
crewweave team approve --project . --yes
crewweave run --project . --mock --dag --goal "Draft release notes and verify facts"
```

## Live Qoder Walkthrough (Explicit Consent Required)

```powershell
crewweave scan --project . --probe qoder
crewweave run --project . --live qoder --native-review --max-calls 3 --timeout 120 --goal "Draft a short fictional release note in Markdown. Do not use tools or edit files."
crewweave accept <RUN_ID> --project . --yes
```
