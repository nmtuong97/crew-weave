# Software Project Example

## Offline Mock Walkthrough (No Quota)

```powershell
crewweave init --project . --goal "Implement parser fix and unit tests"
crewweave team show --project .
crewweave team approve --project . --yes
crewweave run --project . --mock --dag --concurrency 2 --goal "Implement parser fix and unit tests"
crewweave eval --project . --mock
```

## Live Qoder Walkthrough (Explicit Consent Required)

```powershell
crewweave scan --project . --probe qoder --path "qoder=$env:USERPROFILE\.qoder\bin\qodercli\qodercli.exe"
crewweave run --project . --live qoder --native-review --max-calls 3 --timeout 120 --path "qoder=$env:USERPROFILE\.qoder\bin\qodercli\qodercli.exe" --goal "Draft a brief software change plan and test checklist in Markdown. Do not edit files."
crewweave status <RUN_ID> --project .
crewweave accept <RUN_ID> --project . --yes
```
