//! Intelligent Team Builder: versioned proposals, validation, diffing, and digest-bound approval.
use crate::adapters::Registry;
use crate::contracts::{Inventory, Permission, Role, SCHEMA_VERSION};
use crate::discovery;
use crate::gateway::{self, GatewayRequest};
use crate::project::{CuratedContext, Project};
use crate::router;
use crate::runtime::Policy;
use crate::store::{self, Layout};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io;

const ALLOWED_CAPABILITIES: &[&str] = &[
    "planning",
    "code_generation",
    "testing",
    "review",
    "writing",
    "fact_checking",
    "editing",
    "research",
    "synthesis",
    "analysis",
    "deterministic_tools",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamRole {
    pub id: String,
    pub responsibility: Role,
    pub specialization: String,
    pub task_classes: Vec<String>,
    pub required_capabilities: Vec<String>,
    pub permission: Permission,
    pub acceptance_rubric: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamProposal {
    pub schema_version: u32,
    pub project_name: String,
    pub domain: String,
    pub goal: String,
    pub roles: Vec<TeamRole>,
    pub provenance: String,
    pub uncertainty: Vec<String>,
    pub budget_calls: u32,
    pub proposal_digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamApproval {
    pub schema_version: u32,
    pub proposal_digest: String,
    pub approved_at: u64,
    pub approved_by: String,
    pub budget_calls: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionApproval {
    pub schema_version: u32,
    pub scope_digest: String,
    pub team_digest: String,
    pub campaign_id: String,
    pub approved_at: u64,
    pub approved_by: String,
}

fn valid_role_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        && !id.starts_with('-')
}

fn compute_digest(
    project_name: &str,
    domain: &str,
    goal: &str,
    roles: &[TeamRole],
    budget_calls: u32,
) -> String {
    let payload = serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "project_name": project_name,
        "domain": domain,
        "goal": goal,
        "roles": roles,
        "budget_calls": budget_calls,
    });
    let bytes = serde_json::to_vec(&payload).unwrap_or_default();
    store::digest(&bytes)
}

pub fn propose(project: &Project, goal_override: Option<&str>, budget_calls: u32) -> TeamProposal {
    let goal = goal_override
        .filter(|g| !g.trim().is_empty())
        .unwrap_or(project.goal.as_str())
        .to_owned();

    let roles = if project.complexity == "simple" && project.domain == "general" {
        vec![TeamRole {
            id: "solo_specialist".into(),
            responsibility: Role::Specialist,
            specialization: "Focused single-agent deliverable".into(),
            task_classes: vec!["execution".into(), "summarization".into()],
            required_capabilities: vec!["writing".into()],
            permission: Permission::ReadOnly,
            acceptance_rubric: vec!["Addresses user goal with verifiable local artifact".into()],
        }]
    } else {
        match project.domain.as_str() {
            "software" => vec![
                TeamRole {
                    id: "developer".into(),
                    responsibility: Role::Specialist,
                    specialization: "Software engineer".into(),
                    task_classes: vec!["implementation".into(), "bug_fix".into()],
                    required_capabilities: vec!["code_generation".into()],
                    permission: Permission::ReadOnly,
                    acceptance_rubric: vec![
                        "Produces bounded patch or artifact bundle".into(),
                        "No unsafe paths or unrequested edits".into(),
                    ],
                },
                TeamRole {
                    id: "tester".into(),
                    responsibility: Role::Assistant,
                    specialization: "Deterministic test and build verifier".into(),
                    task_classes: vec!["testing".into(), "verification".into()],
                    required_capabilities: vec!["testing".into(), "deterministic_tools".into()],
                    permission: Permission::ReadOnly,
                    acceptance_rubric: vec!["Allowed local build/test commands pass".into()],
                },
                TeamRole {
                    id: "code_reviewer".into(),
                    responsibility: Role::Reviewer,
                    specialization: "Independent code and test reviewer".into(),
                    task_classes: vec!["review".into(), "verification".into()],
                    required_capabilities: vec!["review".into()],
                    permission: Permission::ReadOnly,
                    acceptance_rubric: vec!["Verifies diff, test output, and goal alignment".into()],
                },
            ],
            "content" => vec![
                TeamRole {
                    id: "writer".into(),
                    responsibility: Role::Specialist,
                    specialization: "Content writer".into(),
                    task_classes: vec!["drafting".into(), "creative_production".into()],
                    required_capabilities: vec!["writing".into()],
                    permission: Permission::ReadOnly,
                    acceptance_rubric: vec!["Clear structured Markdown deliverable".into()],
                },
                TeamRole {
                    id: "fact_checker".into(),
                    responsibility: Role::Reviewer,
                    specialization: "Editorial and factual reviewer".into(),
                    task_classes: vec!["fact_checking".into(), "review".into()],
                    required_capabilities: vec!["fact_checking".into(), "review".into()],
                    permission: Permission::ReadOnly,
                    acceptance_rubric: vec!["Checks claims against supplied context".into()],
                },
                TeamRole {
                    id: "editor".into(),
                    responsibility: Role::Manager,
                    specialization: "Editorial coordinator".into(),
                    task_classes: vec!["planning".into(), "editing".into()],
                    required_capabilities: vec!["planning".into(), "editing".into()],
                    permission: Permission::ReadOnly,
                    acceptance_rubric: vec!["Coherent structure and tone".into()],
                },
            ],
            "research" | "data" => vec![
                TeamRole {
                    id: "research_analyst".into(),
                    responsibility: Role::Specialist,
                    specialization: "Research and data analyst".into(),
                    task_classes: vec!["research".into(), "analysis".into()],
                    required_capabilities: vec!["research".into(), "synthesis".into()],
                    permission: Permission::ReadOnly,
                    acceptance_rubric: vec!["Separates observed evidence from uncertainty".into()],
                },
                TeamRole {
                    id: "evidence_reviewer".into(),
                    responsibility: Role::Reviewer,
                    specialization: "Independent evidence reviewer".into(),
                    task_classes: vec!["review".into(), "verification".into()],
                    required_capabilities: vec!["review".into()],
                    permission: Permission::ReadOnly,
                    acceptance_rubric: vec!["Verifies citations and methodology".into()],
                },
            ],
            _ => vec![
                TeamRole {
                    id: "planner".into(),
                    responsibility: Role::Manager,
                    specialization: "Task planner".into(),
                    task_classes: vec!["planning".into()],
                    required_capabilities: vec!["planning".into()],
                    permission: Permission::ReadOnly,
                    acceptance_rubric: vec!["Actionable plan with explicit criteria".into()],
                },
                TeamRole {
                    id: "specialist".into(),
                    responsibility: Role::Specialist,
                    specialization: "Domain specialist".into(),
                    task_classes: vec!["execution".into(), "analysis".into()],
                    required_capabilities: vec!["analysis".into()],
                    permission: Permission::ReadOnly,
                    acceptance_rubric: vec!["Produces complete deliverable".into()],
                },
                TeamRole {
                    id: "reviewer".into(),
                    responsibility: Role::Reviewer,
                    specialization: "Independent reviewer".into(),
                    task_classes: vec!["review".into()],
                    required_capabilities: vec!["review".into()],
                    permission: Permission::ReadOnly,
                    acceptance_rubric: vec!["Verifies deliverable against plan".into()],
                },
            ],
        }
    };

    let mut uncertainty = Vec::new();
    if project.test_commands.is_empty() && project.domain == "software" {
        uncertainty
            .push("No standard test manifest detected; verify test command manually.".into());
    }
    if project.scan_truncated {
        uncertainty.push("Project scan was truncated at bounded file limit.".into());
    }

    let proposal_digest =
        compute_digest(&project.name, &project.domain, &goal, &roles, budget_calls);

    TeamProposal {
        schema_version: SCHEMA_VERSION,
        project_name: project.name.clone(),
        domain: project.domain.clone(),
        goal,
        roles,
        provenance: "offline_rule_based".into(),
        uncertainty,
        budget_calls,
        proposal_digest,
    }
}

pub fn validate(proposal: &TeamProposal) -> io::Result<()> {
    if proposal.schema_version != SCHEMA_VERSION
        || proposal.goal.trim().is_empty()
        || proposal.roles.is_empty()
        || proposal.roles.len() > 8
        || proposal.budget_calls == 0
    {
        return Err(store::invalid("invalid team proposal metadata"));
    }
    let expected = compute_digest(
        &proposal.project_name,
        &proposal.domain,
        &proposal.goal,
        &proposal.roles,
        proposal.budget_calls,
    );
    if proposal.proposal_digest != expected {
        return Err(store::invalid("team proposal digest mismatch"));
    }
    let mut seen = BTreeSet::new();
    for role in &proposal.roles {
        if !valid_role_id(&role.id) || !seen.insert(role.id.as_str()) {
            return Err(store::invalid("invalid or duplicate team role id"));
        }
        if role.specialization.trim().is_empty()
            || role.task_classes.is_empty()
            || role.acceptance_rubric.is_empty()
        {
            return Err(store::invalid("incomplete team role specification"));
        }
        for cap in &role.required_capabilities {
            if !ALLOWED_CAPABILITIES.contains(&cap.as_str()) {
                return Err(store::invalid("unsupported or fabricated team capability"));
            }
        }
    }
    Ok(())
}

pub fn proposal_path(layout: &Layout) -> std::path::PathBuf {
    layout.base.join("team.json")
}

pub fn approval_path(layout: &Layout) -> std::path::PathBuf {
    layout.local.join("team_approval.json")
}

pub fn execution_approval_path(layout: &Layout) -> std::path::PathBuf {
    layout.local.join("execution_approval.json")
}

#[allow(clippy::too_many_arguments)]
pub fn execution_scope_digest(
    goal: &str,
    team_digest: &str,
    approved_providers: &[String],
    native_review: bool,
    allow_manual: bool,
    timeout_seconds: u64,
    campaign_id: &str,
    max_calls: u32,
    context_scope_digest: &str,
) -> String {
    let mut providers = approved_providers.to_vec();
    providers.sort();
    let payload = serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "goal": goal,
        "team_digest": team_digest,
        "approved_providers": providers,
        "native_review": native_review,
        "allow_manual": allow_manual,
        "timeout_seconds": timeout_seconds,
        "campaign_id": campaign_id,
        "max_calls": max_calls,
        "context_scope_digest": context_scope_digest,
    });
    let bytes = serde_json::to_vec(&payload).unwrap_or_default();
    store::digest(&bytes)
}

