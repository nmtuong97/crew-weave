# Adapter contract (draft v0)

This draft describes the target contract. The Rust trait implements metadata inspection, model listing and execution; provider-native resume/cancellation are not stable public APIs. See [external adapter v1](EXTERNAL_ADAPTERS.md) for the experimental wire protocol.

## Operations

| Operation | Requirement |
| --- | --- |
| discover | Detect known local executable candidates without executing untrusted code |
| probe | Verify version, compatibility and availability |
| list_models | Return model IDs and metadata through documented provider interfaces, or Unsupported |
| capabilities | Report capability evidence scoped to CLI version, model and environment |
| get_usage | Return reliable quota/usage snapshots when supported, or Unknown/Unsupported |
| execute | Invoke an approved official CLI with a scoped normalized request |
| cancel | Bound execution and stop supervised processes safely |
| resume | Optional provider-native continuation; otherwise resume via core checkpoints |

## Request

Versioned request schema should carry run/task IDs, role, execution profile, workspace scope, instructions/context references, required capabilities, permission policy, timeout and budget constraints. Provider-specific details are resolved inside the adapter or selected profile. Pass arguments safely without interpolating untrusted strings into shells.

## Result

Return run/task IDs, actual provider/model/version, normalized status, artifacts, bounded diagnostics, elapsed time, optional session reference, usage with units/provenance and structured errors. Missing metadata remains null/unknown; never infer zero cost. A successful subprocess is only a submitted result, not accepted work.

## Errors and routing

Distinguish unsupported, unavailable, auth-required, quota-exhausted, policy-denied, timeout, cancelled, transient failure and invalid output. The core owns routing, fallback and retry limits. Never retry or switch providers to bypass restrictions.

## Verification

Every adapter should include documented supported CLI versions, discovery fixtures, model parsing tests, execution fixtures, timeout/cancel tests, failure normalization and policy notes. If permissions cannot be enforced, fail closed. Live smoke tests are explicitly authorized and isolated. No secrets or real account identifiers in fixtures.

Mock and three built-in CLI adapters are implemented in source. Codex, Qoder and Antigravity compatibility with real installations remains unverified. Other tools may use explicitly registered external adapters or remain discovery-only.
