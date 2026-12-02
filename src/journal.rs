//! Local performance journal, honest usage/cost aggregation, and deterministic eval fixtures.
use crate::adapters::Registry;
use crate::contracts::{
    DiscoveryStatus, Executable, Inventory, Model, Permission, Provider, Tier, SCHEMA_VERSION,
};
use crate::dag;
use crate::discovery;
use crate::project;
use crate::router;
use crate::runtime::Policy;
use crate::store::{self, Layout};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::PathBuf;

pub const MIN_MEASURED_SAMPLES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JournalOutcome {
    Accepted,
    Rework,
    Blocked,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalEntry {
    pub schema_version: u32,
    #[serde(default)]
    pub entry_id: String,
    pub timestamp: u64,
    pub task_class: String,
    pub provider: String,
    pub requested_model: String,
    pub attested_model: Option<String>,
    pub effort: Option<String>,
    pub version: Option<String>,
    pub outcome: JournalOutcome,
    pub first_pass_accepted: bool,
    pub rework_count: u32,
    pub elapsed_ms: u128,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub usage_valid: bool,
    #[serde(default)]
    pub usage_provenance: Option<String>,
    pub cost_known: bool,
    pub cost_units: Option<f64>,
    pub reviewer_independent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelMetrics {
    pub provider: String,
    pub model: String,
    pub task_class: String,
    pub samples: usize,
    pub accepted: usize,
    pub first_pass_rate: f64,
    pub avg_rework: f64,
    pub avg_elapsed_ms: u128,
    pub cost_per_accepted: Option<f64>,
    pub measured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalCaseResult {
    pub domain: String,
    pub goal: String,
    pub passed: bool,
    pub calls_used: u32,
    pub notes: String,
}

pub fn journal_path(layout: &Layout) -> PathBuf {
    layout.local.join("journal.jsonl")
}

pub fn append(layout: &Layout, entry: &JournalEntry) -> io::Result<()> {
    append_idempotent(layout, entry)
}

pub fn append_idempotent(layout: &Layout, entry: &JournalEntry) -> io::Result<()> {
    if entry.schema_version != SCHEMA_VERSION {
        return Err(store::invalid("unsupported journal schema"));
    }
    if !entry.entry_id.is_empty() {
        let existing = load(layout)?;
        if existing.iter().any(|e| e.entry_id == entry.entry_id) {
            return Ok(());
        }
    }
    let path = journal_path(layout);
    let line = serde_json::to_string(entry).map_err(|e| store::invalid(&e.to_string()))?;
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    writeln!(file, "{line}")?;
    file.sync_all()?;
    Ok(())
}

pub fn load(layout: &Layout) -> io::Result<Vec<JournalEntry>> {
    let path = journal_path(layout);
    if !path.exists() {
        return Ok(vec![]);
    }
    let bytes = store::read(&path)?;
    let text = String::from_utf8(bytes).map_err(|_| store::invalid("journal is not UTF-8"))?;
    let mut entries = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let entry: JournalEntry =
            serde_json::from_str(line).map_err(|e| store::invalid(&e.to_string()))?;
        entries.push(entry);
    }
    Ok(entries)
}

pub fn summarize(entries: &[JournalEntry]) -> Vec<ModelMetrics> {
    let mut grouped: BTreeMap<(String, String, String), Vec<&JournalEntry>> = BTreeMap::new();
    for entry in entries {
        grouped
            .entry((
                entry.provider.clone(),
                entry.requested_model.clone(),
                entry.task_class.clone(),
            ))
            .or_default()
            .push(entry);
    }
    grouped
        .into_iter()
        .map(|((provider, model, task_class), items)| {
            let samples = items.len();
            let accepted = items
                .iter()
                .filter(|e| e.outcome == JournalOutcome::Accepted)
                .count();
            let first_pass = items.iter().filter(|e| e.first_pass_accepted).count();
            let total_rework: u32 = items.iter().map(|e| e.rework_count).sum();
            let total_ms: u128 = items.iter().map(|e| e.elapsed_ms).sum();
            let comparable_cost = accepted > 0
                && items
                    .iter()
                    .all(|e| e.cost_known && e.cost_units.is_some_and(f64::is_finite));
            let cost_per_accepted = if comparable_cost {
                let sum: f64 = items.iter().filter_map(|e| e.cost_units).sum();
                Some(sum / accepted as f64)
            } else {
                None
            };
            ModelMetrics {
                provider,
                model,
                task_class,
                samples,
                accepted,
                first_pass_rate: first_pass as f64 / samples as f64,
                avg_rework: f64::from(total_rework) / samples as f64,
                avg_elapsed_ms: total_ms / samples as u128,
                cost_per_accepted,
                measured: samples >= MIN_MEASURED_SAMPLES,
            }
        })
        .collect()
}

pub fn model_evidence(
    metrics: &[ModelMetrics],
    provider: &str,
    model: &str,
) -> Option<(usize, usize, f64)> {
    model_evidence_for_class(metrics, provider, model, None)
}

pub fn model_evidence_for_class(
    metrics: &[ModelMetrics],
    provider: &str,
    model: &str,
    task_class: Option<&str>,
) -> Option<(usize, usize, f64)> {
    let matching: Vec<&ModelMetrics> = metrics
        .iter()
        .filter(|m| {
            m.provider == provider
                && m.model == model
                && task_class.is_none_or(|tc| m.task_class == tc)
        })
        .collect();
    let samples: usize = matching.iter().map(|m| m.samples).sum();
    if samples < MIN_MEASURED_SAMPLES {
        return None;
    }
    let accepted: usize = matching.iter().map(|m| m.accepted).sum();
    Some((samples, accepted, accepted as f64 / samples as f64))
}

pub fn run_eval_suite(inject_regression: bool) -> Vec<EvalCaseResult> {
    let mut results = Vec::new();
    let base = std::env::temp_dir().join(format!("crewweave-eval-{}", store::unique_id()));
    let _ = std::fs::create_dir_all(&base);

    let scenarios = [
        (
            "software",
            "Implement parser fix and unit tests",
            "Cargo.toml",
            "[package]\nname=\"eval_sw\"\n",
        ),
        (
            "content",
            "Draft release notes and verify facts",
            "README.md",
            "# Release\n",
        ),
        (
            "research",
            "Research local caching trade-offs",
            "notes.md",
            "# Notes\n",
        ),
    ];

    for (domain, goal, seed_file, seed_content) in scenarios {
        let dir = base.join(domain);
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join(seed_file), seed_content);
        let outcome = (|| -> io::Result<(bool, u32, String)> {
            let layout = Layout::open(&dir)?;
            let registry = Registry::new(&[], &layout.project)?;
            let proj = project::inspect(&layout.project, goal, vec![]);
            let inv = Inventory {
                schema_version: SCHEMA_VERSION,
                scanned_at: discovery::now(),
                providers: vec![],
            };
            let pol = Policy {
                mock: true,
                approved_providers: vec![],
                native_review: false,
                allow_manual: false,
                max_calls: 5,
                timeout_seconds: 30,
                campaign_id: "eval".into(),
                require_independent_reviewer: false,
            };
            let state = dag::create_dag_run(&registry, &layout, &proj, goal, pol, &inv, 2)?;
            if inject_regression && domain == "software" {
                let run_dir = layout.run_dir(&state.id, false)?;
                std::fs::write(run_dir.join("plan.md"), "tampered")?;
                let resumed =
                    dag::resume_dag_run(&registry, &layout, &state.id, &inv, false, false);
                return Ok((
                    resumed.is_ok(),
                    state.calls_used,
                    "injected tamper regression".into(),
                ));
            }
            let entries = load(&layout)?;
            let ok = state.all_accepted() && !entries.is_empty();
            Ok((
                ok,
                state.calls_used,
                format!(
                    "tasks={}, journal_entries={}",
                    state.tasks.len(),
                    entries.len()
                ),
            ))
        })();
        match outcome {
            Ok((passed, calls_used, notes)) => results.push(EvalCaseResult {
                domain: domain.into(),
                goal: goal.into(),
                passed,
                calls_used,
                notes,
            }),
            Err(e) => results.push(EvalCaseResult {
                domain: domain.into(),
                goal: goal.into(),
                passed: false,
                calls_used: 0,
                notes: e.to_string(),
            }),
        }
    }

    let routing_ok = (|| -> io::Result<bool> {
        let dir = base.join("routing");
        std::fs::create_dir_all(&dir)?;
        let layout = Layout::open(&dir)?;
        for i in 0..3 {
            append_idempotent(
                &layout,
                &JournalEntry {
                    schema_version: SCHEMA_VERSION,
                    entry_id: format!("bad-{i}"),
                    timestamp: 1,
                    task_class: "specialist".into(),
                    provider: "p1".into(),
                    requested_model: "cheap-bad".into(),
                    attested_model: None,
                    effort: None,
                    version: None,
                    outcome: JournalOutcome::Failed,
                    first_pass_accepted: false,
                    rework_count: 1,
                    elapsed_ms: 10,
                    input_tokens: None,
                    output_tokens: None,
                    usage_valid: false,
                    usage_provenance: None,
                    cost_known: false,
                    cost_units: None,
                    reviewer_independent: true,
                },
            )?;
            append_idempotent(
                &layout,
                &JournalEntry {
                    schema_version: SCHEMA_VERSION,
                    entry_id: format!("good-{i}"),
                    timestamp: 1,
                    task_class: "specialist".into(),
                    provider: "p2".into(),
                    requested_model: "reliable".into(),
                    attested_model: None,
                    effort: None,
                    version: None,
                    outcome: JournalOutcome::Accepted,
                    first_pass_accepted: true,
                    rework_count: 0,
                    elapsed_ms: 10,
                    input_tokens: None,
                    output_tokens: None,
                    usage_valid: false,
                    usage_provenance: None,
                    cost_known: false,
                    cost_units: None,
                    reviewer_independent: true,
                },
            )?;
        }
        let metrics = summarize(&load(&layout)?);
        let mk_prov = |id: &str, model_id: &str, tier: Tier| Provider {
            id: id.into(),
            executable: Executable {
                path: PathBuf::from(id),
                bytes: 1,
                modified_ns: 0,
            },
            status: DiscoveryStatus::Verified,
            version: Some("1.0".into()),
            models: vec![Model {
                id: model_id.into(),
                display_name: model_id.into(),
                efforts: vec!["medium".into()],
                tier,
                tier_source: "eval".into(),
                source: "eval".into(),
                quota_remaining: None,
                credit_multiplier: None,
                credit_multiplier_source: None,
                input_modalities: vec![],
            }],
            permissions: vec![Permission::ReadOnly],
            manual_by_default: false,
            human_handoff_only: false,
            error: None,
            verified_at: Some(discovery::now()),
            usage: None,
        };
        let inv = Inventory {
            schema_version: SCHEMA_VERSION,
            scanned_at: discovery::now(),
            providers: vec![
                mk_prov("p1", "cheap-bad", Tier::Economy),
                mk_prov("p2", "reliable", Tier::Balanced),
            ],
        };
        let ranked = router::rank_with_journal_for_class(
            &inv,
            crate::contracts::Role::Specialist,
            &[],
            &[],
            Permission::ReadOnly,
            false,
            false,
            None,
            &metrics,
            Some("specialist"),
        );
        Ok(ranked.first().is_some_and(|c| c.model == "reliable"))
    })()
    .unwrap_or(false);
    results.push(EvalCaseResult {
        domain: "routing".into(),
        goal: "Evidence-based routing prefers reliable model".into(),
        passed: routing_ok,
        calls_used: 0,
        notes: "Verified journal-driven candidate ranking".into(),
    });

    let _ = std::fs::remove_dir_all(&base);
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(
        provider: &str,
        model: &str,
        outcome: JournalOutcome,
        cost_known: bool,
    ) -> JournalEntry {
        JournalEntry {
            schema_version: SCHEMA_VERSION,
            entry_id: store::unique_id(),
            timestamp: 1,
            task_class: "implementation".into(),
            provider: provider.into(),
            requested_model: model.into(),
            attested_model: Some(model.into()),
            effort: None,
            version: Some("1.0".into()),
            outcome,
            first_pass_accepted: outcome == JournalOutcome::Accepted,
            rework_count: if outcome == JournalOutcome::Rework {
                1
            } else {
                0
            },
            elapsed_ms: 100,
            input_tokens: Some(0),
            output_tokens: Some(0),
            usage_valid: false,
            usage_provenance: Some("qoder_reported_zero_unmeasured".into()),
            cost_known,
            cost_units: if cost_known { Some(1.5) } else { None },
            reviewer_independent: true,
        }
    }

    #[test]
    fn eval_suite_passes_clean_and_detects_injected_regression() {
        let ok = run_eval_suite(false);
        assert!(ok.iter().all(|r| r.passed), "{ok:?}");
        let reg = run_eval_suite(true);
        assert!(reg.iter().any(|r| !r.passed));
    }

    #[test]
    fn preserves_unknown_cost_and_requires_min_samples() {
        let dir = std::env::temp_dir().join(format!("crewweave-j-{}", store::unique_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let layout = Layout::open(&dir).unwrap();

        append(
            &layout,
            &entry("qoder", "DeepSeek-V4-Pro", JournalOutcome::Accepted, false),
        )
        .unwrap();
        append(
            &layout,
            &entry("qoder", "DeepSeek-V4-Pro", JournalOutcome::Accepted, false),
        )
        .unwrap();
        let loaded = load(&layout).unwrap();
        let summary = summarize(&loaded);
        assert_eq!(summary[0].samples, 2);
        assert!(!summary[0].measured);
        assert_eq!(summary[0].cost_per_accepted, None);

        append(
            &layout,
            &entry("qoder", "DeepSeek-V4-Pro", JournalOutcome::Accepted, false),
        )
        .unwrap();
        let summary2 = summarize(&load(&layout).unwrap());
        assert!(summary2[0].measured);
        assert_eq!(summary2[0].cost_per_accepted, None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
