//! All provider-specific commands and output formats live in this module.
mod agy;
mod codex;
mod external;
mod qoder;

pub use external::{valid_provider_id, Registry};

use crate::contracts::*;
use crate::process;
use serde_json::Value;
use std::path::Path;
use std::time::Duration;

pub fn registry() -> Vec<Box<dyn AgentAdapter>> {
    vec![
        Box::new(codex::Codex),
        Box::new(qoder::Qoder),
        Box::new(agy::Antigravity),
    ]
}

pub fn by_id(id: &str) -> Option<Box<dyn AgentAdapter>> {
    registry().into_iter().find(|adapter| adapter.id() == id)
}

pub fn valid_model_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 180
        && !id.starts_with('-')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.:/".contains(c))
}

fn tier(id: &str) -> Tier {
    let id = id.to_ascii_lowercase();
    let tokens: Vec<&str> = id.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    if ["luna", "flash", "haiku", "efficient", "mini", "lite"]
        .iter()
        .any(|part| tokens.contains(part))
    {
        Tier::Economy
    } else if ["astra", "opus", "neon", "ultimate", "expert", "xhigh"]
        .iter()
        .any(|part| tokens.contains(part))
    {
        Tier::Expert
    } else if ["sol", "pro", "sonnet", "performance", "carbon"]
        .iter()
        .any(|part| tokens.contains(part))
    {
        Tier::Balanced
    } else {
        Tier::Unknown
    }
}

fn model(id: &str, label: &str, efforts: Vec<String>, source: &str) -> Option<Model> {
    valid_model_id(id).then(|| Model {
        id: id.to_owned(),
        display_name: label.chars().take(200).collect(),
        efforts,
        tier: tier(id),
        tier_source: "name heuristic; unbenchmarked".to_owned(),
        source: source.to_owned(),
        quota_remaining: None,
        credit_multiplier: None,
        credit_multiplier_source: None,
        input_modalities: vec![],
    })
}

fn invalid_output() -> AgentError {
    AgentError::new(
        ErrorKind::InvalidOutput,
        "unexpected provider response schema; adapter verification required",
    )
}

fn checked(output: process::Output) -> AgentOutcome<process::Output> {
    if output.success {
        Ok(output)
    } else {
        Err(process::classify_failure(&format!(
            "{}\n{}",
            output.stderr, output.stdout
        )))
    }
}

fn list_command(exe: &Executable, cwd: &Path, args: &[&str]) -> AgentOutcome<String> {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    checked(process::run(
        &exe.path,
        cwd,
        &args,
        None,
        Duration::from_secs(20),
    )?)
    .map(|output| output.stdout)
}

fn json_models(value: &Value, source: &str) -> Vec<Model> {
    let rows = value
        .as_array()
        .or_else(|| value.get("models").and_then(Value::as_array))
        .or_else(|| value.get("data").and_then(Value::as_array));
    rows.into_iter()
        .flatten()
        .filter_map(|row| {
            if row.get("hidden").and_then(Value::as_bool) == Some(true)
                || row.get("available").and_then(Value::as_bool) == Some(false)
            {
                return None;
            }
            let id = row
                .as_str()
                .or_else(|| row.get("model").and_then(Value::as_str))
                .or_else(|| row.get("id").and_then(Value::as_str))?;
            let label = row
                .get("displayName")
                .or_else(|| row.get("name"))
                .and_then(Value::as_str)
                .unwrap_or(id);
            let efforts = row
                .get("supportedReasoningEfforts")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|item| {
                    item.as_str()
                        .or_else(|| item.get("reasoningEffort").and_then(Value::as_str))
                })
                .filter(|effort| {
                    ["low", "medium", "high", "xhigh", "max", "minimal", "none"].contains(effort)
                })
                .map(str::to_owned)
                .collect();
            let mut entry = model(id, label, efforts, source)?;
            entry.input_modalities = row
                .get("inputModalities")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|value| ["text", "image", "audio", "video"].contains(value))
                .map(str::to_owned)
                .collect();
            // Qoder documents price_factor in the server-side model list.
            // Only use it when the official CLI actually returns that field.
            if source == "qoder --list-models" {
                if let Some(factor) = row.get("price_factor").and_then(Value::as_f64) {
                    if (0.0..=1000.0).contains(&factor) {
                        entry.credit_multiplier = Some(factor.to_string());
                        entry.credit_multiplier_source = Some(source.to_owned());
                    }
                }
            }
            Some(entry)
        })
        .collect()
}

