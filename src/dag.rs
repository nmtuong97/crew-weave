//! Adaptive Task DAG contracts, validator, and durable bounded scheduler.
use crate::adapters::Registry;
use crate::budget;
use crate::contracts::*;
use crate::discovery;
use crate::gateway::{self, GatewayRequest};
use crate::journal::{self, JournalEntry, JournalOutcome};
use crate::ledger;
use crate::project::Project;
use crate::router::{self, Candidate};
use crate::runtime::{Evidence, Policy};
use crate::store::{self, Layout, RunLock};
use crate::team::{self, TeamProposal};
use crate::workspace::{self, ArtifactBundle, VerifierResult};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io;
use std::path::Path;
use std::sync::Mutex;

pub const MAX_DAG_TASKS: usize = 16;
pub const MAX_DAG_DEPTH: usize = 8;
pub const MAX_DAG_FAN_OUT: usize = 6;
pub const KNOWN_VERIFIER_IDS: &[&str] = &[
    "nonempty",
    "sha256",
    "artifact_schema",
    "cargo_check",
    "cargo_test",
    "rubric_check",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DagTaskStatus {
    Pending,
    Ready,
    Running,
    Submitted,
    Verified,
    Reviewing,
    Reviewed,
    Accepted,
    Rework,
    Blocked,
    Failed,
    Canceled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DependencyGate {
    Submitted,
    #[default]
    Verified,
    Accepted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewOutcome {
    Pass,
    Rework,
    Reject,
    Escalate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewVerdict {
    pub schema_version: u32,
    pub verdict: ReviewOutcome,
    pub artifact_digest: String,
    pub summary: String,
    #[serde(default)]
    pub findings: Vec<String>,
    #[serde(default)]
    pub reviewer_independent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DagTaskSpec {
    pub id: String,
    pub goal: String,
    pub role_id: String,
    pub role: Role,
    pub depends_on: Vec<String>,
    pub required_capabilities: Vec<String>,
    pub permission: Permission,
    pub expected_outputs: Vec<String>,
    pub acceptance_criteria: Vec<String>,
    pub verifier_ids: Vec<String>,
    #[serde(default)]
    pub deterministic_only: bool,
    #[serde(default)]
    pub dependency_gate: DependencyGate,
    pub risk: String,
    pub timeout_seconds: u64,
    pub max_retries: u32,
    pub budget_calls: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskGraph {
    pub schema_version: u32,
    pub goal: String,
    pub tasks: Vec<DagTaskSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DagTaskState {
    pub spec: DagTaskSpec,
    pub status: DagTaskStatus,
    pub attempts: u32,
    pub candidate: Option<Candidate>,
    pub evidence: Option<Evidence>,
    #[serde(default)]
    pub verifier_results: Vec<VerifierResult>,
    #[serde(default)]
    pub review_verdict: Option<ReviewVerdict>,
    pub error: Option<AgentError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DagRunState {
    pub schema_version: u32,
    pub id: String,
    pub goal: String,
    pub project_domain: String,
    pub team_digest: String,
    #[serde(default)]
    pub context_scope_digest: String,
    pub policy: Policy,
    pub concurrency: usize,
    pub calls_used: u32,
    pub tasks: Vec<DagTaskState>,
    pub created_at: u64,
    pub updated_at: u64,
    pub accepted_by: Option<String>,
    pub canceled: bool,
}

impl DagRunState {
    pub fn blocked(&self) -> bool {
        self.tasks
            .iter()
            .any(|t| matches!(t.status, DagTaskStatus::Blocked | DagTaskStatus::Failed))
    }

    pub fn all_accepted(&self) -> bool {
        self.tasks
            .iter()
            .all(|t| t.status == DagTaskStatus::Accepted)
    }

    pub fn validate(&self, id: &str) -> io::Result<()> {
        self.policy.validate()?;
        if self.schema_version != SCHEMA_VERSION
            || self.id != id
            || self.goal.trim().is_empty()
            || self.tasks.is_empty()
            || self.tasks.len() > MAX_DAG_TASKS
            || self.calls_used > self.policy.max_calls
        {
            return Err(store::invalid("invalid or incompatible DAG run state"));
        }
        let mut seen = BTreeSet::new();
        for task in &self.tasks {
            if !valid_task_id(&task.spec.id) || !seen.insert(task.spec.id.as_str()) {
                return Err(store::invalid("invalid or duplicate task id in DAG state"));
            }
            if task.attempts > task.spec.max_retries + 2 {
                return Err(store::invalid("DAG task attempts exceed limit"));
            }
        }
        Ok(())
    }
}

fn valid_task_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && !id.starts_with('-')
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

fn safe_relative_output(path: &str) -> bool {
    crate::path_policy::validate_rel_path(path).is_ok()
}

pub fn validate_graph(graph: &TaskGraph, team: &TeamProposal, max_calls: u32) -> io::Result<()> {
    if graph.schema_version != SCHEMA_VERSION
        || graph.goal.trim().is_empty()
        || graph.tasks.is_empty()
        || graph.tasks.len() > MAX_DAG_TASKS
    {
        return Err(store::invalid("invalid DAG size or metadata"));
    }
    let mut by_id = BTreeMap::new();
    let mut total_budget = 0u32;
    for task in &graph.tasks {
        if !valid_task_id(&task.id) || by_id.insert(task.id.as_str(), task).is_some() {
            return Err(store::invalid("invalid or duplicate DAG task id"));
        }
        let Some(team_role) = team.roles.iter().find(|r| r.id == task.role_id) else {
            return Err(store::invalid("DAG task references unknown team role"));
        };
        if task.role != team_role.responsibility {
            return Err(store::invalid(
                "DAG task role mismatches team role responsibility",
            ));
        }
        if task.permission == Permission::WorkspaceWrite
            && team_role.permission == Permission::ReadOnly
        {
            return Err(store::invalid(
                "DAG task permission exceeds team role permission",
            ));
        }
        for cap in &task.required_capabilities {
            let allowed_det = task.deterministic_only && cap == "deterministic_tools";
            if !allowed_det && !team_role.required_capabilities.contains(cap) {
                return Err(store::invalid(
                    "DAG task capability not granted by team role",
                ));
            }
        }
        for v in &task.verifier_ids {
            if !KNOWN_VERIFIER_IDS.contains(&v.as_str()) {
                return Err(store::invalid("unsupported verifier ID in DAG task"));
            }
        }
        if task.timeout_seconds == 0 || task.timeout_seconds > 3600 || task.max_retries > 3 {
            return Err(store::invalid("invalid DAG task bounds"));
        }
        if !task.deterministic_only && task.budget_calls == 0 {
            return Err(store::invalid(
                "non-deterministic DAG task must reserve >= 1 call",
            ));
        }
        for out in &task.expected_outputs {
            if !safe_relative_output(out) {
                return Err(store::invalid("unsafe expected output path in DAG"));
            }
        }
        total_budget = total_budget.saturating_add(task.budget_calls);
    }
    if total_budget > max_calls {
        return Err(store::invalid("DAG reserved budget exceeds max_calls"));
    }

    let mut in_degree: BTreeMap<&str, usize> = BTreeMap::new();
    let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for task in &graph.tasks {
        in_degree.insert(task.id.as_str(), task.depends_on.len());
        let mut seen_deps = BTreeSet::new();
        for dep in &task.depends_on {
            if dep == &task.id || !by_id.contains_key(dep.as_str()) || !seen_deps.insert(dep) {
                return Err(store::invalid("invalid or cyclic DAG dependency"));
            }
            children
                .entry(dep.as_str())
                .or_default()
                .push(task.id.as_str());
        }
    }
    if children.values().any(|list| list.len() > MAX_DAG_FAN_OUT) {
        return Err(store::invalid("DAG fan-out exceeds limit"));
    }

    // Kahn's topological sort + depth calculation.
    let mut queue = VecDeque::new();
    let mut depth: BTreeMap<&str, usize> = BTreeMap::new();
    for (&id, &deg) in &in_degree {
        if deg == 0 {
            queue.push_back(id);
            depth.insert(id, 1);
        }
    }
    let mut visited = 0usize;
    let mut max_depth = 0usize;
    while let Some(node) = queue.pop_front() {
        visited += 1;
        let d = depth[node];
        max_depth = max_depth.max(d);
        if let Some(nexts) = children.get(node) {
            for &next in nexts {
                let next_d = depth.get(next).copied().unwrap_or(0).max(d + 1);
                depth.insert(next, next_d);
                let deg = in_degree
                    .get_mut(next)
                    .ok_or_else(|| store::invalid("missing DAG node in topological sort"))?;
                *deg -= 1;
                if *deg == 0 {
                    queue.push_back(next);
                }
            }
        }
    }
    if visited != graph.tasks.len() {
        return Err(store::invalid("DAG contains a dependency cycle"));
    }
    if max_depth > MAX_DAG_DEPTH {
        return Err(store::invalid("DAG depth exceeds limit"));
    }
    Ok(())
}

pub fn plan_for_project(
    project: &Project,
    team: &TeamProposal,
    goal: &str,
    max_calls: u32,
) -> TaskGraph {
    let first_role = &team.roles[0];
    let reviewer_role = team
        .roles
        .iter()
        .find(|r| r.responsibility == Role::Reviewer)
        .unwrap_or(first_role);
    let specialist_role = team
        .roles
        .iter()
        .find(|r| r.responsibility == Role::Specialist)
        .unwrap_or(first_role);
    let manager_role = team
        .roles
        .iter()
        .find(|r| r.responsibility == Role::Manager)
        .unwrap_or(first_role);
    let assistant_role = team
        .roles
        .iter()
        .find(|r| r.responsibility == Role::Assistant)
        .unwrap_or(first_role);

    let tasks = if team.roles.len() == 1 || max_calls < 4 {
        let mut list = vec![DagTaskSpec {
            id: "deliverable".into(),
            goal: goal.to_owned(),
            role_id: specialist_role.id.clone(),
            role: specialist_role.responsibility,
            depends_on: vec![],
            required_capabilities: specialist_role.required_capabilities.clone(),
            permission: specialist_role.permission,
            expected_outputs: vec!["deliverable.md".into()],
            acceptance_criteria: specialist_role.acceptance_rubric.clone(),
            verifier_ids: vec!["nonempty".into(), "sha256".into()],
            deterministic_only: false,
            dependency_gate: DependencyGate::Verified,
            risk: "low".into(),
            timeout_seconds: 120,
            max_retries: 1,
            budget_calls: 1,
        }];
        if max_calls >= 2 && team.roles.len() > 1 {
            list.push(DagTaskSpec {
                id: "review".into(),
                goal: format!("Independently review deliverable for: {goal}"),
                role_id: reviewer_role.id.clone(),
                role: reviewer_role.responsibility,
                depends_on: vec!["deliverable".into()],
                required_capabilities: reviewer_role.required_capabilities.clone(),
                permission: reviewer_role.permission,
                expected_outputs: vec!["review.md".into()],
                acceptance_criteria: reviewer_role.acceptance_rubric.clone(),
                verifier_ids: vec!["nonempty".into(), "sha256".into()],
                deterministic_only: false,
                dependency_gate: DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 120,
                max_retries: 1,
                budget_calls: 1,
            });
        }
        list
    } else if project.domain == "content" {
        vec![
            DagTaskSpec {
                id: "outline".into(),
                goal: format!("Create editorial outline for: {goal}"),
                role_id: manager_role.id.clone(),
                role: manager_role.responsibility,
                depends_on: vec![],
                required_capabilities: manager_role.required_capabilities.clone(),
                permission: manager_role.permission,
                expected_outputs: vec!["outline.md".into()],
                acceptance_criteria: manager_role.acceptance_rubric.clone(),
                verifier_ids: vec!["nonempty".into(), "sha256".into()],
                deterministic_only: false,
                dependency_gate: DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 120,
                max_retries: 1,
                budget_calls: 1,
            },
            DagTaskSpec {
                id: "draft".into(),
                goal: format!("Draft content deliverable for: {goal}"),
                role_id: specialist_role.id.clone(),
                role: specialist_role.responsibility,
                depends_on: vec!["outline".into()],
                required_capabilities: specialist_role.required_capabilities.clone(),
                permission: specialist_role.permission,
                expected_outputs: vec!["draft.md".into()],
                acceptance_criteria: specialist_role.acceptance_rubric.clone(),
                verifier_ids: vec!["nonempty".into(), "sha256".into(), "rubric_check".into()],
                deterministic_only: false,
                dependency_gate: DependencyGate::Verified,
                risk: "medium".into(),
                timeout_seconds: 120,
                max_retries: 1,
                budget_calls: 1,
            },
            DagTaskSpec {
                id: "fact_check".into(),
                goal: format!("Fact-check draft against context for: {goal}"),
                role_id: reviewer_role.id.clone(),
                role: reviewer_role.responsibility,
                depends_on: vec!["draft".into()],
                required_capabilities: reviewer_role.required_capabilities.clone(),
                permission: reviewer_role.permission,
                expected_outputs: vec!["fact_check.md".into()],
                acceptance_criteria: reviewer_role.acceptance_rubric.clone(),
                verifier_ids: vec!["nonempty".into(), "sha256".into()],
                deterministic_only: false,
                dependency_gate: DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 120,
                max_retries: 1,
                budget_calls: 1,
            },
            DagTaskSpec {
                id: "edit_review".into(),
                goal: format!("Final editorial polish and sign-off for: {goal}"),
                role_id: manager_role.id.clone(),
                role: manager_role.responsibility,
                depends_on: vec!["fact_check".into()],
                required_capabilities: manager_role.required_capabilities.clone(),
                permission: manager_role.permission,
                expected_outputs: vec!["edit_review.md".into()],
                acceptance_criteria: manager_role.acceptance_rubric.clone(),
                verifier_ids: vec!["nonempty".into(), "sha256".into()],
                deterministic_only: false,
                dependency_gate: DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 120,
                max_retries: 1,
                budget_calls: 1,
            },
        ]
    } else if project.domain == "research" || project.domain == "data" {
        vec![
            DagTaskSpec {
                id: "source_analysis".into(),
                goal: format!("Analyze primary evidence for: {goal}"),
                role_id: specialist_role.id.clone(),
                role: specialist_role.responsibility,
                depends_on: vec![],
                required_capabilities: specialist_role.required_capabilities.clone(),
                permission: specialist_role.permission,
                expected_outputs: vec!["source_analysis.md".into()],
                acceptance_criteria: specialist_role.acceptance_rubric.clone(),
                verifier_ids: vec!["nonempty".into(), "sha256".into()],
                deterministic_only: false,
                dependency_gate: DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 120,
                max_retries: 1,
                budget_calls: 1,
            },
            DagTaskSpec {
                id: "counter_evidence".into(),
                goal: format!("Examine edge cases and limitations for: {goal}"),
                role_id: specialist_role.id.clone(),
                role: specialist_role.responsibility,
                depends_on: vec![],
                required_capabilities: specialist_role.required_capabilities.clone(),
                permission: specialist_role.permission,
                expected_outputs: vec!["counter_evidence.md".into()],
                acceptance_criteria: specialist_role.acceptance_rubric.clone(),
                verifier_ids: vec!["nonempty".into(), "sha256".into()],
                deterministic_only: false,
                dependency_gate: DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 120,
                max_retries: 1,
                budget_calls: 1,
            },
            DagTaskSpec {
                id: "synthesize".into(),
                goal: "Deterministic synthesis verification of research streams".into(),
                role_id: first_role.id.clone(),
                role: first_role.responsibility,
                depends_on: vec!["source_analysis".into(), "counter_evidence".into()],
                required_capabilities: vec!["deterministic_tools".into()],
                permission: Permission::ReadOnly,
                expected_outputs: vec!["synthesize.md".into()],
                acceptance_criteria: vec!["Both research streams exist and match SHA-256".into()],
                verifier_ids: vec!["sha256".into()],
                deterministic_only: true,
                dependency_gate: DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 30,
                max_retries: 0,
                budget_calls: 0,
            },
            DagTaskSpec {
                id: "review".into(),
                goal: format!("Independently review research synthesis for: {goal}"),
                role_id: reviewer_role.id.clone(),
                role: reviewer_role.responsibility,
                depends_on: vec!["synthesize".into()],
                required_capabilities: reviewer_role.required_capabilities.clone(),
                permission: reviewer_role.permission,
                expected_outputs: vec!["review.md".into()],
                acceptance_criteria: reviewer_role.acceptance_rubric.clone(),
                verifier_ids: vec!["nonempty".into(), "sha256".into()],
                deterministic_only: false,
                dependency_gate: DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 120,
                max_retries: 1,
                budget_calls: 1,
            },
        ]
    } else {
        vec![
            DagTaskSpec {
                id: "plan".into(),
                goal: format!("Create structured execution plan for: {goal}"),
                role_id: manager_role.id.clone(),
                role: manager_role.responsibility,
                depends_on: vec![],
                required_capabilities: manager_role.required_capabilities.clone(),
                permission: manager_role.permission,
                expected_outputs: vec!["plan.md".into()],
                acceptance_criteria: manager_role.acceptance_rubric.clone(),
                verifier_ids: vec!["nonempty".into(), "sha256".into()],
                deterministic_only: false,
                dependency_gate: DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 120,
                max_retries: 1,
                budget_calls: 1,
            },
            DagTaskSpec {
                id: "work_primary".into(),
                goal: format!("Produce primary deliverable for: {goal}"),
                role_id: specialist_role.id.clone(),
                role: specialist_role.responsibility,
                depends_on: vec!["plan".into()],
                required_capabilities: specialist_role.required_capabilities.clone(),
                permission: specialist_role.permission,
                expected_outputs: vec!["work_primary.md".into()],
                acceptance_criteria: specialist_role.acceptance_rubric.clone(),
                verifier_ids: vec!["nonempty".into(), "sha256".into()],
                deterministic_only: false,
                dependency_gate: DependencyGate::Verified,
                risk: "medium".into(),
                timeout_seconds: 120,
                max_retries: 1,
                budget_calls: 1,
            },
            DagTaskSpec {
                id: "work_supporting".into(),
                goal: format!("Produce supporting evidence/checklist for: {goal}"),
                role_id: specialist_role.id.clone(),
                role: specialist_role.responsibility,
                depends_on: vec!["plan".into()],
                required_capabilities: specialist_role.required_capabilities.clone(),
                permission: specialist_role.permission,
                expected_outputs: vec!["work_supporting.md".into()],
                acceptance_criteria: specialist_role.acceptance_rubric.clone(),
                verifier_ids: vec!["nonempty".into(), "sha256".into()],
                deterministic_only: false,
                dependency_gate: DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 120,
                max_retries: 1,
                budget_calls: 1,
            },
            DagTaskSpec {
                id: "join_verify".into(),
                goal: "Deterministic join verification of branch artifacts".into(),
                role_id: assistant_role.id.clone(),
                role: assistant_role.responsibility,
                depends_on: vec!["work_primary".into(), "work_supporting".into()],
                required_capabilities: vec!["deterministic_tools".into()],
                permission: Permission::ReadOnly,
                expected_outputs: vec!["join_verify.md".into()],
                acceptance_criteria: vec!["All branch artifacts exist and match SHA-256".into()],
                verifier_ids: vec!["sha256".into()],
                deterministic_only: true,
                dependency_gate: DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 30,
                max_retries: 0,
                budget_calls: 0,
            },
            DagTaskSpec {
                id: "review".into(),
                goal: format!("Independently review joined deliverables for: {goal}"),
                role_id: reviewer_role.id.clone(),
                role: reviewer_role.responsibility,
                depends_on: vec!["join_verify".into()],
                required_capabilities: reviewer_role.required_capabilities.clone(),
                permission: reviewer_role.permission,
                expected_outputs: vec!["review.md".into()],
                acceptance_criteria: reviewer_role.acceptance_rubric.clone(),
                verifier_ids: vec!["nonempty".into(), "sha256".into()],
                deterministic_only: false,
                dependency_gate: DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 120,
                max_retries: 1,
                budget_calls: 1,
            },
        ]
    };

    TaskGraph {
        schema_version: SCHEMA_VERSION,
        goal: goal.to_owned(),
        tasks,
    }
}

pub fn parse_task_graph(raw_json: &str, goal: &str) -> io::Result<TaskGraph> {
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
    let mut graph: TaskGraph = serde_json::from_str(json_slice)
        .map_err(|e| store::invalid(&format!("malformed planner TaskGraph JSON: {e}")))?;
    if graph.goal.trim().is_empty() {
        graph.goal = goal.to_owned();
    }
    Ok(graph)
}

#[allow(clippy::too_many_arguments)]
pub fn plan_with_gateway(
    registry: &Registry,
    layout: &Layout,
    project: &Project,
    team: &TeamProposal,
    goal: &str,
    policy: &Policy,
    inventory: &Inventory,
) -> io::Result<TaskGraph> {
    if policy.mock {
        let g = plan_for_project(project, team, goal, policy.max_calls);
        validate_graph(&g, team, policy.max_calls)?;
        return Ok(g);
    }
    let planner_role = team
        .roles
        .iter()
        .find(|r| r.responsibility == Role::Manager)
        .unwrap_or(&team.roles[0]);
    let candidate = router::rank(
        inventory,
        planner_role.responsibility,
        &policy.approved_providers,
        &project.disabled_providers,
        planner_role.permission,
        policy.native_review,
        policy.allow_manual,
        None,
    )
    .into_iter()
    .next()
    .ok_or_else(|| store::invalid("no eligible planner candidate"))?;

    let ctx_digest = gateway::context_scope_digest(&project.domain, &project.signals);
    let run_id = format!("plan-{}", store::unique_id());
    layout.run_dir(&run_id, true)?;
    let team_json = serde_json::to_string_pretty(team).unwrap_or_default();
    let prompt = format!(
        "Produce a bounded TaskGraph JSON for goal: {goal}\nMax calls: {}\nTeamProposal:\n{team_json}",
        policy.max_calls
    );
    let result = gateway::execute_inference(GatewayRequest {
        registry,
        layout,
        run_id: &run_id,
        task_id: "adaptive_plan",
        attempt: 1,
        role: planner_role.responsibility,
        required_capabilities: &planner_role.required_capabilities,
        goal,
        context_scope_digest: &ctx_digest,
        team,
        policy,
        inventory,
        disabled_providers: &project.disabled_providers,
        candidate: &candidate,
        prompt,
        timeout_seconds: policy.timeout_seconds,
    })
    .map_err(|e| store::invalid(&e.to_string()))?;

    let graph = parse_task_graph(&result.response, goal)?;
    validate_graph(&graph, team, policy.max_calls)?;
    Ok(graph)
}

fn dag_state_path(dir: &Path) -> std::path::PathBuf {
    dir.join("dag_state.json")
}

pub fn load_dag(layout: &Layout, id: &str) -> io::Result<DagRunState> {
    let dir = layout.run_dir(id, false)?;
    let state: DagRunState = store::read_json(&dag_state_path(&dir))?;
    state.validate(id)?;
    Ok(state)
}

fn save_dag(dir: &Path, state: &mut DagRunState) -> io::Result<()> {
    state.updated_at = discovery::now();
    store::write_json(&dag_state_path(dir), state)
}

fn sync_dag_escalation(dir: &Path, state: &DagRunState) -> io::Result<()> {
    let report = dir.join("NEEDS_T3.md");
    if let Some(task) = state
        .tasks
        .iter()
        .find(|t| matches!(t.status, DagTaskStatus::Blocked | DagTaskStatus::Failed))
    {
        let kind = task.error.as_ref().map_or(ErrorKind::Failed, |e| e.kind);
        let text = format!(
            "# Human / architect escalation (DAG)\n\nRun: {}\nTask: {}\nRole: {}\nError: {:?}\nAttempts: {}\nCalls used: {}/{}\n\nNo architect agent was invoked automatically. Inspect dag_state.json and artifact evidence before approving a bounded retry.\n",
            state.id,
            task.spec.id,
            task.spec.role_id,
            kind,
            task.attempts,
            state.calls_used,
            state.policy.max_calls
        );
        store::write(&report, text.as_bytes())?;
    } else if report.exists() {
        let _ = std::fs::remove_file(&report);
    }
    Ok(())
}

fn verified_task_artifact(dir: &Path, task: &DagTaskState) -> io::Result<Vec<u8>> {
    let evidence = task
        .evidence
        .as_ref()
        .ok_or_else(|| store::invalid("missing DAG task evidence"))?;
    let data = store::read(&dir.join(&evidence.filename))?;
    if data.is_empty() || evidence.bytes != data.len() || store::digest(&data) != evidence.sha256 {
        return Err(store::invalid(
            "DAG artifact hash mismatch or empty evidence",
        ));
    }
    Ok(data)
}

pub fn create_dag_run(
    registry: &Registry,
    layout: &Layout,
    project: &Project,
    goal: &str,
    policy: Policy,
    inventory: &Inventory,
    concurrency: usize,
) -> io::Result<DagRunState> {
    create_dag_run_with_graph(
        registry,
        layout,
        project,
        goal,
        policy,
        inventory,
        concurrency,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn create_dag_run_with_graph(
    registry: &Registry,
    layout: &Layout,
    project: &Project,
    goal: &str,
    policy: Policy,
    inventory: &Inventory,
    concurrency: usize,
    explicit_graph: Option<TaskGraph>,
) -> io::Result<DagRunState> {
    policy.validate_registry(registry)?;
    let context_digest = gateway::context_scope_digest(&project.domain, &project.signals);
    let team_proposal = if policy.mock {
        let proposal = team::propose(project, Some(goal), policy.max_calls);
        team::validate(&proposal)?;
        proposal
    } else {
        let proposal = team::load_proposal(layout).map_err(|_| {
            store::invalid(
                "live DAG run requires a saved, approved team proposal (run `crewweave team approve --yes --live ...`)",
            )
        })?;
        if !team::is_approved(layout, &proposal) {
            return Err(store::invalid(
                "live DAG run blocked: team proposal is not approved or has changed",
            ));
        }
        let scope_digest = team::execution_scope_digest(
            goal,
            &proposal.proposal_digest,
            &policy.approved_providers,
            policy.native_review,
            policy.allow_manual,
            policy.timeout_seconds,
            &policy.campaign_id,
            policy.max_calls,
            &context_digest,
        );
        if !team::is_execution_approved(
            layout,
            &scope_digest,
            &proposal.proposal_digest,
            &policy.campaign_id,
        ) {
            return Err(store::invalid(
                "live DAG run blocked: execution scope is not approved or scope changed",
            ));
        }
        budget::ensure_campaign(layout, &policy.campaign_id, policy.max_calls, None)?;
        proposal
    };
    let graph = explicit_graph
        .unwrap_or_else(|| plan_for_project(project, &team_proposal, goal, policy.max_calls));
    validate_graph(&graph, &team_proposal, policy.max_calls)?;

    let id = store::unique_id();
    let dir = layout.run_dir(&id, true)?;
    let _lock = RunLock::acquire(&dir, false)?;
    let now = discovery::now();
    let mut state = DagRunState {
        schema_version: SCHEMA_VERSION,
        id,
        goal: goal.to_owned(),
        project_domain: project.domain.clone(),
        team_digest: team_proposal.proposal_digest.clone(),
        context_scope_digest: context_digest,
        policy: policy.clone(),
        concurrency: concurrency.clamp(1, 4),
        calls_used: 0,
        tasks: graph
            .tasks
            .into_iter()
            .map(|spec| DagTaskState {
                spec,
                status: DagTaskStatus::Pending,
                attempts: 0,
                candidate: None,
                evidence: None,
                verifier_results: vec![],
                review_verdict: None,
                error: None,
            })
            .collect(),
        created_at: now,
        updated_at: now,
        accepted_by: None,
        canceled: false,
    };
    save_dag(&dir, &mut state)?;
    let _ = ledger::append_event_idempotent(
        layout,
        &state.id,
        &format!("dag-create-{}", state.id),
        "run_created",
        &format!("tasks={}", state.tasks.len()),
    );
    advance_dag(
        registry,
        layout,
        &dir,
        &mut state,
        &team_proposal,
        inventory,
        &project.disabled_providers,
        false,
    )?;
    Ok(state)
}

pub fn resume_dag_run(
    registry: &Registry,
    layout: &Layout,
    id: &str,
    inventory: &Inventory,
    retry: bool,
    recover_lock: bool,
) -> io::Result<DagRunState> {
    let dir = layout.run_dir(id, false)?;
    let _lock = RunLock::acquire(&dir, recover_lock)?;
    let mut state: DagRunState = store::read_json(&dag_state_path(&dir))?;
    state.validate(id)?;
    state.policy.validate_registry(registry)?;
    if state.canceled {
        return Ok(state);
    }
    let mut recovered = false;
    for task in &mut state.tasks {
        if task.status == DagTaskStatus::Running {
            task.status = DagTaskStatus::Blocked;
            task.error = Some(AgentError::new(
                ErrorKind::Failed,
                "interrupted; verify old process stopped before retry",
            ));
            let _ = budget::mark_interrupted(
                layout,
                &state.policy.campaign_id,
                &state.id,
                &format!("{}:{}", task.spec.id, task.attempts),
            );
            recovered = true;
        }
    }
    if recovered {
        save_dag(&dir, &mut state)?;
        let _ = ledger::append_event_idempotent(
            layout,
            &state.id,
            &format!("dag-recover-{}", state.updated_at),
            "run_recovered",
            "interrupted running task marked blocked",
        );
    }
    let team_proposal = if state.policy.mock {
        let p = crate::project::inspect(&layout.project, &state.goal, vec![]);
        let t = team::propose(&p, Some(&state.goal), state.policy.max_calls);
        team::validate(&t)?;
        t
    } else {
        let proposal = team::load_proposal(layout)?;
        if !team::is_approved(layout, &proposal) || proposal.proposal_digest != state.team_digest {
            return Err(store::invalid(
                "live DAG resume blocked: team proposal approval missing or changed",
            ));
        }
        let scope_digest = team::execution_scope_digest(
            &state.goal,
            &proposal.proposal_digest,
            &state.policy.approved_providers,
            state.policy.native_review,
            state.policy.allow_manual,
            state.policy.timeout_seconds,
            &state.policy.campaign_id,
            state.policy.max_calls,
            &state.context_scope_digest,
        );
        if !team::is_execution_approved(
            layout,
            &scope_digest,
            &proposal.proposal_digest,
            &state.policy.campaign_id,
        ) {
            return Err(store::invalid(
                "live DAG resume blocked: execution approval missing or stale",
            ));
        }
        proposal
    };
    for task in &state.tasks {
        if matches!(
            task.status,
            DagTaskStatus::Submitted
                | DagTaskStatus::Verified
                | DagTaskStatus::Reviewed
                | DagTaskStatus::Accepted
        ) {
            verified_task_artifact(&dir, task)?;
        }
    }
    advance_dag(
        registry,
        layout,
        &dir,
        &mut state,
        &team_proposal,
        inventory,
        &[],
        retry,
    )?;
    Ok(state)
}

pub fn replan_dag_run(
    layout: &Layout,
    id: &str,
    new_tasks: Vec<DagTaskSpec>,
    team: &TeamProposal,
) -> io::Result<DagRunState> {
    if new_tasks.is_empty() {
        return Err(store::invalid("replan requires at least one task"));
    }
    let dir = layout.run_dir(id, false)?;
    let _lock = RunLock::acquire(&dir, false)?;
    let mut state: DagRunState = store::read_json(&dag_state_path(&dir))?;
    if state.canceled {
        return Err(store::invalid("cannot replan canceled DAG run"));
    }
    if team.proposal_digest != state.team_digest {
        return Err(store::invalid("replan team digest mismatch"));
    }
    if !state.policy.mock && !team::is_approved(layout, team) {
        return Err(store::invalid(
            "replan blocked: team approval missing or stale",
        ));
    }
    let additional_budget: u32 = new_tasks.iter().map(|t| t.budget_calls).sum();
    let remaining_budget = state.policy.max_calls.saturating_sub(state.calls_used);
    if additional_budget > remaining_budget {
        return Err(store::invalid("replan exceeds remaining run budget"));
    }
    let mut combined_specs: Vec<DagTaskSpec> = state.tasks.iter().map(|t| t.spec.clone()).collect();
    combined_specs.extend(new_tasks.iter().cloned());
    let combined_graph = TaskGraph {
        schema_version: SCHEMA_VERSION,
        goal: state.goal.clone(),
        tasks: combined_specs,
    };
    // Validate full combined graph against team, bounds, cycles, depth, fan-out.
    validate_graph(
        &combined_graph,
        team,
        state.calls_used.saturating_add(remaining_budget),
    )?;
    for spec in new_tasks {
        state.tasks.push(DagTaskState {
            spec,
            status: DagTaskStatus::Pending,
            attempts: 0,
            candidate: None,
            evidence: None,
            verifier_results: vec![],
            review_verdict: None,
            error: None,
        });
    }
    save_dag(&dir, &mut state)?;
    Ok(state)
}

pub fn cancel_dag_run(layout: &Layout, id: &str) -> io::Result<DagRunState> {
    let dir = layout.run_dir(id, false)?;
    let _lock = RunLock::acquire(&dir, false)?;
    let mut state: DagRunState = store::read_json(&dag_state_path(&dir))?;
    state.canceled = true;
    for task in &mut state.tasks {
        if matches!(
            task.status,
            DagTaskStatus::Pending | DagTaskStatus::Ready | DagTaskStatus::Rework
        ) {
            task.status = DagTaskStatus::Canceled;
        }
    }
    save_dag(&dir, &mut state)?;
    let _ = ledger::append_event_idempotent(
        layout,
        id,
        &format!("dag-cancel-{id}"),
        "run_canceled",
        "canceled by user",
    );
    Ok(state)
}

pub fn accept_dag_run(layout: &Layout, id: &str, approver: &str) -> io::Result<DagRunState> {
    let dir = layout.run_dir(id, false)?;
    let _lock = RunLock::acquire(&dir, false)?;
    let mut state: DagRunState = store::read_json(&dag_state_path(&dir))?;
    state.validate(id)?;
    if state.canceled || state.blocked() {
        return Err(store::invalid("cannot accept blocked or canceled DAG run"));
    }
    for task in &state.tasks {
        if !matches!(
            task.status,
            DagTaskStatus::Submitted
                | DagTaskStatus::Verified
                | DagTaskStatus::Reviewed
                | DagTaskStatus::Accepted
        ) {
            return Err(store::invalid(
                "all DAG tasks must be submitted/verified/reviewed before human acceptance",
            ));
        }
        verified_task_artifact(&dir, task)?;
    }
    for task in &mut state.tasks {
        task.status = DagTaskStatus::Accepted;
    }
    state.accepted_by = Some(approver.to_owned());
    save_dag(&dir, &mut state)?;
    let _ = ledger::append_event_idempotent(
        layout,
        id,
        &format!("dag-accept-{id}"),
        "run_accepted",
        approver,
    );
    Ok(state)
}

fn is_ready(task: &DagTaskState, all: &[DagTaskState], retry: bool) -> bool {
    let eligible_status = match task.status {
        DagTaskStatus::Pending | DagTaskStatus::Ready | DagTaskStatus::Rework => true,
        DagTaskStatus::Blocked if retry && task.attempts <= task.spec.max_retries => {
            !task.error.as_ref().is_some_and(|e| {
                matches!(
                    e.kind,
                    ErrorKind::AuthRequired | ErrorKind::QuotaExhausted | ErrorKind::PolicyDenied
                )
            })
        }
        _ => false,
    };
    if !eligible_status {
        return false;
    }
    task.spec.depends_on.iter().all(|dep| {
        all.iter().any(|other| {
            other.spec.id == *dep
                && match task.spec.dependency_gate {
                    DependencyGate::Submitted => matches!(
                        other.status,
                        DagTaskStatus::Submitted
                            | DagTaskStatus::Verified
                            | DagTaskStatus::Reviewed
                            | DagTaskStatus::Accepted
                    ),
                    DependencyGate::Verified => matches!(
                        other.status,
                        DagTaskStatus::Verified | DagTaskStatus::Reviewed | DagTaskStatus::Accepted
                    ),
                    DependencyGate::Accepted => other.status == DagTaskStatus::Accepted,
                }
        })
    })
}

fn select_candidate(
    layout: &Layout,
    state: &DagRunState,
    task: &DagTaskState,
    inventory: &Inventory,
) -> Option<Candidate> {
    if state.policy.mock {
        return Some(Candidate {
            provider: "mock".into(),
            model: "mock-v1".into(),
            effort: None,
            permission: Permission::ReadOnly,
            score: 100,
            rationale: "deterministic DAG mock".into(),
            manual: false,
        });
    }
    let avoid = if task.spec.role == Role::Reviewer {
        state
            .tasks
            .iter()
            .find(|t| t.spec.role == Role::Specialist)
            .and_then(|t| t.candidate.as_ref())
            .map(|c| (c.provider.as_str(), c.model.as_str()))
    } else {
        None
    };
    let metrics = journal::load(layout)
        .map(|e| journal::summarize(&e))
        .unwrap_or_default();
    router::rank_with_journal_for_class(
        inventory,
        task.spec.role,
        &state.policy.approved_providers,
        &[],
        Permission::ReadOnly,
        state.policy.native_review,
        state.policy.allow_manual,
        avoid,
        &metrics,
        Some(task.spec.role.name()),
    )
    .into_iter()
    .next()
}

fn extract_json_block(text: &str) -> Option<&str> {
    let trimmed = text.trim();
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        return Some(trimmed);
    }
    if let Some(start_fence) = trimmed.find("```json") {
        let rest = &trimmed[start_fence + 7..];
        if let Some(end_fence) = rest.find("```") {
            return Some(rest[..end_fence].trim());
        }
    }
    None
}

fn try_stage_artifact_bundle(
    layout: &Layout,
    run_id: &str,
    task_id: &str,
    attempt: u32,
    response: &str,
) -> Result<Option<String>, AgentError> {
    let Some(json_str) = extract_json_block(response) else {
        return Ok(None);
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str) else {
        return Ok(None);
    };
    if val.get("changes").is_none() {
        return Ok(None);
    }
    let mut bundle: ArtifactBundle = serde_json::from_str(json_str).map_err(|e| {
        AgentError::new(
            ErrorKind::InvalidOutput,
            format!("invalid artifact bundle JSON: {e}"),
        )
    })?;
    bundle.schema_version = SCHEMA_VERSION;
    bundle.run_id = run_id.to_owned();
    bundle.task_id = task_id.to_owned();
    bundle.attempt = attempt;
    let manifest = workspace::stage_bundle(layout, &bundle).map_err(|e| {
        AgentError::new(
            ErrorKind::PolicyDenied,
            format!("artifact staging rejected: {e}"),
        )
    })?;
    Ok(Some(manifest.bundle_sha256))
}

fn try_parse_review_verdict(
    response: &str,
    expected_digests: &[String],
    reviewer_independent: bool,
) -> Result<Option<ReviewVerdict>, AgentError> {
    let Some(json_str) = extract_json_block(response) else {
        return Ok(None);
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str) else {
        return Ok(None);
    };
    if val.get("verdict").is_none() {
        return Ok(None);
    }
    let mut verdict: ReviewVerdict = serde_json::from_str(json_str).map_err(|e| {
        AgentError::new(
            ErrorKind::InvalidOutput,
            format!("invalid review verdict JSON: {e}"),
        )
    })?;
    if !expected_digests.is_empty() && !expected_digests.contains(&verdict.artifact_digest) {
        return Err(AgentError::new(
            ErrorKind::InvalidOutput,
            "review verdict artifact_digest does not match reviewed artifact",
        ));
    }
    verdict.reviewer_independent = reviewer_independent;
    Ok(Some(verdict))
}

#[allow(clippy::too_many_arguments)]
fn advance_dag(
    registry: &Registry,
    layout: &Layout,
    dir: &Path,
    state: &mut DagRunState,
    team_proposal: &TeamProposal,
    inventory: &Inventory,
    disabled_providers: &[String],
    mut retry: bool,
) -> io::Result<()> {
    loop {
        if state.canceled {
            break;
        }
        let mut ready_indices = Vec::new();
        for (idx, task) in state.tasks.iter().enumerate() {
            if is_ready(task, &state.tasks, retry) {
                ready_indices.push(idx);
            }
        }
        retry = false;
        if ready_indices.is_empty() {
            break;
        }

        // Partition deterministic tasks (0 AI calls) from AI tasks.
        let batch: Vec<usize> = ready_indices
            .into_iter()
            .take(state.concurrency.max(1))
            .collect();

        let mut planned = Vec::new();
        for idx in batch {
            let task = &state.tasks[idx];
            if task.spec.deterministic_only {
                let mut dep_summary = Vec::new();
                let mut dep_failed = None;
                for dep in &task.spec.depends_on {
                    match state.tasks.iter().find(|t| t.spec.id == *dep) {
                        Some(prev) => match verified_task_artifact(dir, prev) {
                            Ok(bytes) => {
                                dep_summary.push(format!(
                                    "{}:sha256={}",
                                    dep,
                                    store::digest(&bytes)
                                ));
                            }
                            Err(e) => {
                                dep_failed = Some(e.to_string());
                                break;
                            }
                        },
                        None => {
                            dep_failed = Some(format!("missing dependency {dep}"));
                            break;
                        }
                    }
                }
                if let Some(reason) = dep_failed {
                    state.tasks[idx].status = DagTaskStatus::Blocked;
                    state.tasks[idx].error =
                        Some(AgentError::new(ErrorKind::InvalidOutput, reason));
                    continue;
                }
                planned.push((idx, None, dep_summary.join("\n")));
                continue;
            }
            if state.calls_used >= state.policy.max_calls {
                state.tasks[idx].status = DagTaskStatus::Blocked;
                state.tasks[idx].error = Some(AgentError::new(
                    ErrorKind::QuotaExhausted,
                    "call limit reached",
                ));
                continue;
            }
            let Some(candidate) = select_candidate(layout, state, task, inventory) else {
                state.tasks[idx].status = DagTaskStatus::Blocked;
                state.tasks[idx].error = Some(AgentError::new(
                    ErrorKind::Unavailable,
                    "no eligible verified model candidate",
                ));
                continue;
            };
            let specialist_cand = state
                .tasks
                .iter()
                .find(|t| t.spec.role == Role::Specialist)
                .and_then(|t| t.candidate.as_ref());
            let reviewer_independent = specialist_cand
                .is_none_or(|sp| sp.provider != candidate.provider || sp.model != candidate.model);
            if task.spec.role == Role::Reviewer
                && state.policy.require_independent_reviewer
                && !state.policy.mock
                && !reviewer_independent
            {
                state.tasks[idx].status = DagTaskStatus::Blocked;
                state.tasks[idx].error = Some(AgentError::new(
                    ErrorKind::PolicyDenied,
                    "independent reviewer required by policy; escalate to human",
                ));
                continue;
            }

            let mut prompt = format!(
                "CrewWeave DAG task {}\nRole: {} ({:?})\nGoal: {}\nAcceptance criteria: {}\n",
                task.spec.id,
                task.spec.role_id,
                task.spec.role,
                task.spec.goal,
                task.spec.acceptance_criteria.join("; ")
            );
            for dep in &task.spec.depends_on {
                if let Some(prev) = state.tasks.iter().find(|t| t.spec.id == *dep) {
                    let bytes = verified_task_artifact(dir, prev)?;
                    let sha = store::digest(&bytes);
                    let text = String::from_utf8_lossy(&bytes);
                    let verifiers: Vec<String> = prev
                        .verifier_results
                        .iter()
                        .map(|v| format!("{}={}", v.verifier, v.passed))
                        .collect();
                    prompt.push_str(&format!(
                        "\n--- Prior {} (sha256={}, verifiers=[{}]) ---\n{}\n--- End {} ---\n",
                        dep,
                        sha,
                        verifiers.join(", "),
                        text,
                        dep
                    ));
                }
            }
            state.calls_used += 1;
            state.tasks[idx].attempts += 1;
            state.tasks[idx].status = DagTaskStatus::Running;
            state.tasks[idx].candidate = Some(candidate.clone());
            planned.push((idx, Some(candidate), prompt));
        }
        save_dag(dir, state)?;

        let results: Mutex<Vec<(usize, Result<AgentResult, AgentError>)>> = Mutex::new(Vec::new());
        let policy_ref = &state.policy;
        let goal_ref = &state.goal;
        let ctx_digest_ref = &state.context_scope_digest;

        std::thread::scope(|scope| {
            for (idx, maybe_cand, prompt) in &planned {
                let idx = *idx;
                let task_spec = state.tasks[idx].spec.clone();
                let attempt = state.tasks[idx].attempts;
                let run_id = state.id.clone();
                let res_ref = &results;
                scope.spawn(move || {
                    let outcome = match maybe_cand {
                        None => {
                            let summary = format!(
                                "DETERMINISTIC_JOIN_VERIFIED\ntask={}\ndeps={}\n{}\n",
                                task_spec.id,
                                task_spec.depends_on.join(","),
                                prompt
                            );
                            Ok(AgentResult {
                                schema_version: SCHEMA_VERSION,
                                provider: "deterministic".into(),
                                model: "local-verifier".into(),
                                response: summary,
                                session_id: None,
                                elapsed_ms: 0,
                                input_tokens: None,
                                output_tokens: None,
                                attested_model: None,
                                usage_provenance: Some("deterministic_local".into()),
                                usage_valid: false,
                            })
                        }
                        Some(cand) => gateway::execute_inference(GatewayRequest {
                            registry,
                            layout,
                            run_id: &run_id,
                            task_id: &task_spec.id,
                            attempt,
                            role: task_spec.role,
                            required_capabilities: &task_spec.required_capabilities,
                            goal: goal_ref,
                            context_scope_digest: ctx_digest_ref,
                            team: team_proposal,
                            policy: policy_ref,
                            inventory,
                            disabled_providers,
                            candidate: cand,
                            prompt: prompt.clone(),
                            timeout_seconds: task_spec.timeout_seconds,
                        }),
                    };
                    if let Ok(mut guard) = res_ref.lock() {
                        guard.push((idx, outcome));
                    }
                });
            }
        });

        let collected = results
            .into_inner()
            .map_err(|_| store::invalid("DAG worker mutex poisoned"))?;
        for (idx, outcome) in collected {
            match outcome {
                Ok(res) => {
                    let filename = format!("{}.md", state.tasks[idx].spec.id);
                    let data = res.response.as_bytes();
                    store::write(&dir.join(&filename), data)?;
                    let evidence_sha = store::digest(data);
                    let prov_version = inventory
                        .providers
                        .iter()
                        .find(|p| p.id == res.provider)
                        .and_then(|p| p.version.clone());
                    let effort = state.tasks[idx]
                        .candidate
                        .as_ref()
                        .and_then(|c| c.effort.clone());
                    let _ = journal::append_idempotent(
                        layout,
                        &JournalEntry {
                            schema_version: SCHEMA_VERSION,
                            entry_id: format!(
                                "dag-{}-{}-{}",
                                state.id, state.tasks[idx].spec.id, state.tasks[idx].attempts
                            ),
                            timestamp: discovery::now(),
                            task_class: state.tasks[idx].spec.role.name().to_owned(),
                            provider: res.provider.clone(),
                            requested_model: res.model.clone(),
                            attested_model: res.attested_model.clone(),
                            effort,
                            version: prov_version,
                            outcome: JournalOutcome::Accepted,
                            first_pass_accepted: state.tasks[idx].attempts == 1,
                            rework_count: state.tasks[idx].attempts.saturating_sub(1),
                            elapsed_ms: res.elapsed_ms,
                            input_tokens: res.input_tokens,
                            output_tokens: res.output_tokens,
                            usage_valid: res.usage_valid,
                            usage_provenance: res.usage_provenance.clone(),
                            cost_known: false,
                            cost_units: None,
                            reviewer_independent: true,
                        },
                    );
                    state.tasks[idx].evidence = Some(Evidence {
                        filename,
                        sha256: evidence_sha,
                        bytes: data.len(),
                        elapsed_ms: res.elapsed_ms,
                        input_tokens: res.input_tokens,
                        output_tokens: res.output_tokens,
                        attested_model: res.attested_model,
                        usage_valid: res.usage_valid,
                        usage_provenance: res.usage_provenance,
                    });
                    state.tasks[idx].error = None;

                    if !state.tasks[idx].spec.deterministic_only
                        && state.tasks[idx].spec.role != Role::Reviewer
                    {
                        if let Err(err) = try_stage_artifact_bundle(
                            layout,
                            &state.id,
                            &state.tasks[idx].spec.id,
                            state.tasks[idx].attempts,
                            &res.response,
                        ) {
                            state.tasks[idx].error = Some(err);
                            state.tasks[idx].status = DagTaskStatus::Blocked;
                            continue;
                        }
                    }

                    let mut v_results = Vec::new();
                    let mut all_verifiers_passed = true;
                    for v_id in &state.tasks[idx].spec.verifier_ids {
                        match workspace::run_typed_verifier(layout, &state.id, v_id, data) {
                            Ok(vr) => {
                                if !vr.passed {
                                    all_verifiers_passed = false;
                                }
                                v_results.push(vr);
                            }
                            Err(e) => {
                                all_verifiers_passed = false;
                                v_results.push(VerifierResult {
                                    verifier: v_id.clone(),
                                    passed: false,
                                    summary: e.to_string(),
                                });
                            }
                        }
                    }
                    state.tasks[idx].verifier_results = v_results;

                    if !all_verifiers_passed {
                        let can_rework =
                            state.tasks[idx].attempts <= state.tasks[idx].spec.max_retries;
                        state.tasks[idx].error = Some(AgentError::new(
                            ErrorKind::Failed,
                            "deterministic verifier failed",
                        ));
                        state.tasks[idx].status = if can_rework {
                            DagTaskStatus::Rework
                        } else {
                            DagTaskStatus::Blocked
                        };
                        continue;
                    }

                    if state.tasks[idx].spec.role == Role::Reviewer {
                        let mut expected_digests: Vec<String> = state.tasks[idx]
                            .spec
                            .depends_on
                            .iter()
                            .filter_map(|dep| {
                                state
                                    .tasks
                                    .iter()
                                    .find(|t| t.spec.id == *dep)
                                    .and_then(|t| t.evidence.as_ref())
                                    .map(|e| e.sha256.clone())
                            })
                            .collect();
                        if let Ok(manifest) = workspace::verify_manifest(layout, &state.id) {
                            expected_digests.push(manifest.bundle_sha256);
                        }
                        let specialist_cand = state
                            .tasks
                            .iter()
                            .find(|t| t.spec.role == Role::Specialist)
                            .and_then(|t| t.candidate.as_ref());
                        let rev_cand = state.tasks[idx].candidate.as_ref();
                        let rev_indep = match (specialist_cand, rev_cand) {
                            (Some(s), Some(r)) => s.provider != r.provider || s.model != r.model,
                            _ => true,
                        };
                        match try_parse_review_verdict(&res.response, &expected_digests, rev_indep)
                        {
                            Ok(Some(verdict)) => {
                                let verdict_str = match verdict.verdict {
                                    ReviewOutcome::Pass => "pass",
                                    ReviewOutcome::Rework => "rework",
                                    ReviewOutcome::Reject => "reject",
                                    ReviewOutcome::Escalate => "escalate",
                                };
                                let _ = workspace::set_manifest_review_verdict(
                                    layout,
                                    &state.id,
                                    verdict_str,
                                );
                                state.tasks[idx].review_verdict = Some(verdict.clone());
                                match verdict.verdict {
                                    ReviewOutcome::Pass => {
                                        state.tasks[idx].status = if state.policy.mock {
                                            DagTaskStatus::Accepted
                                        } else {
                                            DagTaskStatus::Reviewed
                                        };
                                    }
                                    ReviewOutcome::Rework => {
                                        let mut reworked_upstream = false;
                                        let deps = state.tasks[idx].spec.depends_on.clone();
                                        for dep in deps {
                                            if let Some(up) =
                                                state.tasks.iter_mut().find(|t| t.spec.id == dep)
                                            {
                                                if up.attempts <= up.spec.max_retries
                                                    && state.calls_used < state.policy.max_calls
                                                {
                                                    up.status = DagTaskStatus::Rework;
                                                    reworked_upstream = true;
                                                } else {
                                                    up.status = DagTaskStatus::Blocked;
                                                }
                                            }
                                        }
                                        state.tasks[idx].status = if reworked_upstream
                                            && state.calls_used < state.policy.max_calls
                                        {
                                            DagTaskStatus::Pending
                                        } else {
                                            DagTaskStatus::Blocked
                                        };
                                    }
                                    ReviewOutcome::Reject => {
                                        state.tasks[idx].error = Some(AgentError::new(
                                            ErrorKind::Failed,
                                            verdict.summary,
                                        ));
                                        state.tasks[idx].status = DagTaskStatus::Failed;
                                    }
                                    ReviewOutcome::Escalate => {
                                        state.tasks[idx].error = Some(AgentError::new(
                                            ErrorKind::PolicyDenied,
                                            verdict.summary,
                                        ));
                                        state.tasks[idx].status = DagTaskStatus::Blocked;
                                    }
                                }
                            }
                            Ok(None) => {
                                state.tasks[idx].status = if state.policy.mock {
                                    DagTaskStatus::Accepted
                                } else {
                                    DagTaskStatus::Reviewed
                                };
                            }
                            Err(err) => {
                                state.tasks[idx].error = Some(err);
                                state.tasks[idx].status = DagTaskStatus::Blocked;
                            }
                        }
                    } else {
                        state.tasks[idx].status =
                            if state.policy.mock || state.tasks[idx].spec.deterministic_only {
                                DagTaskStatus::Accepted
                            } else {
                                DagTaskStatus::Verified
                            };
                    }
                }
                Err(err) => {
                    let can_rework = state.tasks[idx].attempts <= state.tasks[idx].spec.max_retries
                        && !matches!(
                            err.kind,
                            ErrorKind::AuthRequired
                                | ErrorKind::QuotaExhausted
                                | ErrorKind::PolicyDenied
                        );
                    state.tasks[idx].error = Some(err);
                    state.tasks[idx].status = if can_rework {
                        DagTaskStatus::Rework
                    } else {
                        DagTaskStatus::Blocked
                    };
                }
            }
        }
        if state.all_accepted() {
            state.accepted_by = Some("deterministic mock/local DAG gate".into());
        }
        save_dag(dir, state)?;
        sync_dag_escalation(dir, state)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("crewweave-dag-{tag}-{}", store::unique_id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn rejects_cyclic_oversized_and_invalid_graphs() {
        let dir = temp_dir("invalid");
        let p = project::inspect(&dir, "Software task", vec![]);
        let t = team::propose(&p, None, 6);
        let base = DagTaskSpec {
            id: "a".into(),
            goal: "g".into(),
            role_id: t.roles[0].id.clone(),
            role: t.roles[0].responsibility,
            depends_on: vec!["b".into()],
            required_capabilities: vec![],
            permission: Permission::ReadOnly,
            expected_outputs: vec!["a.md".into()],
            acceptance_criteria: vec!["ok".into()],
            verifier_ids: vec![],
            deterministic_only: false,
            dependency_gate: DependencyGate::Verified,
            risk: "low".into(),
            timeout_seconds: 30,
            max_retries: 0,
            budget_calls: 1,
        };
        let mut b = base.clone();
        b.id = "b".into();
        b.depends_on = vec!["a".into()];
        let cyclic = TaskGraph {
            schema_version: SCHEMA_VERSION,
            goal: "cycle".into(),
            tasks: vec![base, b],
        };
        assert!(validate_graph(&cyclic, &t, 6).is_err());

        // Oversized (> 16 tasks)
        let many: Vec<DagTaskSpec> = (0..17)
            .map(|i| DagTaskSpec {
                id: format!("t{i}"),
                goal: "g".into(),
                role_id: t.roles[0].id.clone(),
                role: t.roles[0].responsibility,
                depends_on: vec![],
                required_capabilities: vec![],
                permission: Permission::ReadOnly,
                expected_outputs: vec![],
                acceptance_criteria: vec![],
                verifier_ids: vec![],
                deterministic_only: true,
                dependency_gate: DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 10,
                max_retries: 0,
                budget_calls: 0,
            })
            .collect();
        let big = TaskGraph {
            schema_version: SCHEMA_VERSION,
            goal: "big".into(),
            tasks: many,
        };
        assert!(validate_graph(&big, &t, 6).is_err());

        // Role mismatch rejected.
        let mut mismatch = TaskGraph {
            schema_version: SCHEMA_VERSION,
            goal: "mismatch".into(),
            tasks: vec![DagTaskSpec {
                id: "t1".into(),
                goal: "g".into(),
                role_id: "developer".into(),
                role: Role::Reviewer,
                depends_on: vec![],
                required_capabilities: vec!["code_generation".into()],
                permission: Permission::ReadOnly,
                expected_outputs: vec!["t1.md".into()],
                acceptance_criteria: vec!["ok".into()],
                verifier_ids: vec!["nonempty".into()],
                deterministic_only: false,
                dependency_gate: DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 30,
                max_retries: 0,
                budget_calls: 1,
            }],
        };
        assert!(validate_graph(&mismatch, &t, 6).is_err());

        // Unknown verifier rejected.
        mismatch.tasks[0].role = Role::Specialist;
        mismatch.tasks[0].verifier_ids = vec!["arbitrary_shell".into()];
        assert!(validate_graph(&mismatch, &t, 6).is_err());

        // Permission escalation rejected.
        mismatch.tasks[0].verifier_ids = vec!["nonempty".into()];
        mismatch.tasks[0].permission = Permission::WorkspaceWrite;
        assert!(validate_graph(&mismatch, &t, 6).is_err());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn adaptive_planner_creates_distinct_topologies_and_bounded_replan_works() {
        let sw_dir = temp_dir("topo-sw");
        std::fs::write(sw_dir.join("Cargo.toml"), "[package]\nname=\"demo\"\n").unwrap();
        let p_sw = project::inspect(&sw_dir, "Implement feature and unit tests", vec![]);
        let t_sw = team::propose(&p_sw, None, 5);
        let g_sw = plan_for_project(&p_sw, &t_sw, &p_sw.goal, 5);
        validate_graph(&g_sw, &t_sw, 5).unwrap();
        assert_eq!(g_sw.tasks.len(), 5);
        assert!(g_sw.tasks.iter().any(|t| t.id == "join_verify"));

        let ct_dir = temp_dir("topo-ct");
        let p_ct = project::inspect(&ct_dir, "Draft a story chapter and verify facts", vec![]);
        let t_ct = team::propose(&p_ct, None, 5);
        let g_ct = plan_for_project(&p_ct, &t_ct, &p_ct.goal, 5);
        validate_graph(&g_ct, &t_ct, 5).unwrap();
        assert_eq!(g_ct.tasks.len(), 4);
        assert!(g_ct.tasks.iter().any(|t| t.id == "fact_check"));

        let rs_dir = temp_dir("topo-rs");
        let p_rs = project::inspect(&rs_dir, "Research local caching trade-offs", vec![]);
        let t_rs = team::propose(&p_rs, None, 5);
        let g_rs = plan_for_project(&p_rs, &t_rs, &p_rs.goal, 5);
        validate_graph(&g_rs, &t_rs, 5).unwrap();
        assert_eq!(g_rs.tasks.len(), 4);
        assert!(g_rs.tasks.iter().any(|t| t.id == "synthesize"));

        // Bounded replan test: add 1 task within remaining budget, reject overflow.
        let layout = Layout::open(&sw_dir).unwrap();
        let registry = Registry::new(&[], &layout.project).unwrap();
        let pol = Policy {
            mock: true,
            approved_providers: vec![],
            native_review: false,
            allow_manual: false,
            max_calls: 5,
            timeout_seconds: 30,
            campaign_id: "default".into(),
            require_independent_reviewer: false,
        };
        let inv = Inventory {
            schema_version: SCHEMA_VERSION,
            scanned_at: 0,
            providers: vec![],
        };
        let state = create_dag_run(&registry, &layout, &p_sw, &p_sw.goal, pol, &inv, 2).unwrap();
        let extra = DagTaskSpec {
            id: "followup".into(),
            goal: "Follow-up".into(),
            role_id: "developer".into(),
            role: Role::Specialist,
            depends_on: vec!["review".into()],
            required_capabilities: vec!["code_generation".into()],
            permission: Permission::ReadOnly,
            expected_outputs: vec!["followup.md".into()],
            acceptance_criteria: vec!["ok".into()],
            verifier_ids: vec!["nonempty".into()],
            deterministic_only: false,
            dependency_gate: DependencyGate::Verified,
            risk: "low".into(),
            timeout_seconds: 30,
            max_retries: 0,
            budget_calls: 1,
        };
        let replanned = replan_dag_run(&layout, &state.id, vec![extra.clone()], &t_sw).unwrap();
        assert_eq!(replanned.tasks.len(), 6);
        let mut too_much = extra;
        too_much.id = "followup2".into();
        assert!(replan_dag_run(&layout, &state.id, vec![too_much], &t_sw).is_err());

        let _ = std::fs::remove_dir_all(sw_dir);
        let _ = std::fs::remove_dir_all(ct_dir);
        let _ = std::fs::remove_dir_all(rs_dir);
    }

    #[test]
    fn executes_parallel_branches_join_and_idempotent_resume() {
        let dir = temp_dir("exec");
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname=\"demo\"\n").unwrap();
        let layout = Layout::open(&dir).unwrap();
        let registry = Registry::new(&[], &layout.project).unwrap();
        let p = project::inspect(&dir, "Implement feature and unit tests", vec![]);
        let policy = Policy {
            mock: true,
            approved_providers: vec![],
            native_review: false,
            allow_manual: false,
            max_calls: 5,
            timeout_seconds: 30,
            campaign_id: "default".into(),
            require_independent_reviewer: false,
        };
        let inv = Inventory {
            schema_version: SCHEMA_VERSION,
            scanned_at: 0,
            providers: vec![],
        };
        let state = create_dag_run(&registry, &layout, &p, &p.goal, policy, &inv, 2).unwrap();
        assert_eq!(state.tasks.len(), 5);
        assert_eq!(state.calls_used, 4); // join_verify is deterministic (0 calls)
        assert!(state.all_accepted());

        // Resume must not repeat accepted tasks or spend extra calls.
        let resumed = resume_dag_run(&registry, &layout, &state.id, &inv, false, false).unwrap();
        assert_eq!(resumed.calls_used, 4);
        assert!(resumed.all_accepted());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn escalates_to_needs_t3_when_no_live_provider_is_available() {
        let dir = temp_dir("escalate");
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname=\"demo\"\n").unwrap();
        let layout = Layout::open(&dir).unwrap();
        let registry = Registry::new(&[], &layout.project).unwrap();
        let p = project::inspect(&dir, "Implement feature", vec![]);
        let live_policy = Policy {
            mock: false,
            approved_providers: vec!["qoder".into()],
            native_review: true,
            allow_manual: false,
            max_calls: 4,
            timeout_seconds: 30,
            campaign_id: "default".into(),
            require_independent_reviewer: false,
        };
        let t = team::propose(&p, Some(&p.goal), live_policy.max_calls);
        team::save_proposal(&layout, &t).unwrap();
        team::approve(&layout, &t, "test").unwrap();
        let ctx = gateway::context_scope_digest(&p.domain, &p.signals);
        let scope = team::execution_scope_digest(
            &p.goal,
            &t.proposal_digest,
            &live_policy.approved_providers,
            live_policy.native_review,
            live_policy.allow_manual,
            live_policy.timeout_seconds,
            &live_policy.campaign_id,
            live_policy.max_calls,
            &ctx,
        );
        team::approve_execution(
            &layout,
            &scope,
            &t.proposal_digest,
            &live_policy.campaign_id,
            "test",
        )
        .unwrap();
        let inv = Inventory {
            schema_version: SCHEMA_VERSION,
            scanned_at: 0,
            providers: vec![],
        };
        let state = create_dag_run(&registry, &layout, &p, &p.goal, live_policy, &inv, 1).unwrap();
        assert!(state.blocked());
        assert!(layout
            .run_dir(&state.id, false)
            .unwrap()
            .join("NEEDS_T3.md")
            .exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn real_software_staging_cargo_test_review_promote_and_rollback() {
        let root = temp_dir("sw-e2e");
        let proj_dir = root.join("proj");
        std::fs::create_dir_all(proj_dir.join("src")).unwrap();
        std::fs::write(
            proj_dir.join("Cargo.toml"),
            "[package]\nname = \"demo_pkg\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        std::fs::write(
            proj_dir.join("src/lib.rs"),
            "pub fn add(a: i32, b: i32) -> i32 { a + b }\n",
        )
        .unwrap();

        // Compile a fake external adapter that emits a real ArtifactBundle on work and ReviewVerdict on review.
        let adapter_src = root.join("sw_adapter.rs");
        let adapter_exe = root.join(format!("sw_adapter{}", std::env::consts::EXE_SUFFIX));
        let base_sha = store::digest(b"pub fn add(a: i32, b: i32) -> i32 { a + b }\n");
        std::fs::write(
            &adapter_src,
            format!(
                r##"
use std::io::{{self, Read}};
fn main() {{
    match std::env::args().nth(1).as_deref() {{
        Some("--version") => println!("sw 1.0"),
        Some("crewweave-inspect-v1") => println!("{{}}", r#"{{"schema_version":1,"provider":"sw","models":[{{"id":"sw-m1","displayName":"SW M1","inputModalities":["text"]}}]}}"#),
        Some("crewweave-execute-v1") => {{
            let mut input = String::new();
            io::stdin().read_to_string(&mut input).unwrap();
            let resp = if input.contains("\"task_id\":\"implement\"") {{
                r#"{{"schema_version":1,"run_id":"r","task_id":"implement","changes":[{{"path":"src/lib.rs","op":"modify","base_sha256":"{base_sha}","content":"pub fn add(a: i32, b: i32) -> i32 {{ a + b }}\n#[cfg(test)]\nmod tests {{ #[test] fn ok() {{ assert_eq!(super::add(2, 3), 5); }} }}\n"}}]}}"#.to_owned()
            }} else {{
                let marker = "Prior implement (sha256=";
                let sha = input.split(marker).nth(1).and_then(|s| s.split(',').next()).unwrap_or("");
                format!(r#"{{{{"schema_version":1,"verdict":"pass","artifact_digest":"{{sha}}","summary":"Tests passed","findings":[]}}}}"#)
            }};
            let escaped = resp.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
            println!("{{{{\"schema_version\":1,\"provider\":\"sw\",\"model\":\"sw-m1\",\"response\":\"{{escaped}}\",\"session_id\":null,\"elapsed_ms\":1,\"input_tokens\":10,\"output_tokens\":10}}}}");
        }}
        _ => std::process::exit(2),
    }}
}}
"##
            ),
        )
        .unwrap();
        let compiled = std::process::Command::new("rustc")
            .arg(&adapter_src)
            .arg("-o")
            .arg(&adapter_exe)
            .output()
            .unwrap();
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );

        let layout = Layout::open(&proj_dir).unwrap();
        let registry = Registry::new(&[("sw".into(), adapter_exe)], &layout.project).unwrap();
        let p = project::inspect(&layout.project, "Add unit test for add", vec![]);
        let inv = discovery::scan(&registry, &layout.project, &["sw".into()], &[], &[]);
        let pol = Policy {
            mock: false,
            approved_providers: vec!["sw".into()],
            native_review: true,
            allow_manual: true,
            max_calls: 4,
            timeout_seconds: 60,
            campaign_id: "default".into(),
            require_independent_reviewer: false,
        };
        let t = team::propose(&p, Some(&p.goal), pol.max_calls);
        team::save_proposal(&layout, &t).unwrap();
        team::approve(&layout, &t, "human").unwrap();
        let ctx = gateway::context_scope_digest(&p.domain, &p.signals);
        let scope = team::execution_scope_digest(
            &p.goal,
            &t.proposal_digest,
            &pol.approved_providers,
            pol.native_review,
            pol.allow_manual,
            pol.timeout_seconds,
            &pol.campaign_id,
            pol.max_calls,
            &ctx,
        );
        team::approve_execution(
            &layout,
            &scope,
            &t.proposal_digest,
            &pol.campaign_id,
            "human",
        )
        .unwrap();

        let graph = TaskGraph {
            schema_version: SCHEMA_VERSION,
            goal: p.goal.clone(),
            tasks: vec![
                DagTaskSpec {
                    id: "implement".into(),
                    goal: "Add test to src/lib.rs".into(),
                    role_id: "developer".into(),
                    role: Role::Specialist,
                    depends_on: vec![],
                    required_capabilities: vec!["code_generation".into()],
                    permission: Permission::ReadOnly,
                    expected_outputs: vec!["src/lib.rs".into()],
                    acceptance_criteria: vec!["cargo test passes".into()],
                    verifier_ids: vec!["artifact_schema".into(), "cargo_test".into()],
                    deterministic_only: false,
                    dependency_gate: DependencyGate::Verified,
                    risk: "low".into(),
                    timeout_seconds: 60,
                    max_retries: 0,
                    budget_calls: 1,
                },
                DagTaskSpec {
                    id: "review".into(),
                    goal: "Review src/lib.rs".into(),
                    role_id: "code_reviewer".into(),
                    role: Role::Reviewer,
                    depends_on: vec!["implement".into()],
                    required_capabilities: vec!["review".into()],
                    permission: Permission::ReadOnly,
                    expected_outputs: vec!["review.md".into()],
                    acceptance_criteria: vec!["PASS verdict".into()],
                    verifier_ids: vec!["nonempty".into()],
                    deterministic_only: false,
                    dependency_gate: DependencyGate::Verified,
                    risk: "low".into(),
                    timeout_seconds: 60,
                    max_retries: 0,
                    budget_calls: 1,
                },
            ],
        };

        let state =
            create_dag_run_with_graph(&registry, &layout, &p, &p.goal, pol, &inv, 1, Some(graph))
                .unwrap();
        assert!(!state.blocked(), "state blocked: {:?}", state.tasks);
        assert_eq!(state.tasks[0].status, DagTaskStatus::Verified);
        assert!(state.tasks[0].verifier_results.iter().all(|v| v.passed));
        assert_eq!(state.tasks[1].status, DagTaskStatus::Reviewed);
        assert_eq!(
            state.tasks[1].review_verdict.as_ref().unwrap().verdict,
            ReviewOutcome::Pass
        );

        // Active project still untouched before promote.
        assert!(!std::fs::read_to_string(proj_dir.join("src/lib.rs"))
            .unwrap()
            .contains("mod tests"));

        accept_dag_run(&layout, &state.id, "human").unwrap();
        let manifest = workspace::verify_manifest(&layout, &state.id).unwrap();
        workspace::approve_promotion(&layout, &state.id, &manifest.bundle_sha256, "human").unwrap();
        workspace::promote(&layout, &state.id, &manifest.bundle_sha256).unwrap();
        assert!(std::fs::read_to_string(proj_dir.join("src/lib.rs"))
            .unwrap()
            .contains("mod tests"));

        workspace::rollback(&layout, &state.id).unwrap();
        assert!(!std::fs::read_to_string(proj_dir.join("src/lib.rs"))
            .unwrap()
            .contains("mod tests"));
        let _ = std::fs::remove_dir_all(root);
    }
}
