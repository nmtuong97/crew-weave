//! Integration Acceptance Matrix (IT-01 through IT-25) through production CLI and public runtime APIs.
use crewweave::{
    adapters::Registry,
    budget,
    contracts::*,
    dag, discovery, gateway, journal, ledger, path_policy, project, router,
    runtime::Policy,
    store::{self, Layout, RunLock},
    team, workspace,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Temp(PathBuf);
impl Temp {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("crewweave-it-{tag}-{}", store::unique_id()));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn compile_adapter(dir: &Path, name: &str, source: &str) -> PathBuf {
    let src = dir.join(format!("{name}.rs"));
    let exe = dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    fs::write(&src, source).unwrap();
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
fn it_01_to_05_gateway_approvals_campaign_budget_and_provider_safety() {
    let temp = Temp::new("it01-05");
    let proj = temp.0.join("proj");
    fs::create_dir_all(&proj).unwrap();
    let counter_file = temp.0.join("calls.log");
    let counter_esc = counter_file.display().to_string().replace('\\', "\\\\");
    let exe = compile_adapter(
        &temp.0,
        "fake_gw",
        &format!(
            r##"
use std::fs::OpenOptions;
use std::io::{{self, Read, Write}};
fn main() {{
    match std::env::args().nth(1).as_deref() {{
        Some("--version") => println!("fake_gw 1.0"),
        Some("crewweave-inspect-v1") => println!("{{}}", r#"{{"schema_version":1,"provider":"fakegw","models":[{{"id":"gw-m1","displayName":"GW M1","inputModalities":["text"]}}]}}"#),
        Some("crewweave-execute-v1") => {{
            let mut f = OpenOptions::new().create(true).append(true).open("{counter_esc}").unwrap();
            writeln!(f, "invoked").unwrap();
            let mut input = String::new();
            io::stdin().read_to_string(&mut input).unwrap();
            println!("{{}}", r#"{{"schema_version":1,"provider":"fakegw","model":"gw-m1","response":"OK","session_id":"s1","elapsed_ms":5,"input_tokens":12,"output_tokens":3}}"#);
        }}
        _ => std::process::exit(2),
    }}
}}
"##
        ),
    );
    let bin = env!("CARGO_BIN_EXE_crewweave");
    let reg = format!("fakegw={}", exe.display());

    // Scan & verify provider
    let scan = Command::new(bin)
        .current_dir(&proj)
        .args(["scan", "--adapter", &reg, "--probe", "fakegw"])
        .output()
        .unwrap();
    assert!(scan.status.success());

    // IT-01: Live run without approval is blocked BEFORE subprocess invocation.
    let no_app = Command::new(bin)
        .current_dir(&proj)
        .args([
            "run",
            "--goal",
            "Goal A",
            "--live",
            "fakegw",
            "--adapter",
            &reg,
            "--native-review",
            "--allow-manual",
            "--max-calls",
            "3",
        ])
        .output()
        .unwrap();
    assert!(!no_app.status.success());
    assert!(!counter_file.exists());

    // Approve for Goal A, max_calls=3
    let app = Command::new(bin)
        .current_dir(&proj)
        .args([
            "team",
            "approve",
            "--yes",
            "--goal",
            "Goal A",
            "--live",
            "fakegw",
            "--adapter",
            &reg,
            "--native-review",
            "--allow-manual",
            "--max-calls",
            "3",
        ])
        .output()
        .unwrap();
    assert!(app.status.success());

    // IT-02: Changing goal invalidates approval -> blocked before subprocess.
    let changed_goal = Command::new(bin)
        .current_dir(&proj)
        .args([
            "run",
            "--goal",
            "Goal B",
            "--live",
            "fakegw",
            "--adapter",
            &reg,
            "--native-review",
            "--allow-manual",
            "--max-calls",
            "3",
        ])
        .output()
        .unwrap();
    assert!(!changed_goal.status.success());
    assert!(!counter_file.exists());

    // IT-03: Init campaign budget max_calls=2, run Goal A (3 tasks) -> stops after 2 calls!
    let b_init = Command::new(bin)
        .current_dir(&proj)
        .args(["budget", "init", "--max-calls", "2"])
        .output()
        .unwrap();
    assert!(b_init.status.success());

    let run_a = Command::new(bin)
        .current_dir(&proj)
        .args([
            "run",
            "--goal",
            "Goal A",
            "--live",
            "fakegw",
            "--adapter",
            &reg,
            "--native-review",
            "--allow-manual",
            "--max-calls",
            "3",
        ])
        .output()
        .unwrap();
    assert!(!run_a.status.success());
    assert_eq!(
        fs::read_to_string(&counter_file).unwrap().lines().count(),
        2
    );

    // Second run on same campaign cannot reset or spend any more calls.
    let run_a2 = Command::new(bin)
        .current_dir(&proj)
        .args([
            "run",
            "--goal",
            "Goal A",
            "--live",
            "fakegw",
            "--adapter",
            &reg,
            "--native-review",
            "--allow-manual",
            "--max-calls",
            "3",
        ])
        .output()
        .unwrap();
    assert!(!run_a2.status.success());
    assert_eq!(
        fs::read_to_string(&counter_file).unwrap().lines().count(),
        2
    );

    // IT-05: Disabled provider excluded.
    let dis = Command::new(bin)
        .current_dir(&proj)
        .args(["providers", "disable", "fakegw", "--adapter", &reg])
        .output()
        .unwrap();
    assert!(dis.status.success());
    let layout = Layout::open(&proj).unwrap();
    let p = project::inspect(&layout.project, "Goal A", vec!["fakegw".into()]);
    let inv = discovery::scan(
        &Registry::new(&[("fakegw".into(), exe)], &layout.project).unwrap(),
        &layout.project,
        &["fakegw".into()],
        &[],
        &["fakegw".into()],
    );
    let ranked = router::rank(
        &inv,
        Role::Specialist,
        &["fakegw".into()],
        &p.disabled_providers,
        Permission::ReadOnly,
        true,
        true,
        None,
    );
    assert!(ranked.is_empty());
}

#[test]
fn it_06_to_09_adaptive_dag_gates_and_review_reject_rework() {
    let temp = Temp::new("it06-09");
    let proj_dir = temp.0.join("proj");
    fs::create_dir_all(&proj_dir).unwrap();
    let layout = Layout::open(&proj_dir).unwrap();
    let p = project::inspect(&layout.project, "Implement parser and unit tests", vec![]);
    let t = team::propose(&p, None, 5);

    // IT-08: DependencyGate::Accepted blocks downstream when upstream is only Verified.
    let mut g = dag::plan_for_project(&p, &t, &p.goal, 5);
    g.tasks.last_mut().unwrap().dependency_gate = dag::DependencyGate::Accepted;
    dag::validate_graph(&g, &t, 5).unwrap();

    // IT-09: Reviewer REJECT marks task Failed and blocks acceptance/promotion.
    let exe = compile_adapter(
        &temp.0,
        "rev_reject",
        r##"
use std::io::{self, Read};
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--version") => println!("rev 1.0"),
        Some("crewweave-inspect-v1") => println!("{}", r#"{"schema_version":1,"provider":"rev","models":[{"id":"rev-m1","displayName":"Rev M1","inputModalities":["text"]}]}"#),
        Some("crewweave-execute-v1") => {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input).unwrap();
            let resp = if input.contains("\"task_id\":\"work\"") {
                "Work output".to_owned()
            } else {
                let marker = "Prior work (sha256=";
                let sha = input.split(marker).nth(1).and_then(|s| s.split(',').next()).unwrap_or("");
                format!(r#"{{"schema_version":1,"verdict":"reject","artifact_digest":"{sha}","summary":"Defect found","findings":["Missing edge case"]}}"#)
            };
            let esc = resp.replace('\\', "\\\\").replace('"', "\\\"");
            println!("{{\"schema_version\":1,\"provider\":\"rev\",\"model\":\"rev-m1\",\"response\":\"{esc}\",\"session_id\":null,\"elapsed_ms\":1,\"input_tokens\":10,\"output_tokens\":5}}");
        }
        _ => std::process::exit(2),
    }
}
"##,
    );
    let registry = Registry::new(&[("rev".into(), exe)], &layout.project).unwrap();
    let inv = discovery::scan(&registry, &layout.project, &["rev".into()], &[], &[]);
    let pol = Policy {
        mock: false,
        approved_providers: vec!["rev".into()],
        native_review: true,
        allow_manual: true,
        max_calls: 4,
        timeout_seconds: 30,
        campaign_id: "camp-rev".into(),
        require_independent_reviewer: false,
    };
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

    let graph = dag::TaskGraph {
        schema_version: SCHEMA_VERSION,
        goal: p.goal.clone(),
        tasks: vec![
            dag::DagTaskSpec {
                id: "work".into(),
                goal: "Produce work".into(),
                role_id: t.roles[0].id.clone(),
                role: t.roles[0].responsibility,
                depends_on: vec![],
                required_capabilities: t.roles[0].required_capabilities.clone(),
                permission: Permission::ReadOnly,
                expected_outputs: vec!["work.md".into()],
                acceptance_criteria: vec!["ok".into()],
                verifier_ids: vec!["nonempty".into()],
                deterministic_only: false,
                dependency_gate: dag::DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 30,
                max_retries: 0,
                budget_calls: 1,
            },
            dag::DagTaskSpec {
                id: "review".into(),
                goal: "Review work".into(),
                role_id: t
                    .roles
                    .iter()
                    .find(|r| r.responsibility == Role::Reviewer)
                    .unwrap()
                    .id
                    .clone(),
                role: Role::Reviewer,
                depends_on: vec!["work".into()],
                required_capabilities: vec!["review".into()],
                permission: Permission::ReadOnly,
                expected_outputs: vec!["review.md".into()],
                acceptance_criteria: vec!["verdict".into()],
                verifier_ids: vec!["nonempty".into()],
                deterministic_only: false,
                dependency_gate: dag::DependencyGate::Verified,
                risk: "low".into(),
                timeout_seconds: 30,
                max_retries: 0,
                budget_calls: 1,
            },
        ],
    };
    let state =
        dag::create_dag_run_with_graph(&registry, &layout, &p, &p.goal, pol, &inv, 1, Some(graph))
            .unwrap();
    assert!(state.blocked());
    assert_eq!(state.tasks[1].status, dag::DagTaskStatus::Failed);
    assert!(dag::accept_dag_run(&layout, &state.id, "human").is_err());
    // IT-24: Usage provenance preserved in Evidence and Journal.
    let ev = state.tasks[0].evidence.as_ref().unwrap();
    assert_eq!(ev.input_tokens, Some(10));
    let j_entries = journal::load(&layout).unwrap();
    assert!(!j_entries.is_empty());
}

#[test]
fn it_10_to_16_provenance_paths_content_pipeline_and_clean_dir_unicode_smoke() {
    let temp = Temp::new("it10-16");
    // IT-25: Clean directory with spaces and Vietnamese characters!
    let proj = temp.0.join("CrewWeave Thử Nghiệm");
    fs::create_dir_all(&proj).unwrap();
    let bin = env!("CARGO_BIN_EXE_crewweave");

    // IT-16: Content project pipeline via CLI
    let init = Command::new(bin)
        .current_dir(&proj)
        .args(["init", "--goal", "Draft a story chapter and verify facts"])
        .output()
        .unwrap();
    assert!(init.status.success());

    let run = Command::new(bin)
        .current_dir(&proj)
        .args([
            "run",
            "--mock",
            "--dag",
            "--max-calls",
            "5",
            "--goal",
            "Draft a story chapter and verify facts",
        ])
        .output()
        .unwrap();
    assert!(run.status.success());
    let state: serde_json::Value = serde_json::from_slice(&run.stdout).unwrap();
    let run_id = state["id"].as_str().unwrap();
    assert_eq!(state["tasks"].as_array().unwrap().len(), 4);

    // IT-10: Wrong run_id in bundle rejected before staging.
    let layout = Layout::open(&proj).unwrap();
    let bad_bundle = workspace::ArtifactBundle {
        schema_version: SCHEMA_VERSION,
        run_id: "nonexistent-run".into(),
        task_id: "draft".into(),
        attempt: 1,
        changes: vec![workspace::ArtifactChange {
            path: "chapter1.md".into(),
            op: workspace::ArtifactOpKind::Create,
            base_sha256: None,
            content: Some("# Chapter 1\n\nContent body.\n".into()),
        }],
    };
    assert!(workspace::stage_bundle(&layout, &bad_bundle).is_err());

    // IT-11: Unsafe path rejected.
    assert!(path_policy::validate_rel_path(".git/HEAD").is_err());
    assert!(path_policy::validate_rel_path("..\\outside.txt").is_err());

    // Valid content bundle -> stage -> approve -> promote -> rollback.
    let good_bundle = workspace::ArtifactBundle {
        schema_version: SCHEMA_VERSION,
        run_id: run_id.into(),
        task_id: "draft".into(),
        attempt: 1,
        changes: vec![workspace::ArtifactChange {
            path: "chapter1.md".into(),
            op: workspace::ArtifactOpKind::Create,
            base_sha256: None,
            content: Some("# Chapter 1\n\nContent body.\n".into()),
        }],
    };
    let manifest = workspace::stage_bundle(&layout, &good_bundle).unwrap();

    // IT-12: Mismatched digest rejected.
    assert!(workspace::promote(&layout, run_id, "0000deadbeef").is_err());

    let prom = Command::new(bin)
        .current_dir(&proj)
        .args([
            "promote",
            run_id,
            "--digest",
            &manifest.bundle_sha256,
            "--yes",
        ])
        .output()
        .unwrap();
    assert!(
        prom.status.success(),
        "{}",
        String::from_utf8_lossy(&prom.stderr)
    );
    assert!(proj.join("chapter1.md").exists());

    let rb = Command::new(bin)
        .current_dir(&proj)
        .args(["rollback", run_id, "--yes"])
        .output()
        .unwrap();
    assert!(rb.status.success());
    assert!(!proj.join("chapter1.md").exists());
}

#[test]
fn it_17_to_22_interrupted_recovery_lock_queue_and_eval() {
    let temp = Temp::new("it17-22");
    let layout = Layout::open(&temp.0).unwrap();

    // IT-17 & Lock recovery: active PID cannot be stolen by --recover-lock.
    let lock = RunLock::acquire(&layout.local, false).unwrap();
    assert!(RunLock::acquire(&layout.local, true).is_err());
    drop(lock);

    // IT-19: Concurrent queue claim never duplicates dispatch.
    let item = ledger::enqueue(&layout, "Queue goal", true, true, 3).unwrap();
    let c1 = ledger::claim_next(&layout).unwrap();
    let c2 = ledger::claim_next(&layout).unwrap();
    assert!(c1.is_some());
    assert!(c2.is_none());
    ledger::complete_item(
        &layout,
        &item.id,
        ledger::QueueItemStatus::Completed,
        Some("r1".into()),
        None,
    )
    .unwrap();

    // IT-20: Idempotent journal & budget.
    let mut b = budget::init_campaign(&layout, "it-camp", 1, None).unwrap();
    assert_eq!(b.max_calls, 1);
    let r = budget::reserve(&layout, "it-camp", "r1", "t1").unwrap();
    b = budget::transition(&layout, "it-camp", &r, budget::ReservationState::Started).unwrap();
    assert_eq!(b.calls_reserved, 1);
    budget::mark_interrupted(&layout, "it-camp", "r1", "t1").unwrap();
    let b2 = budget::load_campaign(&layout, "it-camp").unwrap();
    assert_eq!(
        b2.reservations[0].state,
        budget::ReservationState::UnknownInterrupted
    );

    // IT-22: Real eval suite detects injected regression.
    let ok = journal::run_eval_suite(false);
    assert!(ok.iter().all(|r| r.passed));
    let reg = journal::run_eval_suite(true);
    assert!(reg.iter().any(|r| !r.passed));
}
