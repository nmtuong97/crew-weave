//! Unified execution gateway for all inference calls.
use crate::adapters::{self, Registry};
use crate::budget::{self, ReservationState};
use crate::contracts::*;
use crate::discovery;
use crate::ledger;
use crate::router::{self, Candidate};
use crate::runtime::Policy;
use crate::store::{self, Layout};
use crate::team::{self, TeamProposal};
use std::path::PathBuf;

pub struct GatewayRequest<'a> {
    pub registry: &'a Registry,
    pub layout: &'a Layout,
    pub run_id: &'a str,
    pub task_id: &'a str,
    pub attempt: u32,
    pub role: Role,
    pub required_capabilities: &'a [String],
    pub goal: &'a str,
    pub context_scope_digest: &'a str,
    pub team: &'a TeamProposal,
    pub policy: &'a Policy,
    pub inventory: &'a Inventory,
    pub disabled_providers: &'a [String],
    pub candidate: &'a Candidate,
    pub prompt: String,
    pub timeout_seconds: u64,
}

struct IsolatedTaskWorkspace(PathBuf);

impl IsolatedTaskWorkspace {
    fn create(run_id: &str, task_id: &str) -> AgentOutcome<Self> {
        let dir = std::env::temp_dir().join(format!(
            "crewweave-task-{}-{}-{}",
            run_id,
            task_id,
            store::unique_id()
        ));
        std::fs::create_dir(&dir).map_err(|_| {
            AgentError::new(
                ErrorKind::PolicyDenied,
                "cannot prepare isolated per-task workspace",
            )
        })?;
        Ok(Self(dir))
    }
}

impl Drop for IsolatedTaskWorkspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn context_scope_digest(domain: &str, signals: &[String]) -> String {
    let payload = serde_json::json!({
        "domain": domain,
        "signals": signals,
    });
    let bytes = serde_json::to_vec(&payload).unwrap_or_default();
    store::digest(&bytes)
}

