use crewweave::{
    adapters::Registry, budget, contracts::*, dag, discovery, gateway, journal, ledger, project,
    router, runtime, store, team, workspace,
};
use serde::Serialize;
use std::path::PathBuf;
use std::process::ExitCode;

const HELP: &str = r#"CrewWeave - local-first AI agent team runtime (technical MVP candidate)

Usage:
  crewweave init --goal "..." [--probe all]
  crewweave scan [--probe codex,qoder,antigravity] [--path id=/absolute/path]
  crewweave doctor
  crewweave models
  crewweave diagnose PROVIDER OUTPUT_FILE
  crewweave recommend [--goal "..."]
  crewweave team show|validate|approve|refresh|design [--goal "..."] [--max-calls N] [--yes]
  crewweave approve-execution --goal "..." --live PROVIDERS [--max-calls N] [--campaign ID] --yes
  crewweave providers list|enable|disable [provider]
  crewweave run --goal "..." [--mock] [--dag] [--plan FILE] [--concurrency N]
  crewweave run --goal "..." --live codex,qoder --max-calls 3 [--dag]
  crewweave status RUN_ID
  crewweave inspect RUN_ID
  crewweave cancel RUN_ID
  crewweave resume RUN_ID [--mock | --live PROVIDERS] [--retry]
  crewweave accept RUN_ID --yes
  crewweave stage RUN_ID --bundle FILE
  crewweave promote RUN_ID --digest SHA256 --yes
  crewweave rollback RUN_ID --yes
  crewweave metrics
  crewweave eval --mock
  crewweave budget init|status [--campaign ID] [--max-calls N]
  crewweave queue add|status|pause|cancel|run [--goal "..."] [--dag] [--mock] [--max-calls N]
  crewweave --help | --version

Common options: --project PATH (default: current directory)
  --adapter ID=/absolute/executable  Explicit external adapter (repeat each invocation).
Probe is explicit consent to execute named installed CLIs for version/model metadata.
Live runs require fresh probes, explicit provider selection, and a bounded call budget.
Use --native-review for Qoder or explicitly approved native-review adapters (not a
strict read-only sandbox). Antigravity is human-handoff-only; --allow-manual cannot
enable automatic execution of it. Diagnose inspects a saved output file without
launching an agent. No provider is called for ordinary mock runs.
Live artifacts are draft reports/patch text; human acceptance is separate.
Resume must repeat the original policy; --recover-lock is only for confirmed stale locks.
"#;

type AppResult<T> = Result<T, Box<dyn std::error::Error>>;

#[derive(Default)]
struct Options {
    positional: Vec<String>,
    project: Option<PathBuf>,
    goal: Option<String>,
    probe: Option<String>,
    custom: Vec<(String, PathBuf)>,
    external: Vec<(String, PathBuf)>,
    live: Option<String>,
    mock: bool,
    native_review: bool,
    allow_manual: bool,
    require_independent_reviewer: bool,
    max_calls: Option<u32>,
    timeout: Option<u64>,
    campaign: Option<String>,
    concurrency: Option<usize>,
    dag: bool,
    bundle: Option<PathBuf>,
    plan: Option<PathBuf>,
    digest: Option<String>,
    retry: bool,
    recover_lock: bool,
    yes: bool,
}