pub fn approve_execution(
    layout: &Layout,
    scope_digest: &str,
    team_digest: &str,
    campaign_id: &str,
    approved_by: &str,
) -> io::Result<ExecutionApproval> {
    if scope_digest.trim().is_empty() || team_digest.trim().is_empty() {
        return Err(store::invalid("execution approval requires valid digests"));
    }
    let approval = ExecutionApproval {
        schema_version: SCHEMA_VERSION,
        scope_digest: scope_digest.to_owned(),
        team_digest: team_digest.to_owned(),
        campaign_id: campaign_id.to_owned(),
        approved_at: discovery::now(),
        approved_by: approved_by.to_owned(),
    };
    store::write_json(&execution_approval_path(layout), &approval)?;
    Ok(approval)
}

pub fn is_execution_approved(
    layout: &Layout,
    scope_digest: &str,
    team_digest: &str,
    campaign_id: &str,
) -> bool {
    let Ok(approval) = store::read_json::<ExecutionApproval>(&execution_approval_path(layout))
    else {
        return false;
    };
    approval.schema_version == SCHEMA_VERSION
        && approval.scope_digest == scope_digest
        && approval.team_digest == team_digest
        && approval.campaign_id == campaign_id
}

pub fn save_proposal(layout: &Layout, proposal: &TeamProposal) -> io::Result<()> {
    validate(proposal)?;
    store::write_json(&proposal_path(layout), proposal)
}

