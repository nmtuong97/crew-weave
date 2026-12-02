//! Provider-agnostic eligibility and explainable ranking.
use crate::contracts::*;
use crate::discovery;
use crate::journal::{self, ModelMetrics};
use crate::project::Project;
use crate::team::TeamProposal;
use serde::{Deserialize, Serialize};

pub const MAX_CATALOG_AGE: u64 = 24 * 60 * 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    pub provider: String,
    pub model: String,
    pub effort: Option<String>,
    pub permission: Permission,
    pub score: i32,
    pub rationale: String,
    pub manual: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recommendation {
    pub role: Role,
    pub specialization: String,
    pub task_classes: Vec<String>,
    pub primary: Option<Candidate>,
    pub fallback: Vec<Candidate>,
    pub note: String,
}

fn tier_score(role: Role, tier: Tier) -> i32 {
    match (role, tier) {
        (Role::Architect | Role::Reviewer, Tier::Expert) => 90,
        (Role::Architect | Role::Reviewer, Tier::Balanced) => 75,
        (Role::Manager, Tier::Balanced) => 90,
        (Role::Manager, Tier::Expert) => 85,
        (Role::Specialist | Role::Assistant, Tier::Economy) => 90,
        (Role::Specialist | Role::Assistant, Tier::Balanced) => 80,
        (_, Tier::Expert) => 70,
        (_, Tier::Economy) => 55,
        (_, Tier::Unknown) => 40,
    }
}

// Keep the explicit eligibility parameters visible until policy contracts stabilize.
#[allow(clippy::too_many_arguments)]
pub fn rank(
    inventory: &Inventory,
    role: Role,
    allowed: &[String],
    disabled: &[String],
    permission: Permission,
    native_review: bool,
    allow_manual: bool,
    avoid: Option<(&str, &str)>,
) -> Vec<Candidate> {
    rank_with_journal(
        inventory,
        role,
        allowed,
        disabled,
        permission,
        native_review,
        allow_manual,
        avoid,
        &[],
    )
}

#[allow(clippy::too_many_arguments)]
pub fn rank_with_journal(
    inventory: &Inventory,
    role: Role,
    allowed: &[String],
    disabled: &[String],
    permission: Permission,
    native_review: bool,
    allow_manual: bool,
    avoid: Option<(&str, &str)>,
    metrics: &[ModelMetrics],
) -> Vec<Candidate> {
    rank_with_journal_for_class(
        inventory,
        role,
        allowed,
        disabled,
        permission,
        native_review,
        allow_manual,
        avoid,
        metrics,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn rank_with_journal_for_class(
    inventory: &Inventory,
    role: Role,
    allowed: &[String],
    disabled: &[String],
    permission: Permission,
    native_review: bool,
    allow_manual: bool,
    avoid: Option<(&str, &str)>,
    metrics: &[ModelMetrics],
    task_class: Option<&str>,
) -> Vec<Candidate> {
    let mut ranked = Vec::new();
    for provider in &inventory.providers {
        if provider.status != DiscoveryStatus::Verified
            || disabled.contains(&provider.id)
            || (!allowed.is_empty() && !allowed.contains(&provider.id))
            || (provider.manual_by_default && !allow_manual)
            || (provider.human_handoff_only && role != Role::Architect)
            || !provider
                .verified_at
                .is_some_and(|time| discovery::now().saturating_sub(time) <= MAX_CATALOG_AGE)
        {
            continue;
        }
        let actual_permission = if provider.permissions.contains(&permission) {
            permission
        } else if permission == Permission::ReadOnly
            && native_review
            && provider
                .permissions
                .contains(&Permission::ProviderNativeReview)
        {
            Permission::ProviderNativeReview
        } else {
            continue;
        };
        // An account-level window is a soft signal, not a per-model quota.
        // Ignore stale or already-reset windows rather than inferring a new quota.
        let pressure = provider.usage.as_ref().and_then(|usage| {
            let now = discovery::now();
            if now.saturating_sub(usage.observed_at) > 300 {
                return None;
            }
            usage
                .windows
                .iter()
                .filter(|window| window.resets_at.is_none_or(|reset| reset > now))
                .map(|window| window.used_percent)
                .filter(|percent| percent.is_finite())
                .reduce(f64::max)
        });
        let quota_penalty = pressure.map_or(0, |used| {
            if used >= 100.0 {
                30
            } else if used >= 90.0 {
                15
            } else {
                0
            }
        });
        for model in &provider.models {
            if model.quota_remaining == Some(0)
                || (!model.input_modalities.is_empty()
                    && !model.input_modalities.iter().any(|value| value == "text"))
            {
                continue;
            }
            let effort_preference: &[&str] = match role {
                Role::Architect | Role::Reviewer => &["high", "xhigh", "medium", "low"],
                Role::Manager | Role::Specialist => &["medium", "high", "low"],
                Role::Assistant => &["low", "minimal", "medium"],
            };
            let effort = effort_preference
                .iter()
                .find(|effort| model.efforts.iter().any(|item| item == **effort))
                .map(|value| (*value).to_owned());
            let independence_penalty =
                if avoid.is_some_and(|(p, m)| p == provider.id && m == model.id) {
                    35
                } else {
                    0
                };
            let evidence =
                journal::model_evidence_for_class(metrics, &provider.id, &model.id, task_class);
            let quality_adj = match evidence {
                Some((_, _, rate)) if rate >= 0.8 => 12,
                Some((_, _, rate)) if rate >= 0.5 => 4,
                Some((_, _, _)) => -30,
                None => 0,
            };
            // Unacceptable models never win on price.
            let allow_economy_bonus = evidence.is_none_or(|(_, _, rate)| rate >= 0.5);
            // A verified zero multiplier is a useful signal for low-risk tasks,
            // but it does not guarantee free or unlimited execution.
            let economy_bonus = if allow_economy_bonus
                && matches!(role, Role::Assistant | Role::Specialist)
                && model.credit_multiplier.as_deref() == Some("0")
                && model.credit_multiplier_source.is_some()
            {
                8
            } else {
                0
            };
            let score = tier_score(role, model.tier) + economy_bonus + quality_adj
                - independence_penalty
                - quota_penalty
                - if provider.manual_by_default { 5 } else { 0 };
            let evidence_note = match evidence {
                Some((n, acc, rate)) => format!(
                    "measured (n={n}, accepted={acc}, rate={:.0}%)",
                    rate * 100.0
                ),
                None => "heuristic only; unmeasured".to_owned(),
            };
            ranked.push(Candidate {
                provider: provider.id.clone(), model: model.id.clone(), effort,
                permission: actual_permission, score, manual: provider.manual_by_default,
                rationale: format!("Tier {:?} ({}); account pressure {:?}%; credit multiplier {:?}; model quota {:?}; permission {:?}; {}; {}.",
                    model.tier, model.tier_source, pressure, model.credit_multiplier,
                    model.quota_remaining, actual_permission,
                    if provider.human_handoff_only { "human handoff only; not an automated worker" } else { "subject to live policy" },
                    evidence_note),
            });
        }
    }
    ranked.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.provider.cmp(&b.provider))
            .then_with(|| a.model.cmp(&b.model))
    });
    ranked
}