fn parse(args: &[String]) -> AppResult<Options> {
    let mut options = Options::default();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let next = |iter: &mut std::slice::Iter<'_, String>| {
            iter.next()
                .cloned()
                .ok_or_else(|| store::invalid("missing option value"))
        };
        match arg.as_str() {
            "--project" => options.project = Some(PathBuf::from(next(&mut iter)?)),
            "--goal" => options.goal = Some(next(&mut iter)?),
            "--probe" => options.probe = Some(next(&mut iter)?),
            "--live" => options.live = Some(next(&mut iter)?),
            "--adapter" => {
                let value = next(&mut iter)?;
                let (id, path) = value
                    .split_once('=')
                    .ok_or_else(|| store::invalid("expected --adapter id=/absolute/path"))?;
                options.external.push((id.to_owned(), PathBuf::from(path)));
            }
            "--path" => {
                let value = next(&mut iter)?;
                let (id, path) = value
                    .split_once('=')
                    .ok_or_else(|| store::invalid("expected --path id=/absolute/path"))?;
                let path = PathBuf::from(path);
                if !path.is_absolute() {
                    return Err(store::invalid(
                        "custom path must be absolute and use a supported adapter ID",
                    )
                    .into());
                }
                options.custom.push((id.to_owned(), path));
            }
            "--max-calls" => options.max_calls = Some(next(&mut iter)?.parse()?),
            "--timeout" => options.timeout = Some(next(&mut iter)?.parse()?),
            "--campaign" => options.campaign = Some(next(&mut iter)?),
            "--concurrency" => options.concurrency = Some(next(&mut iter)?.parse()?),
            "--bundle" => options.bundle = Some(PathBuf::from(next(&mut iter)?)),
            "--plan" => options.plan = Some(PathBuf::from(next(&mut iter)?)),
            "--digest" => options.digest = Some(next(&mut iter)?),
            "--dag" => options.dag = true,
            "--mock" => options.mock = true,
            "--native-review" => options.native_review = true,
            "--allow-manual" => options.allow_manual = true,
            "--require-independent-reviewer" => options.require_independent_reviewer = true,
            "--retry" => options.retry = true,
            "--recover-lock" => options.recover_lock = true,
            "--yes" => options.yes = true,
            flag if flag.starts_with('-') => {
                return Err(store::invalid("unknown option; run crewweave --help").into())
            }
            _ => options.positional.push(arg.clone()),
        }
    }
    if options.mock && options.live.is_some() {
        return Err(store::invalid("--mock and --live are mutually exclusive").into());
    }
    Ok(options)
}

fn ids(registry: &Registry, value: Option<&str>, allow_all: bool) -> AppResult<Vec<String>> {
    let Some(value) = value else {
        return Ok(vec![]);
    };
    let mut ids: Vec<String> = if value == "all" && allow_all {
        registry
            .entries()
            .iter()
            .map(|adapter| adapter.id().to_owned())
            .collect()
    } else {
        value.split(',').map(str::trim).map(str::to_owned).collect()
    };
    ids.sort();
    ids.dedup();
    if ids.is_empty() || ids.iter().any(|id| registry.by_id(id).is_none()) {
        return Err(store::invalid("unknown or unsupported provider ID").into());
    }
    Ok(ids)
}

fn emit<T: Serialize>(value: &T) -> AppResult<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

fn project_config(layout: &store::Layout) -> AppResult<project::Project> {
    if layout.config().exists() {
        let value: project::Project = store::read_json(&layout.config())?;
        if value.schema_version != SCHEMA_VERSION {
            return Err(store::invalid("unsupported project schema").into());
        }
        Ok(value)
    } else {
        Ok(project::inspect(&layout.project, "", vec![]))
    }
}

fn existing_inventory(
    registry: &Registry,
    layout: &store::Layout,
    project: &project::Project,
) -> AppResult<Inventory> {
    if layout.inventory().exists() {
        let mut inventory: Inventory = store::read_json(&layout.inventory())?;
        if inventory.schema_version != SCHEMA_VERSION {
            return Err(store::invalid("unsupported inventory schema; run scan").into());
        }
        inventory.providers.retain(|p| {
            p.status == DiscoveryStatus::AdapterRequired
                || registry.by_id(&p.id).is_some_and(|a| {
                    a.explicit_executable()
                        .is_none_or(|exe| *exe == p.executable)
                })
        });
        refresh_policies(registry, &mut inventory);
        Ok(inventory)
    } else {
        Ok(discovery::scan(
            registry,
            &layout.project,
            &[],
            &[],
            &project.disabled_providers,
        ))
    }
}

fn refresh_policies(registry: &Registry, inventory: &mut Inventory) {
    for provider in &mut inventory.providers {
        if let Some(adapter) = registry.by_id(&provider.id) {
            provider.human_handoff_only = adapter.human_handoff_only();
            provider.manual_by_default = adapter.manual_by_default();
            provider.permissions = adapter.permissions().to_vec();
        }
    }
}