pub fn load_proposal(layout: &Layout) -> io::Result<TeamProposal> {
    let proposal: TeamProposal = store::read_json(&proposal_path(layout))?;
    validate(&proposal)?;
    Ok(proposal)
}

pub fn approve(
    layout: &Layout,
    proposal: &TeamProposal,
    approved_by: &str,
) -> io::Result<TeamApproval> {
    validate(proposal)?;
    let approval = TeamApproval {
        schema_version: SCHEMA_VERSION,
        proposal_digest: proposal.proposal_digest.clone(),
        approved_at: discovery::now(),
        approved_by: approved_by.to_owned(),
        budget_calls: proposal.budget_calls,
    };
    store::write_json(&approval_path(layout), &approval)?;
    Ok(approval)
}

pub fn is_approved(layout: &Layout, proposal: &TeamProposal) -> bool {
    if validate(proposal).is_err() {
        return false;
    }
    let Ok(approval) = store::read_json::<TeamApproval>(&approval_path(layout)) else {
        return false;
    };
    approval.schema_version == SCHEMA_VERSION
        && approval.proposal_digest == proposal.proposal_digest
        && approval.budget_calls == proposal.budget_calls
}

pub fn diff_summary(previous: Option<&TeamProposal>, current: &TeamProposal) -> Vec<String> {
    let Some(prev) = previous else {
        return vec![format!(
            "New proposal ({} roles, domain={})",
            current.roles.len(),
            current.domain
        )];
    };
    let mut changes = Vec::new();
    if prev.goal != current.goal {
        changes.push("goal changed".into());
    }
    if prev.domain != current.domain {
        changes.push(format!("domain: {} -> {}", prev.domain, current.domain));
    }
    if prev.budget_calls != current.budget_calls {
        changes.push(format!(
            "budget_calls: {} -> {}",
            prev.budget_calls, current.budget_calls
        ));
    }
    let prev_ids: Vec<_> = prev.roles.iter().map(|r| r.id.as_str()).collect();
    let curr_ids: Vec<_> = current.roles.iter().map(|r| r.id.as_str()).collect();
    if prev_ids != curr_ids {
        changes.push(format!("roles: {:?} -> {:?}", prev_ids, curr_ids));
    }
    if changes.is_empty() && prev.proposal_digest != current.proposal_digest {
        changes.push("role details changed".into());
    }
    changes
}