pub fn recommend(project: &Project, inventory: &Inventory) -> Vec<Recommendation> {
    project.roles.iter().map(|spec| {
        let mut ranked = rank(
            inventory, spec.role, &[], &project.disabled_providers,
            Permission::ReadOnly, true, true, None,
        );
        // Manual providers may be recommended, never auto-approved for execution.
        let primary = if ranked.is_empty() { None } else { Some(ranked.remove(0)) };
        Recommendation {
            role: spec.role, specialization: spec.specialization.clone(), task_classes: spec.task_classes.clone(),
            primary, fallback: ranked.into_iter().take(3).collect(),
            note: if spec.role == Role::Assistant {
                "Use deterministic local tools first; candidate is for semantic tasks only.".into()
            } else {
                "Recommendation only; explicitly approve live provider permissions and call budget.".into()
            },
        }
    }).collect()
}

pub fn recommend_for_team(
    team: &TeamProposal,
    inventory: &Inventory,
    disabled: &[String],
    metrics: &[ModelMetrics],
) -> Vec<Recommendation> {
    team.roles
        .iter()
        .map(|spec| {
            let mut ranked = rank_with_journal(
                inventory,
                spec.responsibility,
                &[],
                disabled,
                spec.permission,
                true,
                true,
                None,
                metrics,
            );
            let primary = if ranked.is_empty() {
                None
            } else {
                Some(ranked.remove(0))
            };
            Recommendation {
                role: spec.responsibility,
                specialization: spec.specialization.clone(),
                task_classes: spec.task_classes.clone(),
                primary,
                fallback: ranked.into_iter().take(3).collect(),
                note: if spec.responsibility == Role::Assistant {
                    "Use deterministic local tools first; candidate is for semantic tasks only."
                        .into()
                } else {
                    "Recommendation only; explicitly approve live provider permissions and call budget."
                        .into()
                },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn provider(id: &str, tier: Tier, manual: bool, status: DiscoveryStatus) -> Provider {
        Provider {
            id: id.into(),
            executable: Executable {
                path: PathBuf::from(id),
                bytes: 1,
                modified_ns: 0,
            },
            status,
            version: Some("test".into()),
            models: vec![Model {
                id: format!("{id}-model"),
                display_name: id.into(),
                efforts: vec!["medium".into()],
                tier,
                tier_source: "test".into(),
                source: "fixture".into(),
                quota_remaining: None,
                credit_multiplier: None,
                credit_multiplier_source: None,
                input_modalities: vec![],
            }],
            permissions: vec![Permission::ReadOnly],
            manual_by_default: manual,
            human_handoff_only: false,
            error: None,
            verified_at: Some(discovery::now()),
            usage: None,
        }
    }

    #[test]
    fn disabling_removing_and_adding_providers_does_not_change_roles() {
        let mut inventory = Inventory {
            schema_version: SCHEMA_VERSION,
            scanned_at: discovery::now(),
            providers: vec![
                provider("alpha", Tier::Economy, false, DiscoveryStatus::Verified),
                provider("beta", Tier::Balanced, false, DiscoveryStatus::Verified),
                provider("gamma", Tier::Expert, true, DiscoveryStatus::Verified),
            ],
        };
        let ranked = rank(
            &inventory,
            Role::Specialist,
            &[],
            &[],
            Permission::ReadOnly,
            false,
            false,
            None,
        );
        assert_eq!(ranked[0].provider, "alpha");
        let ranked = rank(
            &inventory,
            Role::Specialist,
            &[],
            &["alpha".into()],
            Permission::ReadOnly,
            false,
            false,
            None,
        );
        assert_eq!(ranked[0].provider, "beta");
        inventory.providers.clear();
        assert!(rank(
            &inventory,
            Role::Manager,
            &[],
            &[],
            Permission::ReadOnly,
            false,
            false,
            None
        )
        .is_empty());
    }

    #[test]
    fn human_handoff_provider_is_an_architect_recommendation_only() {
        let mut human = provider("human", Tier::Expert, true, DiscoveryStatus::Verified);
        human.human_handoff_only = true;
        let inventory = Inventory {
            schema_version: SCHEMA_VERSION,
            scanned_at: discovery::now(),
            providers: vec![human],
        };
        assert!(rank(
            &inventory,
            Role::Manager,
            &[],
            &[],
            Permission::ReadOnly,
            true,
            true,
            None
        )
        .is_empty());
        let candidates = rank(
            &inventory,
            Role::Architect,
            &[],
            &[],
            Permission::ReadOnly,
            true,
            true,
            None,
        );
        assert_eq!(candidates.len(), 1);
        assert!(candidates[0].rationale.contains("human handoff only"));
    }

    #[test]
    fn stale_account_pressure_is_not_used_and_non_text_models_are_filtered() {
        let mut a = provider("a", Tier::Balanced, false, DiscoveryStatus::Verified);
        a.usage = Some(UsageSnapshot {
            source: "fixture".into(),
            observed_at: discovery::now().saturating_sub(600),
            windows: vec![UsageWindow {
                bucket: "test".into(),
                window: "primary".into(),
                used_percent: 100.0,
                duration_minutes: None,
                resets_at: None,
            }],
        });
        let mut b = provider("b", Tier::Expert, false, DiscoveryStatus::Verified);
        b.models[0].input_modalities = vec!["image".into()];
        let inventory = Inventory {
            schema_version: SCHEMA_VERSION,
            scanned_at: discovery::now(),
            providers: vec![a, b],
        };
        let ranked = rank(
            &inventory,
            Role::Manager,
            &[],
            &[],
            Permission::ReadOnly,
            false,
            false,
            None,
        );
        assert_eq!(ranked.len(), 1);
        assert_eq!(ranked[0].score, 90);
    }

    #[test]
    fn quota_zero_and_unverified_models_are_ineligible() {
        let mut p = provider("a", Tier::Expert, false, DiscoveryStatus::Verified);
        p.models[0].quota_remaining = Some(0);
        let inventory = Inventory {
            schema_version: SCHEMA_VERSION,
            scanned_at: discovery::now(),
            providers: vec![
                p,
                provider("b", Tier::Expert, false, DiscoveryStatus::Detected),
            ],
        };
        assert!(rank(
            &inventory,
            Role::Manager,
            &[],
            &[],
            Permission::ReadOnly,
            false,
            false,
            None
        )
        .is_empty());
    }

    #[test]
    fn evidence_shifts_routing_and_unacceptable_never_wins_on_price() {
        let mut cheap_bad = provider("p1", Tier::Economy, false, DiscoveryStatus::Verified);
        cheap_bad.models[0].id = "cheap-bad".into();
        cheap_bad.models[0].credit_multiplier = Some("0".into());
        cheap_bad.models[0].credit_multiplier_source = Some("fixture".into());

        let mut reliable = provider("p2", Tier::Balanced, false, DiscoveryStatus::Verified);
        reliable.models[0].id = "reliable".into();

        let inventory = Inventory {
            schema_version: SCHEMA_VERSION,
            scanned_at: discovery::now(),
            providers: vec![cheap_bad, reliable],
        };
        let metrics = vec![
            ModelMetrics {
                provider: "p1".into(),
                model: "cheap-bad".into(),
                task_class: "execution".into(),
                samples: 3,
                accepted: 0,
                first_pass_rate: 0.0,
                avg_rework: 1.0,
                avg_elapsed_ms: 50,
                cost_per_accepted: None,
                measured: true,
            },
            ModelMetrics {
                provider: "p2".into(),
                model: "reliable".into(),
                task_class: "execution".into(),
                samples: 3,
                accepted: 3,
                first_pass_rate: 1.0,
                avg_rework: 0.0,
                avg_elapsed_ms: 80,
                cost_per_accepted: None,
                measured: true,
            },
        ];
        let ranked = rank_with_journal(
            &inventory,
            Role::Specialist,
            &[],
            &[],
            Permission::ReadOnly,
            false,
            false,
            None,
            &metrics,
        );
        assert_eq!(ranked[0].model, "reliable");
        assert!(ranked[0].rationale.contains("measured"));
    }
}