fn scan(
    registry: &Registry,
    layout: &store::Layout,
    project: &project::Project,
    probe: &[String],
    options: &Options,
) -> AppResult<Inventory> {
    let mut inventory = discovery::scan(
        registry,
        &layout.project,
        probe,
        &options.custom,
        &project.disabled_providers,
    );
    // Preserve prior verified metadata for unchanged, unprobed paths. Its
    // original timestamp remains intact; the router rejects stale entries.
    if let Ok(previous) = store::read_json::<Inventory>(&layout.inventory()) {
        if previous.schema_version == SCHEMA_VERSION {
            for provider in &mut inventory.providers {
                if provider.status == DiscoveryStatus::Detected {
                    if let Some(old) = previous.providers.iter().find(|old| {
                        old.id == provider.id
                            && old.executable == provider.executable
                            && old.status == DiscoveryStatus::Verified
                    }) {
                        *provider = old.clone();
                    }
                }
            }
        }
    }
    refresh_policies(registry, &mut inventory);
    store::write_json(&layout.inventory(), &inventory)?;
    Ok(inventory)
}

fn policy(registry: &Registry, options: &Options) -> AppResult<runtime::Policy> {
    let policy = runtime::Policy {
        mock: options.live.is_none(),
        approved_providers: ids(registry, options.live.as_deref(), false)?,
        native_review: options.native_review,
        allow_manual: options.allow_manual,
        max_calls: options.max_calls.unwrap_or(3),
        timeout_seconds: options.timeout.unwrap_or(300),
        campaign_id: options
            .campaign
            .clone()
            .unwrap_or_else(|| "default".to_owned()),
        require_independent_reviewer: options.require_independent_reviewer,
    };
    policy.validate_registry(registry)?;
    Ok(policy)
}

fn live_inventory(
    registry: &Registry,
    layout: &store::Layout,
    project: &project::Project,
    policy: &runtime::Policy,
    options: &Options,
) -> AppResult<Inventory> {
    if policy.mock {
        // Do not call any real CLI, even if it is installed.
        Ok(Inventory {
            schema_version: SCHEMA_VERSION,
            scanned_at: discovery::now(),
            providers: vec![],
        })
    } else {
        // Detect without execution and compare with a previously verified path.
        // A replaced binary or a PATH change requires a new explicit scan/probe.
        let previous = existing_inventory(registry, layout, project)?;
        let detected = discovery::scan(
            registry,
            &layout.project,
            &[],
            &options.custom,
            &project.disabled_providers,
        );
        let eligible: Vec<String> = policy
            .approved_providers
            .iter()
            .filter(|id| {
                detected.providers.iter().any(|candidate| {
                    candidate.id == **id
                        && previous.providers.iter().any(|old| {
                            old.id == candidate.id
                                && old.status == DiscoveryStatus::Verified
                                && old.executable == candidate.executable
                        })
                })
            })
            .cloned()
            .collect();
        let mut inventory = scan(registry, layout, project, &eligible, options)?;
        for provider in &mut inventory.providers {
            if policy.approved_providers.contains(&provider.id) && !eligible.contains(&provider.id)
            {
                provider.status = DiscoveryStatus::Blocked;
                provider.error = Some(AgentError::new(
                    ErrorKind::PolicyDenied,
                    "provider path not previously verified; inspect and run scan --probe PROVIDER",
                ));
            }
        }
        store::write_json(&layout.inventory(), &inventory)?;
        Ok(inventory)
    }
}

