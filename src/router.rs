//! Provider-agnostic eligibility and explainable ranking.
use crate::contracts::*;
use crate::discovery;
use crate::project::Project;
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
    let mut ranked = Vec::new();
    for provider in &inventory.providers {
        if provider.status != DiscoveryStatus::Verified
            || disabled.contains(&provider.id)
            || (!allowed.is_empty() && !allowed.contains(&provider.id))
            || (provider.manual_by_default && !allow_manual)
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
        for model in &provider.models {
            if model.quota_remaining == Some(0) {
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
            let score = tier_score(role, model.tier)
                - independence_penalty
                - if provider.manual_by_default { 5 } else { 0 };
            ranked.push(Candidate {
                provider: provider.id.clone(), model: model.id.clone(), effort,
                permission: actual_permission, score, manual: provider.manual_by_default,
                rationale: format!("Tier {:?} ({}); quota/credit {}; permission {:?}; score is heuristic, not benchmark.",
                    model.tier, model.tier_source,
                    if model.quota_remaining.is_some() && model.credit_multiplier.is_some() { "reported" } else { "not fully known" },
                    actual_permission),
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
            }],
            permissions: vec![Permission::ReadOnly],
            manual_by_default: manual,
            error: None,
            verified_at: Some(discovery::now()),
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
}