pub fn execute_inference(req: GatewayRequest<'_>) -> AgentOutcome<AgentResult> {
    // 1. Validate execution request.
    if req.run_id.trim().is_empty()
        || req.task_id.trim().is_empty()
        || !adapters::valid_model_id(&req.candidate.model)
        || req.timeout_seconds == 0
        || req.timeout_seconds > 3600
        || req.prompt.trim().is_empty()
        || req.prompt.len() > 512 * 1024
    {
        return Err(AgentError::new(
            ErrorKind::InvalidOutput,
            "invalid gateway execution request",
        ));
    }
    if let Some(effort) = req.candidate.effort.as_deref() {
        if !["low", "medium", "high", "xhigh", "max", "minimal", "none"].contains(&effort) {
            return Err(AgentError::new(
                ErrorKind::InvalidOutput,
                "invalid reasoning effort",
            ));
        }
    }

    // 2. Validate owner authorization (live mode requires explicit team + execution approval).
    if !req.policy.mock {
        if !team::is_approved(req.layout, req.team) {
            return Err(AgentError::new(
                ErrorKind::PolicyDenied,
                "live execution blocked: team proposal is not approved",
            ));
        }
        let scope_digest = team::execution_scope_digest(
            req.goal,
            &req.team.proposal_digest,
            &req.policy.approved_providers,
            req.policy.native_review,
            req.policy.allow_manual,
            req.policy.timeout_seconds,
            &req.policy.campaign_id,
            req.policy.max_calls,
            req.context_scope_digest,
        );
        if !team::is_execution_approved(
            req.layout,
            &scope_digest,
            &req.team.proposal_digest,
            &req.policy.campaign_id,
        ) {
            return Err(AgentError::new(
                ErrorKind::PolicyDenied,
                "live execution blocked: execution scope approval missing or stale",
            ));
        }
    }

    // 3. Validate approved team and policy.
    team::validate(req.team)
        .map_err(|e| AgentError::new(ErrorKind::PolicyDenied, e.to_string()))?;
    req.policy
        .validate_registry(req.registry)
        .map_err(|e| AgentError::new(ErrorKind::PolicyDenied, e.to_string()))?;

    // 4-6. Validate provider/model eligibility, capability/permission, and executable fingerprint.
    let (adapter_exe, is_mock) = if req.policy.mock {
        if req.candidate.provider != "mock" {
            return Err(AgentError::new(
                ErrorKind::PolicyDenied,
                "mock policy cannot invoke non-mock provider",
            ));
        }
        (
            Executable {
                path: PathBuf::new(),
                bytes: 0,
                modified_ns: 0,
            },
            true,
        )
    } else {
        if !req
            .policy
            .approved_providers
            .contains(&req.candidate.provider)
            || req.disabled_providers.contains(&req.candidate.provider)
        {
            return Err(AgentError::new(
                ErrorKind::PolicyDenied,
                "provider not approved or is disabled",
            ));
        }
        let adapter = req.registry.by_id(&req.candidate.provider).ok_or_else(|| {
            AgentError::new(ErrorKind::Unsupported, "adapter no longer registered")
        })?;
        if adapter.human_handoff_only() {
            return Err(AgentError::new(
                ErrorKind::PolicyDenied,
                "human-handoff-only adapter cannot be invoked automatically",
            ));
        }
        let provider = req
            .inventory
            .providers
            .iter()
            .find(|p| p.id == req.candidate.provider)
            .ok_or_else(|| AgentError::new(ErrorKind::Unavailable, "provider disappeared"))?;
        let fresh = provider
            .verified_at
            .is_some_and(|t| discovery::now().saturating_sub(t) <= router::MAX_CATALOG_AGE);
        if provider.status != DiscoveryStatus::Verified || !fresh {
            return Err(AgentError::new(
                ErrorKind::PolicyDenied,
                "provider catalog unverified or stale; re-scan",
            ));
        }
        let model = provider
            .models
            .iter()
            .find(|m| m.id == req.candidate.model)
            .ok_or_else(|| {
                AgentError::new(ErrorKind::PolicyDenied, "model not in verified catalog")
            })?;
        if model.quota_remaining == Some(0)
            || (!model.input_modalities.is_empty()
                && !model.input_modalities.iter().any(|m| m == "text"))
        {
            return Err(AgentError::new(
                ErrorKind::QuotaExhausted,
                "model quota exhausted or incompatible modality",
            ));
        }
        if !adapter.permissions().contains(&req.candidate.permission)
            || (adapter.manual_by_default() && !req.policy.allow_manual)
            || (req.candidate.permission == Permission::ProviderNativeReview
                && !req.policy.native_review)
        {
            return Err(AgentError::new(
                ErrorKind::PolicyDenied,
                "permission or manual policy denied",
            ));
        }
        for cap in req.required_capabilities {
            if cap.trim().is_empty() {
                return Err(AgentError::new(
                    ErrorKind::PolicyDenied,
                    "empty required capability",
                ));
            }
        }
        if !discovery::unchanged(&provider.executable)
            || !discovery::launchable(&provider.executable)
        {
            return Err(AgentError::new(
                ErrorKind::PolicyDenied,
                "provider executable fingerprint changed or not launchable; re-scan",
            ));
        }
        (provider.executable.clone(), false)
    };

    // 7. Reserve campaign budget atomically before launching subprocess.
    let reservation_id = if !is_mock {
        budget::ensure_campaign(
            req.layout,
            &req.policy.campaign_id,
            req.policy.max_calls,
            None,
        )
        .map_err(|e| AgentError::new(ErrorKind::PolicyDenied, e.to_string()))?;
        let res_id = budget::reserve(
            req.layout,
            &req.policy.campaign_id,
            req.run_id,
            &format!("{}:{}", req.task_id, req.attempt),
        )
        .map_err(|e| AgentError::new(ErrorKind::QuotaExhausted, e.to_string()))?;
        Some(res_id)
    } else {
        None
    };

    // 8. Persist execution intent.
    let intent_id = format!("intent-{}-{}-{}", req.run_id, req.task_id, req.attempt);
    let _ = ledger::append_event_idempotent(
        req.layout,
        req.run_id,
        &intent_id,
        "process_start",
        &format!(
            "task={} attempt={} provider={} model={}",
            req.task_id, req.attempt, req.candidate.provider, req.candidate.model
        ),
    );

    if let Some(res_id) = &reservation_id {
        if let Err(e) = budget::transition(
            req.layout,
            &req.policy.campaign_id,
            res_id,
            ReservationState::Started,
        ) {
            return Err(AgentError::new(ErrorKind::Failed, e.to_string()));
        }
    }

    // 9. Invoke adapter inside an isolated per-task workspace (never authoritative run_dir).
    let task_ws = IsolatedTaskWorkspace::create(req.run_id, req.task_id)?;
    let agent_request = AgentRequest {
        schema_version: SCHEMA_VERSION,
        run_id: req.run_id.to_owned(),
        task_id: req.task_id.to_owned(),
        role: req.role,
        workspace: task_ws.0.clone(),
        prompt: req.prompt,
        model: req.candidate.model.clone(),
        effort: req.candidate.effort.clone(),
        permission: req.candidate.permission,
        timeout_seconds: req.timeout_seconds,
    };

    let raw_outcome = if is_mock {
        adapters::Mock.execute(&adapter_exe, &agent_request)
    } else {
        match req.registry.by_id(&req.candidate.provider) {
            Some(adapter) => adapter.execute(&adapter_exe, &agent_request),
            None => Err(AgentError::new(
                ErrorKind::Unsupported,
                "adapter disappeared before invocation",
            )),
        }
    };

    // 10. Normalize and validate result.
    let validated = raw_outcome.and_then(|res| {
        if res.schema_version != SCHEMA_VERSION
            || res.provider != req.candidate.provider
            || res.model != req.candidate.model
            || res.response.trim().is_empty()
            || res.response.len() > 1024 * 1024
        {
            Err(AgentError::new(
                ErrorKind::InvalidOutput,
                "adapter result identity or bounds invalid",
            ))
        } else {
            Ok(res)
        }
    });

    // 11. Persist outcome and reservation transition.
    if let Some(res_id) = &reservation_id {
        let next_state = match &validated {
            Ok(_) => ReservationState::Completed,
            Err(err) if err.kind == ErrorKind::Timeout => ReservationState::UnknownInterrupted,
            Err(_) => ReservationState::Failed,
        };
        let _ = budget::transition(req.layout, &req.policy.campaign_id, res_id, next_state);
    }
    let done_id = format!("done-{}-{}-{}", req.run_id, req.task_id, req.attempt);
    let done_detail = match &validated {
        Ok(res) => format!(
            "task={} attempt={} status=ok bytes={} elapsed_ms={}",
            req.task_id,
            req.attempt,
            res.response.len(),
            res.elapsed_ms
        ),
        Err(err) => format!(
            "task={} attempt={} status=err kind={:?}",
            req.task_id, req.attempt, err.kind
        ),
    };
    let _ = ledger::append_event_idempotent(
        req.layout,
        req.run_id,
        &done_id,
        "process_complete",
        &done_detail,
    );

    validated
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    struct Temp(PathBuf);
    impl Temp {
        fn new(tag: &str) -> Self {
            let p = std::env::temp_dir().join(format!("crewweave-gw-{tag}-{}", store::unique_id()));
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn compile_counter_adapter(dir: &Path, counter_file: &Path) -> PathBuf {
        let src = dir.join("counter_adapter.rs");
        let exe = dir.join(format!("counter_adapter{}", std::env::consts::EXE_SUFFIX));
        let counter_escaped = counter_file.display().to_string().replace('\\', "\\\\");
        fs::write(
            &src,
            format!(
                r##"
use std::fs::OpenOptions;
use std::io::{{self, Read, Write}};
fn main() {{
    match std::env::args().nth(1).as_deref() {{
        Some("--version") => println!("counter 1.0"),
        Some("crewweave-inspect-v1") => println!("{{}}", r#"{{"schema_version":1,"provider":"counter","models":[{{"id":"counter-m1","displayName":"Counter M1","inputModalities":["text"]}}]}}"#),
        Some("crewweave-execute-v1") => {{
            let mut f = OpenOptions::new().create(true).append(true).open("{counter_escaped}").unwrap();
            writeln!(f, "1").unwrap();
            let mut input = String::new();
            io::stdin().read_to_string(&mut input).unwrap();
            println!("{{}}", r#"{{"schema_version":1,"provider":"counter","model":"counter-m1","response":"Counter output","session_id":null,"elapsed_ms":1,"input_tokens":null,"output_tokens":null}}"#);
        }}
        _ => std::process::exit(2),
    }}
}}
"##
            ),
        )
        .unwrap();
        let out = Command::new("rustc")
            .arg(&src)
            .arg("-o")
            .arg(&exe)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        exe
    }

    #[test]
    fn gateway_blocks_unapproved_and_exhausted_campaign_before_subprocess() {
        let temp = Temp::new("cap");
        let proj_dir = temp.0.join("proj");
        fs::create_dir_all(&proj_dir).unwrap();
        let counter_file = temp.0.join("invocations.txt");
        let exe_path = compile_counter_adapter(&temp.0, &counter_file);

        let layout = Layout::open(&proj_dir).unwrap();
        let registry = Registry::new(&[("counter".into(), exe_path)], &layout.project).unwrap();
        let proj = project::inspect(&layout.project, "Test goal", vec![]);
        let inv = discovery::scan(&registry, &layout.project, &["counter".into()], &[], &[]);
        let team = team::propose(&proj, Some("Test goal"), 3);
        let ctx = context_scope_digest(&proj.domain, &proj.signals);
        let policy = Policy {
            mock: false,
            approved_providers: vec!["counter".into()],
            native_review: true,
            allow_manual: true,
            max_calls: 3,
            timeout_seconds: 30,
            campaign_id: "camp-gw".into(),
            require_independent_reviewer: false,
        };
        let cand = Candidate {
            provider: "counter".into(),
            model: "counter-m1".into(),
            effort: None,
            permission: Permission::ProviderNativeReview,
            score: 100,
            rationale: "test".into(),
            manual: true,
        };

        // 1. Unapproved team/execution -> blocked before subprocess!
        let err = execute_inference(GatewayRequest {
            registry: &registry,
            layout: &layout,
            run_id: "run-0",
            task_id: "t1",
            attempt: 1,
            role: Role::Specialist,
            required_capabilities: &[],
            goal: "Test goal",
            context_scope_digest: &ctx,
            team: &team,
            policy: &policy,
            inventory: &inv,
            disabled_providers: &[],
            candidate: &cand,
            prompt: "Hello".into(),
            timeout_seconds: 30,
        })
        .unwrap_err();
        assert_eq!(err.kind, ErrorKind::PolicyDenied);
        assert!(!counter_file.exists());

        // Approve team + execution, init campaign with max_calls=2.
        team::save_proposal(&layout, &team).unwrap();
        team::approve(&layout, &team, "human").unwrap();
        let scope = team::execution_scope_digest(
            "Test goal",
            &team.proposal_digest,
            &policy.approved_providers,
            policy.native_review,
            policy.allow_manual,
            policy.timeout_seconds,
            &policy.campaign_id,
            policy.max_calls,
            &ctx,
        );
        team::approve_execution(
            &layout,
            &scope,
            &team.proposal_digest,
            &policy.campaign_id,
            "human",
        )
        .unwrap();
        budget::init_campaign(&layout, &policy.campaign_id, 2, None).unwrap();

        // Launch 4 concurrent gateway calls against cap=2 -> at most 2 subprocesses invoked!
        std::thread::scope(|s| {
            for i in 0..4 {
                let reg = &registry;
                let lay = &layout;
                let tm = &team;
                let pol = &policy;
                let iv = &inv;
                let cnd = &cand;
                let c = &ctx;
                s.spawn(move || {
                    let run_id = format!("run-{i}");
                    lay.run_dir(&run_id, true).unwrap();
                    let _ = execute_inference(GatewayRequest {
                        registry: reg,
                        layout: lay,
                        run_id: &run_id,
                        task_id: "t1",
                        attempt: 1,
                        role: Role::Specialist,
                        required_capabilities: &[],
                        goal: "Test goal",
                        context_scope_digest: c,
                        team: tm,
                        policy: pol,
                        inventory: iv,
                        disabled_providers: &[],
                        candidate: cnd,
                        prompt: "Hello".into(),
                        timeout_seconds: 30,
                    });
                });
            }
        });
        let count = fs::read_to_string(&counter_file).unwrap().lines().count();
        assert_eq!(count, 2);
    }
}
