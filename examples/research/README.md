# Research / General Project Example

## Offline Mock Walkthrough (No Quota)

```powershell
crewweave init --project . --goal "Research local caching patterns and summarize trade-offs"
crewweave team show --project .
crewweave team approve --project . --yes
crewweave run --project . --mock --dag --goal "Research local caching patterns and summarize trade-offs"
crewweave metrics --project .
```

## Live Qoder Walkthrough (Explicit Consent Required)

```powershell
crewweave scan --project . --probe qoder
crewweave run --project . --live qoder --native-review --max-calls 3 --timeout 120 --goal "Summarize local-first caching trade-offs in Markdown. Do not edit files or contact external services."
crewweave accept <RUN_ID> --project . --yes
```