fn nonempty_models(mut models: Vec<Model>) -> AgentOutcome<Vec<Model>> {
    models.sort_by(|a, b| a.id.cmp(&b.id));
    models.dedup_by(|a, b| a.id == b.id);
    if models.is_empty() {
        Err(invalid_output())
    } else {
        Ok(models)
    }
}

fn validate_request(adapter: &dyn AgentAdapter, request: &AgentRequest) -> AgentOutcome<()> {
    if request.schema_version != SCHEMA_VERSION
        || !valid_model_id(&request.model)
        || request.timeout_seconds == 0
        || request.timeout_seconds > 3600
        || request.prompt.len() > 512 * 1024
        || request.prompt.trim().is_empty()
    {
        return Err(AgentError::new(
            ErrorKind::InvalidOutput,
            "invalid agent request",
        ));
    }
    if !adapter.permissions().contains(&request.permission) {
        return Err(AgentError::new(
            ErrorKind::PolicyDenied,
            "adapter cannot enforce the requested permission profile",
        ));
    }
    if let Some(effort) = request.effort.as_deref() {
        if !["low", "medium", "high", "xhigh", "max", "minimal", "none"].contains(&effort) {
            return Err(AgentError::new(
                ErrorKind::InvalidOutput,
                "invalid reasoning effort",
            ));
        }
    }
    Ok(())
}

fn make_result(
    provider: &str,
    request: &AgentRequest,
    text: &str,
    elapsed_ms: u128,
) -> AgentOutcome<AgentResult> {
    if text.trim().is_empty() || text.len() > 1024 * 1024 {
        return Err(invalid_output());
    }
    Ok(AgentResult {
        schema_version: SCHEMA_VERSION,
        provider: provider.to_owned(),
        model: request.model.clone(),
        response: text.to_owned(),
        session_id: None,
        elapsed_ms,
        input_tokens: None,
        output_tokens: None,
        attested_model: None,
        usage_provenance: None,
        usage_valid: false,
    })
}

pub struct Mock;

impl AgentAdapter for Mock {
    fn id(&self) -> &str {
        "mock"
    }

    fn executables(&self) -> &'static [&'static str] {
        &[]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[Permission::ReadOnly]
    }

    fn list_models(&self, _: &Executable, _: &Path) -> AgentOutcome<Vec<Model>> {
        Ok(vec![Model {
            id: "mock-v1".to_owned(),
            display_name: "Deterministic mock".to_owned(),
            efforts: vec![],
            tier: Tier::Balanced,
            tier_source: "fixture".to_owned(),
            source: "mock".to_owned(),
            quota_remaining: None,
            credit_multiplier: None,
            credit_multiplier_source: None,
            input_modalities: vec![],
        }])
    }

    fn execute(&self, _: &Executable, request: &AgentRequest) -> AgentOutcome<AgentResult> {
        validate_request(self, request)?;
        if request.model != "mock-v1" {
            return Err(invalid_output());
        }
        let text = format!(
            "MOCK_EVIDENCE_V1\nrole={}\ntask={}\n",
            request.role.name(),
            request.task_id
        );
        make_result(self.id(), request, &text, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_is_independent_of_role_assignments() {
        let names: Vec<_> = registry()
            .iter()
            .map(|adapter| adapter.id().to_owned())
            .collect();
        assert_eq!(names, vec!["codex", "qoder", "antigravity"]);
        assert!(by_id("unknown").is_none());
    }

    #[test]
    fn catalog_does_not_invent_quota() {
        let models = json_models(
            &serde_json::json!({"data":[
                {"id":"model-a","hidden":false},
                {"id":"model-b","available":false},
                {"id":"--invalid"}
            ]}),
            "fixture",
        );
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].quota_remaining, None);
        assert_eq!(models[0].credit_multiplier, None);
    }
}