#[derive(Deserialize)]
struct RawAiTeamProposal {
    #[serde(default)]
    domain: String,
    roles: Vec<TeamRole>,
    #[serde(default)]
    uncertainty: Vec<String>,
}

pub fn parse_ai_proposal(
    raw_json: &str,
    project: &Project,
    goal: &str,
    budget_calls: u32,
    provenance: &str,
) -> io::Result<TeamProposal> {
    let trimmed = raw_json.trim();
    let json_slice = if let Some(start) = trimmed.find('{') {
        if let Some(end) = trimmed.rfind('}') {
            &trimmed[start..=end]
        } else {
            trimmed
        }
    } else {
        trimmed
    };
    let raw: RawAiTeamProposal = serde_json::from_str(json_slice)
        .map_err(|e| store::invalid(&format!("malformed AI team proposal JSON: {e}")))?;
    let domain = if raw.domain.trim().is_empty() {
        project.domain.clone()
    } else {
        raw.domain
    };
    let proposal_digest = compute_digest(&project.name, &domain, goal, &raw.roles, budget_calls);
    let proposal = TeamProposal {
        schema_version: SCHEMA_VERSION,
        project_name: project.name.clone(),
        domain,
        goal: goal.to_owned(),
        roles: raw.roles,
        provenance: provenance.to_owned(),
        uncertainty: raw.uncertainty,
        budget_calls,
        proposal_digest,
    };
    validate(&proposal)?;
    Ok(proposal)
}