fn execute(args: &[String]) -> AppResult<bool> {
    if args.is_empty() || args == ["--help"] || args == ["-h"] {
        println!("{HELP}");
        return Ok(true);
    }
    if args == ["--version"] || args == ["-V"] {
        println!("crewweave {}", env!("CARGO_PKG_VERSION"));
        return Ok(true);
    }
    let options = parse(args)?;
    let positional = options
        .positional
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>();
    // Diagnostics are local and offline; no project layout or provider probe is needed.
    if let ["diagnose", provider, file] = positional.as_slice() {
        let adapter = crewweave::adapters::by_id(provider)
            .ok_or_else(|| store::invalid("no registered built-in diagnostic adapter"))?;
        let bytes = store::read(&PathBuf::from(file))?;
        let diagnostic = adapter.diagnose_response(&bytes)?;
        emit(&diagnostic)?;
        return Ok(diagnostic.error.is_none());
    }
    let root = match &options.project {
        Some(root) => root.clone(),
        None => std::env::current_dir()?,
    };
    let layout = store::Layout::open(&root)?;
    let registry = Registry::new(&options.external, &layout.project)?;
    for (id, _) in &options.custom {
        if !registry
            .by_id(id)
            .is_some_and(|a| a.explicit_executable().is_none())
        {
            return Err(store::invalid("--path is only for registered built-in adapters").into());
        }
    }
    let mut project = project_config(&layout)?;
    match positional.as_slice() {
        ["init"] => {
            let goal = options.goal.as_deref().unwrap_or(&project.goal);
            project = project::inspect(&layout.project, goal, project.disabled_providers.clone());
            store::write_json(&layout.config(), &project)?;
            let inventory = scan(
                &registry,
                &layout,
                &project,
                &ids(&registry, options.probe.as_deref(), true)?,
                &options,
            )?;
            emit(&serde_json::json!({
                "project": project,
                "inventory": inventory,
                "recommendations": router::recommend(&project, &inventory),
                "note": "Review detected paths and use --probe all to discover models. Live execution is never implicitly approved."
            }))?;
        }
        ["scan"] => {
            emit(&scan(
                &registry,
                &layout,
                &project,
                &ids(&registry, options.probe.as_deref(), true)?,
                &options,
            )?)?;
        }
        ["doctor"] | ["providers", "list"] => {
            let inventory = existing_inventory(&registry, &layout, &project)?;
            emit(&serde_json::json!({
                "inventory": inventory,
                "disabled": project.disabled_providers,
                "note": "Verified means model metadata was parsed, not that live execution is certified. Re-probe before live use."
            }))?;
        }
        ["models"] => {
            emit(&existing_inventory(&registry, &layout, &project)?)?;
        }
        ["recommend"] => {
            if let Some(goal) = &options.goal {
                project =
                    project::inspect(&layout.project, goal, project.disabled_providers.clone());
            }
            let inv = existing_inventory(&registry, &layout, &project)?;
            let metrics = journal::summarize(&journal::load(&layout)?);
            let team = team::load_proposal(&layout)
                .unwrap_or_else(|_| team::propose(&project, None, options.max_calls.unwrap_or(3)));
            emit(&router::recommend_for_team(
                &team,
                &inv,
                &project.disabled_providers,
                &metrics,
            ))?;
        }
        ["team", "design"] => {
            if options.live.is_some() && !options.yes {
                return Err(store::invalid("live team design requires explicit --yes").into());
            }
            let goal = options
                .goal
                .clone()
                .filter(|g| !g.trim().is_empty())
                .unwrap_or_else(|| project.goal.clone());
            project = project::inspect(&layout.project, &goal, project.disabled_providers.clone());
            let pol = policy(&registry, &options)?;
            let inv = live_inventory(&registry, &layout, &project, &pol, &options)?;
            let ctx = project::curate_context(&layout.project, &project);
            let designed =
                team::design_with_ai(&registry, &layout, &project, &ctx, &goal, &pol, &inv)?;
            emit(&serde_json::json!({
                "proposal": designed,
                "approved": team::is_approved(&layout, &designed),
                "note": "Review the designed proposal and run `team approve --yes` before live execution.",
            }))?;
        }
        ["team", action @ ("show" | "validate" | "approve" | "refresh")] => {
            let budget = options.max_calls.unwrap_or(3).clamp(1, 12);
            let existing = team::load_proposal(&layout).ok();
            let proposal = match (*action, existing.as_ref()) {
                ("show" | "validate" | "approve", Some(prop)) if options.goal.is_none() => {
                    prop.clone()
                }
                _ => {
                    let goal = options.goal.clone().unwrap_or_else(|| project.goal.clone());
                    project = project::inspect(
                        &layout.project,
                        &goal,
                        project.disabled_providers.clone(),
                    );
                    let proposal = team::propose(&project, Some(&goal), budget);
                    if *action == "refresh" {
                        team::save_proposal(&layout, &proposal)?;
                    }
                    proposal
                }
            };
            if *action == "validate" {
                team::validate(&proposal)?;
            } else if *action == "approve" {
                if !options.yes {
                    return Err(store::invalid("team approve requires explicit --yes").into());
                }
                team::save_proposal(&layout, &proposal)?;
                let approval = team::approve(&layout, &proposal, "explicit local human approval")?;
                let exec_approval = if options.live.is_some() {
                    let pol = policy(&registry, &options)?;
                    let ctx = gateway::context_scope_digest(&project.domain, &project.signals);
                    let scope = team::execution_scope_digest(
                        &proposal.goal,
                        &proposal.proposal_digest,
                        &pol.approved_providers,
                        pol.native_review,
                        pol.allow_manual,
                        pol.timeout_seconds,
                        &pol.campaign_id,
                        pol.max_calls,
                        &ctx,
                    );
                    Some(team::approve_execution(
                        &layout,
                        &scope,
                        &proposal.proposal_digest,
                        &pol.campaign_id,
                        "explicit local human execution approval",
                    )?)
                } else {
                    None
                };
                emit(&serde_json::json!({
                    "proposal": proposal,
                    "approval": approval,
                    "execution_approval": exec_approval,
                }))?;
                return Ok(true);
            }
            emit(&serde_json::json!({
                "proposal": proposal,
                "approved": team::is_approved(&layout, &proposal),
                "diff": team::diff_summary(existing.as_ref(), &proposal),
            }))?;
        }
        ["approve-execution"] => {
            if !options.yes || options.live.is_none() {
                return Err(store::invalid(
                    "approve-execution requires --yes and --live PROVIDERS",
                )
                .into());
            }
            let pol = policy(&registry, &options)?;
            let proposal = team::load_proposal(&layout).map_err(|_| {
                store::invalid("approve-execution requires a saved team proposal first")
            })?;
            if !team::is_approved(&layout, &proposal) {
                return Err(
                    store::invalid("approve-execution requires an approved team proposal").into(),
                );
            }
            let goal = options
                .goal
                .as_deref()
                .filter(|g| !g.trim().is_empty())
                .unwrap_or(&proposal.goal);
            project = project::inspect(&layout.project, goal, project.disabled_providers.clone());
            let ctx = gateway::context_scope_digest(&project.domain, &project.signals);
            let scope = team::execution_scope_digest(
                goal,
                &proposal.proposal_digest,
                &pol.approved_providers,
                pol.native_review,
                pol.allow_manual,
                pol.timeout_seconds,
                &pol.campaign_id,
                pol.max_calls,
                &ctx,
            );
            let exec_approval = team::approve_execution(
                &layout,
                &scope,
                &proposal.proposal_digest,
                &pol.campaign_id,
                "explicit local human execution approval",
            )?;
            emit(&exec_approval)?;
        }
        ["providers", action @ ("enable" | "disable"), provider] => {
            if registry.by_id(provider).is_none() {
                return Err(store::invalid("provider has no registered adapter").into());
            }
            project
                .disabled_providers
                .retain(|item| item.as_str() != *provider);
            if *action == "disable" {
                project.disabled_providers.push((*provider).to_owned());
            }
            store::write_json(&layout.config(), &project)?;
            emit(&project.disabled_providers)?;
        }
        ["run"] => {
            let goal = options
                .goal
                .as_deref()
                .filter(|goal| !goal.trim().is_empty())
                .ok_or_else(|| store::invalid("run requires --goal"))?;
            project = project::inspect(&layout.project, goal, project.disabled_providers.clone());
            let policy = policy(&registry, &options)?;
            let inventory = live_inventory(&registry, &layout, &project, &policy, &options)?;
            if options.dag {
                let explicit_graph = match &options.plan {
                    Some(plan_path) => {
                        let bytes = store::read(plan_path)?;
                        let text = String::from_utf8(bytes)
                            .map_err(|_| store::invalid("plan file is not UTF-8"))?;
                        Some(dag::parse_task_graph(&text, goal)?)
                    }
                    None => None,
                };
                let state = dag::create_dag_run_with_graph(
                    &registry,
                    &layout,
                    &project,
                    goal,
                    policy,
                    &inventory,
                    options.concurrency.unwrap_or(1),
                    explicit_graph,
                )?;
                emit(&state)?;
                return Ok(!state.blocked());
            } else {
                let state =
                    runtime::create(&registry, &layout, &project, goal, policy, &inventory)?;
                emit(&state)?;
                return Ok(!state.blocked());
            }
        }
        ["status", id] | ["inspect", id] => {
            if let Ok(dag_state) = dag::load_dag(&layout, id) {
                emit(&dag_state)?;
            } else {
                emit(&runtime::load(&layout, id)?)?;
            }
        }
        ["cancel", id] => {
            emit(&dag::cancel_dag_run(&layout, id)?)?;
        }
        ["resume", id] => {
            let policy = policy(&registry, &options)?;
            if let Ok(dag_state) = dag::load_dag(&layout, id) {
                if dag_state.policy != policy {
                    return Err(
                        store::invalid("repeat the original run policy before resuming").into(),
                    );
                }
                let inventory = live_inventory(&registry, &layout, &project, &policy, &options)?;
                let resumed = dag::resume_dag_run(
                    &registry,
                    &layout,
                    id,
                    &inventory,
                    options.retry,
                    options.recover_lock,
                )?;
                emit(&resumed)?;
                return Ok(!resumed.blocked());
            }
            let state = runtime::load(&layout, id)?;
            if state.policy != policy {
                return Err(
                    store::invalid("repeat the original run policy before resuming").into(),
                );
            }
            let inventory = live_inventory(&registry, &layout, &project, &policy, &options)?;
            let resumed = runtime::resume(
                &registry,
                &layout,
                &project,
                id,
                &inventory,
                &policy,
                options.retry,
                options.recover_lock,
            )?;
            emit(&resumed)?;
            return Ok(!resumed.blocked());
        }
        ["accept", id] if options.yes => {
            if dag::load_dag(&layout, id).is_ok() {
                emit(&dag::accept_dag_run(
                    &layout,
                    id,
                    "explicit local human acceptance",
                )?)?;
            } else {
                emit(&runtime::accept(&layout, id)?)?;
            }
        }
        ["stage", id] => {
            let bundle_path = options
                .bundle
                .as_ref()
                .ok_or_else(|| store::invalid("stage requires --bundle FILE"))?;
            let bundle: workspace::ArtifactBundle = store::read_json(bundle_path)?;
            if bundle.run_id != *id {
                return Err(store::invalid("bundle run_id does not match RUN_ID").into());
            }
            emit(&workspace::stage_bundle(&layout, &bundle)?)?;
        }
        ["promote", id] if options.yes => {
            let expected = options
                .digest
                .as_deref()
                .filter(|d| !d.trim().is_empty())
                .ok_or_else(|| store::invalid("promote requires --digest SHA256"))?;
            workspace::approve_promotion(
                &layout,
                id,
                expected,
                "explicit local human promotion approval",
            )?;
            emit(&workspace::promote(&layout, id, expected)?)?;
        }
        ["rollback", id] if options.yes => {
            emit(&workspace::rollback(&layout, id)?)?;
        }
        ["metrics"] => {
            let entries = journal::load(&layout)?;
            let summary = journal::summarize(&entries);
            emit(&serde_json::json!({
                "entries": entries.len(),
                "summary": summary,
            }))?;
        }
        ["eval"] if options.mock => {
            let results = journal::run_eval_suite(false);
            let all_ok = results.iter().all(|r| r.passed);
            emit(&results)?;
            return Ok(all_ok);
        }
        ["budget", "init"] => {
            let max_calls = options.max_calls.unwrap_or(12);
            let campaign = options.campaign.as_deref().unwrap_or("default");
            emit(&budget::init_campaign(&layout, campaign, max_calls, None)?)?;
        }
        ["budget", "status"] => {
            emit(&budget::list_campaigns(&layout)?)?;
        }
        ["queue", "add"] => {
            let goal = options
                .goal
                .as_deref()
                .filter(|g| !g.trim().is_empty())
                .ok_or_else(|| store::invalid("queue add requires --goal"))?;
            let item = ledger::enqueue(
                &layout,
                goal,
                options.dag,
                options.mock,
                options.max_calls.unwrap_or(3),
            )?;
            emit(&item)?;
        }
        ["queue", "status"] => {
            emit(&ledger::load_queue(&layout)?)?;
        }
        ["queue", "pause"] => {
            emit(&ledger::set_paused(&layout, true)?)?;
        }
        ["queue", "cancel"] => {
            emit(&ledger::cancel_pending(&layout)?)?;
        }
        ["queue", "run"] => {
            let _ = ledger::set_paused(&layout, false)?;
            while let Some(item) = ledger::claim_next(&layout)? {
                if !item.mock {
                    ledger::complete_item(
                        &layout,
                        &item.id,
                        ledger::QueueItemStatus::Paused,
                        None,
                        Some("live queue execution requires explicit foreground approval".into()),
                    )?;
                    continue;
                }
                let p = project::inspect(
                    &layout.project,
                    &item.goal,
                    project.disabled_providers.clone(),
                );
                let pol = runtime::Policy {
                    mock: true,
                    approved_providers: vec![],
                    native_review: false,
                    allow_manual: false,
                    max_calls: item.max_calls.max(3),
                    timeout_seconds: 60,
                    campaign_id: "default".into(),
                    require_independent_reviewer: false,
                };
                let inv = Inventory {
                    schema_version: SCHEMA_VERSION,
                    scanned_at: discovery::now(),
                    providers: vec![],
                };
                let outcome = if item.dag {
                    dag::create_dag_run(&registry, &layout, &p, &item.goal, pol, &inv, 1)
                        .map(|s| (s.id.clone(), s.blocked()))
                } else {
                    runtime::create(&registry, &layout, &p, &item.goal, pol, &inv)
                        .map(|s| (s.id.clone(), s.blocked()))
                };
                match outcome {
                    Ok((run_id, false)) => {
                        let _ = ledger::append_event_idempotent(
                            &layout,
                            &run_id,
                            &format!("queue-done-{}", item.id),
                            "queue_completed",
                            "mock",
                        );
                        ledger::complete_item(
                            &layout,
                            &item.id,
                            ledger::QueueItemStatus::Completed,
                            Some(run_id),
                            None,
                        )?;
                    }
                    Ok((run_id, true)) => {
                        ledger::complete_item(
                            &layout,
                            &item.id,
                            ledger::QueueItemStatus::Failed,
                            Some(run_id),
                            Some("run blocked".into()),
                        )?;
                    }
                    Err(e) => {
                        ledger::complete_item(
                            &layout,
                            &item.id,
                            ledger::QueueItemStatus::Failed,
                            None,
                            Some(e.to_string()),
                        )?;
                    }
                }
            }
            emit(&ledger::load_queue(&layout)?)?;
        }
        _ => return Err(store::invalid("invalid command; run crewweave --help").into()),
    }
    Ok(true)
}

fn main() -> ExitCode {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match execute(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(2),
        Err(error) => {
            eprintln!("CrewWeave: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mock_and_live_are_mutually_exclusive() {
        assert!(parse(&[
            "run".into(),
            "--mock".into(),
            "--live".into(),
            "codex".into()
        ])
        .is_err());
    }

    #[test]
    fn unknown_provider_cannot_be_authorized() {
        assert!(ids(&Registry::default(), Some("unregistered"), false).is_err());
    }
}
