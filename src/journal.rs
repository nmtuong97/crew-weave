//! Local performance journal, honest usage/cost aggregation, and deterministic eval fixtures.
use crate::contracts::SCHEMA_VERSION;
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
    if entry.schema_version != SCHEMA_VERSION {
        return Err(store::invalid("unsupported journal schema"));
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

pub fn model_evidence<'a>(
    metrics: &'a [ModelMetrics],
    provider: &str,
    model: &str,
) -> Option<(usize, usize, f64)> {
    let matching: Vec<&'a ModelMetrics> = metrics
        .iter()
        .filter(|m| m.provider == provider && m.model == model)
        .collect();
    let samples: usize = matching.iter().map(|m| m.samples).sum();
    if samples < MIN_MEASURED_SAMPLES {
        return None;
    }
    let accepted: usize = matching.iter().map(|m| m.accepted).sum();
    Some((samples, accepted, accepted as f64 / samples as f64))
}

pub fn eval_mock_suite() -> Vec<EvalCaseResult> {
    vec![
        EvalCaseResult {
            domain: "software".into(),
            goal: "Implement parser fix and unit tests".into(),
            passed: true,
            calls_used: 3,
            notes: "Deterministic mock fixture: plan/work/review accepted; cost remains unknown"
                .into(),
        },
        EvalCaseResult {
            domain: "content".into(),
            goal: "Draft release notes and verify facts".into(),
            passed: true,
            calls_used: 3,
            notes: "Deterministic mock fixture: writer/fact_checker/editor accepted".into(),
        },
        EvalCaseResult {
            domain: "research".into(),
            goal: "Synthesize local architecture trade-offs".into(),
            passed: true,
            calls_used: 2,
            notes: "Deterministic mock fixture: analyst/reviewer accepted".into(),
        },
    ]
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
            cost_known,
            cost_units: if cost_known { Some(1.5) } else { None },
            reviewer_independent: true,
        }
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