#[allow(clippy::too_many_arguments)]
pub fn design_with_ai(
    registry: &Registry,
    layout: &Layout,
    project: &Project,
    context: &CuratedContext,
    goal: &str,
    policy: &Policy,
    inventory: &Inventory,
) -> io::Result<TeamProposal> {
    policy.validate_registry(registry)?;
    let designer_team = TeamProposal {
        schema_version: SCHEMA_VERSION,
        project_name: project.name.clone(),
        domain: project.domain.clone(),
        goal: format!("Design team for: {goal}"),
        roles: vec![TeamRole {
            id: "team_designer".into(),
            responsibility: Role::Architect,
            specialization: "Project-specific team designer".into(),
            task_classes: vec!["architecture".into(), "planning".into()],
            required_capabilities: vec!["planning".into()],
            permission: Permission::ReadOnly,
            acceptance_rubric: vec!["Valid structured TeamProposal JSON".into()],
        }],
        provenance: "designer_bootstrap".into(),
        uncertainty: vec![],
        budget_calls: policy.max_calls,
        proposal_digest: String::new(),
    };
    let mut designer_team = designer_team;
    designer_team.proposal_digest = compute_digest(
        &designer_team.project_name,
        &designer_team.domain,
        &designer_team.goal,
        &designer_team.roles,
        designer_team.budget_calls,
    );

    let candidate = if policy.mock {
        router::Candidate {
            provider: "mock".into(),
            model: "mock-v1".into(),
            effort: None,
            permission: Permission::ReadOnly,
            score: 100,
            rationale: "mock team designer".into(),
            manual: false,
        }
    } else {
        router::rank(
            inventory,
            Role::Architect,
            &policy.approved_providers,
            &project.disabled_providers,
            Permission::ReadOnly,
            policy.native_review,
            policy.allow_manual,
            None,
        )
        .into_iter()
        .next()
        .ok_or_else(|| store::invalid("no eligible provider for AI team designer"))?
    };

    let run_id = format!("design-{}", store::unique_id());
    layout.run_dir(&run_id, true)?;
    let ctx_json = serde_json::to_string_pretty(context).unwrap_or_default();
    let prompt = format!(
        "Design a minimal project-specific TeamProposal JSON for goal: {goal}\nCurated context:\n{ctx_json}\nReturn JSON with fields: domain, roles (id, responsibility, specialization, task_classes, required_capabilities, permission, acceptance_rubric), uncertainty."
    );

    if !policy.mock {
        // Explicit consent for the 1-call design step; caller must have verified --yes.
        save_proposal(layout, &designer_team)?;
        approve(layout, &designer_team, "explicit team-design consent")?;
        let scope = execution_scope_digest(
            &designer_team.goal,
            &designer_team.proposal_digest,
            &policy.approved_providers,
            policy.native_review,
            policy.allow_manual,
            policy.timeout_seconds,
            &policy.campaign_id,
            policy.max_calls,
            &context.context_digest,
        );
        approve_execution(
            layout,
            &scope,
            &designer_team.proposal_digest,
            &policy.campaign_id,
            "explicit team-design consent",
        )?;
    }

    let result = gateway::execute_inference(GatewayRequest {
        registry,
        layout,
        run_id: &run_id,
        task_id: "team_design",
        attempt: 1,
        role: Role::Architect,
        required_capabilities: &["planning".into()],
        goal: &designer_team.goal,
        context_scope_digest: &context.context_digest,
        team: &designer_team,
        policy,
        inventory,
        disabled_providers: &project.disabled_providers,
        candidate: &candidate,
        prompt,
        timeout_seconds: policy.timeout_seconds,
    })
    .map_err(|e| store::invalid(&e.to_string()))?;

    let provenance = format!("ai_designed:{}:{}", result.provider, result.model);
    let designed = parse_ai_proposal(
        &result.response,
        project,
        goal,
        policy.max_calls,
        &provenance,
    )?;
    // Save unapproved proposal so user must explicitly approve it before live execution.
    save_proposal(layout, &designed)?;
    Ok(designed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("crewweave-team-{tag}-{}", store::unique_id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn derives_distinct_teams_for_three_domains() {
        let sw = temp_dir("sw");
        std::fs::write(sw.join("Cargo.toml"), "[package]\nname=\"demo\"\n").unwrap();
        let p_sw = project::inspect(&sw, "Implement parser and unit tests", vec![]);
        let t_sw = propose(&p_sw, None, 3);
        validate(&t_sw).unwrap();
        assert_eq!(t_sw.domain, "software");
        assert!(t_sw.roles.iter().any(|r| r.id == "developer"));
        assert!(t_sw.roles.iter().any(|r| r.id == "tester"));

        let ct = temp_dir("ct");
        std::fs::write(ct.join("README.md"), "# Story\n").unwrap();
        let p_ct = project::inspect(&ct, "Draft a story chapter and verify facts", vec![]);
        let t_ct = propose(&p_ct, None, 3);
        validate(&t_ct).unwrap();
        assert_eq!(t_ct.domain, "content");
        assert!(t_ct.roles.iter().any(|r| r.id == "writer"));
        assert!(t_ct.roles.iter().any(|r| r.id == "fact_checker"));

        let rs = temp_dir("rs");
        std::fs::write(rs.join("notes.md"), "# Notes\n").unwrap();
        let p_rs = project::inspect(&rs, "Research local caching patterns", vec![]);
        let t_rs = propose(&p_rs, None, 3);
        validate(&t_rs).unwrap();
        assert_eq!(t_rs.domain, "research");
        assert!(t_rs.roles.iter().any(|r| r.id == "research_analyst"));

        let _ = std::fs::remove_dir_all(sw);
        let _ = std::fs::remove_dir_all(ct);
        let _ = std::fs::remove_dir_all(rs);
    }

    #[test]
    fn rejects_malicious_role_ids_and_fabricated_capabilities() {
        let dir = temp_dir("bad");
        let p = project::inspect(&dir, "Build feature", vec![]);
        let mut t = propose(&p, None, 3);
        t.roles[0].id = "../escape".into();
        assert!(validate(&t).is_err());

        let mut t2 = propose(&p, None, 3);
        t2.roles[0].required_capabilities.push("root_shell".into());
        t2.proposal_digest = compute_digest(
            &t2.project_name,
            &t2.domain,
            &t2.goal,
            &t2.roles,
            t2.budget_calls,
        );
        assert!(validate(&t2).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn approval_is_bound_to_proposal_digest_and_survives_provider_disable() {
        let dir = temp_dir("approve");
        let layout = Layout::open(&dir).unwrap();
        let p = project::inspect(&dir, "Research topic and verify sources", vec![]);
        let t = propose(&p, None, 3);
        save_proposal(&layout, &t).unwrap();
        assert!(!is_approved(&layout, &t));

        approve(&layout, &t, "explicit local human approval").unwrap();
        assert!(is_approved(&layout, &t));

        // Disabling a provider does not alter project roles or invalidate team proposal.
        let p_disabled = project::inspect(
            &dir,
            "Research topic and verify sources",
            vec!["qoder".into()],
        );
        let t_disabled = propose(&p_disabled, None, 3);
        assert_eq!(t_disabled.proposal_digest, t.proposal_digest);
        assert!(is_approved(&layout, &t_disabled));

        // Material goal change invalidates prior approval.
        let t_changed = propose(&p, Some("Different goal"), 3);
        assert!(!is_approved(&layout, &t_changed));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn parses_and_validates_ai_team_proposal() {
        let dir = temp_dir("ai-prop");
        let p = project::inspect(&dir, "Build CLI", vec![]);
        let json = r#"{"domain":"software","roles":[{"id":"builder","responsibility":"specialist","specialization":"Rust dev","task_classes":["implementation"],"required_capabilities":["code_generation"],"permission":"read_only","acceptance_rubric":["compiles"]}],"uncertainty":["no tests yet"]}"#;
        let prop = parse_ai_proposal(json, &p, "Build CLI", 4, "ai_designed:mock:mock-v1").unwrap();
        validate(&prop).unwrap();
        assert_eq!(prop.roles[0].id, "builder");
        assert!(parse_ai_proposal("not json", &p, "Build CLI", 4, "ai").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
