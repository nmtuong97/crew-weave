# Project brief

## Mission

Build a local-first, provider-agnostic AI team runtime. Given a project and a goal, CrewWeave should discover installed supported coding-agent CLIs, identify their available models, inspect project requirements, propose specialized roles and recommend models for specific tasks.

## Principles

1. **Human-driven:** approve providers, permissions and budget; escalation to human when authority is missing.
2. **Adapter-first:** add or remove providers without changing core workflows.
3. **Discovery-first:** inventory supported installed tools and verify models before routing.
4. **Capability-driven:** role and task requirements are independent of provider and model.
5. **Quota-aware:** prefer the least expensive eligible execution profile, optimize cost per accepted output, and preserve unknown usage.
6. **Evidence-first:** worker submissions require independent verification.
7. **Local-first:** separate portable project configuration from device inventory, secrets and runtime data.
8. **Policy-compliant:** invoke original supported CLI interfaces only; no credential extraction, raw-model proxy or limit bypass.

## Scope

Software, content production, research and data-processing projects. Supported deployment target for the first complete release: Windows x64 only. Qoder native is the verified live baseline; other providers are optional adapters. macOS/Linux live validation and installers are out of scope; existing portable code and compatibility CI should be retained where practical. See [Windows product completion goal](WINDOWS_PRODUCT_COMPLETION_GOAL.md).

## Non-goals

An LLM inference proxy, credential manager, mandatory four-tier swarm, full autonomous 24/7 operation in the first MVP, or an uncontrolled scanner of every executable on disk.

## Success criteria

- A scan reports detected, supported, verified and ready providers separately.
- Model and quota metadata include provenance, freshness and explicit unknown states.
- A project recommendation explains primary/fallback models and trade-offs, with human approval before execution.
- Adding/removing providers changes registry configuration, not business workflows.
- End-to-end mock runs validate routing, result normalization, evidence gates and recovery without live quota.
