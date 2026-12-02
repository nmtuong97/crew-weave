//! Explicitly trusted, per-invocation external adapters. No automatic plugin loading.
use super::{
    checked, invalid_output, json_models, make_result, nonempty_models, registry, validate_request,
};
use crate::contracts::*;
use crate::{discovery, process, store};
use serde_json::Value;
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub fn valid_provider_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.as_bytes()[0].is_ascii_lowercase()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

#[derive(Default)]
pub struct Registry {
    external: Vec<External>,
}

impl Registry {
    pub fn new(specs: &[(String, PathBuf)], project: &Path) -> io::Result<Self> {
        if specs.len() > 16 {
            return Err(store::invalid("at most 16 explicit external adapters"));
        }
        let mut ids: BTreeSet<String> = registry().iter().map(|a| a.id().to_owned()).collect();
        ids.insert("mock".into());
        let mut external = Vec::new();
        for (id, path) in specs {
            if !valid_provider_id(id) || !ids.insert(id.clone()) || !path.is_absolute() {
                return Err(store::invalid(
                    "external adapter needs a unique, non-reserved ID and absolute executable path",
                ));
            }
            let exe = discovery::fingerprint(path)?;
            if exe.path.starts_with(project) || !discovery::launchable(&exe) {
                return Err(store::invalid(
                    "external adapter must be a trusted executable outside the inspected project",
                ));
            }
            external.push(External {
                id: id.clone(),
                exe,
            });
        }
        Ok(Self { external })
    }

    pub fn entries(&self) -> Vec<Box<dyn AgentAdapter>> {
        let mut entries = registry();
        entries.extend(
            self.external
                .iter()
                .cloned()
                .map(|a| Box::new(a) as Box<dyn AgentAdapter>),
        );
        entries
    }

    pub fn by_id(&self, id: &str) -> Option<Box<dyn AgentAdapter>> {
        self.entries()
            .into_iter()
            .find(|adapter| adapter.id() == id)
    }
}

#[derive(Clone)]
struct External {
    id: String,
    exe: Executable,
}

fn parse_metadata(text: &str, id: &str) -> AgentOutcome<Vec<Model>> {
    let value: Value = serde_json::from_str(text).map_err(|_| invalid_output())?;
    if value.get("schema_version").and_then(Value::as_u64) != Some(u64::from(SCHEMA_VERSION))
        || value.get("provider").and_then(Value::as_str) != Some(id)
    {
        return Err(invalid_output());
    }
    // Cost, tier, permissions, and quota cannot be self-certified by a plugin.
    nonempty_models(json_models(&value, "external adapter metadata v1"))
}

impl External {
    fn approved_path(&self, exe: &Executable) -> AgentOutcome<()> {
        if *exe != self.exe || !discovery::unchanged(exe) || !discovery::launchable(exe) {
            return Err(AgentError::new(
                ErrorKind::PolicyDenied,
                "external adapter executable changed",
            ));
        }
        Ok(())
    }
}

impl AgentAdapter for External {
    fn id(&self) -> &str {
        &self.id
    }

    fn executables(&self) -> &'static [&'static str] {
        &[]
    }

    fn explicit_executable(&self) -> Option<&Executable> {
        Some(&self.exe)
    }

    fn permissions(&self) -> &'static [Permission] {
        &[Permission::ProviderNativeReview]
    }

    fn manual_by_default(&self) -> bool {
        true
    }

    fn list_models(&self, exe: &Executable, cwd: &Path) -> AgentOutcome<Vec<Model>> {
        self.approved_path(exe)?;
        let output = checked(process::run(
            &exe.path,
            cwd,
            &["crewweave-inspect-v1".into()],
            None,
            Duration::from_secs(20),
        )?)?;
        parse_metadata(&output.stdout, &self.id)
    }

    fn execute(&self, exe: &Executable, request: &AgentRequest) -> AgentOutcome<AgentResult> {
        self.approved_path(exe)?;
        validate_request(self, request)?;
        let input = serde_json::to_string(request).map_err(|_| invalid_output())?;
        let output = checked(process::run(
            &exe.path,
            &request.workspace,
            &["crewweave-execute-v1".into()],
            Some(&input),
            Duration::from_secs(request.timeout_seconds),
        )?)?;
        let response: AgentResult =
            serde_json::from_str(&output.stdout).map_err(|_| invalid_output())?;
        if response.schema_version != SCHEMA_VERSION
            || response.provider != self.id
            || response.model != request.model
        {
            return Err(invalid_output());
        }
        let mut result = make_result(&self.id, request, &response.response, output.elapsed_ms)?;
        result.input_tokens = response.input_tokens;
        result.output_tokens = response.output_tokens;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_schema_and_identity_are_checked() {
        let good = r#"{"schema_version":1,"provider":"fixture","models":[{"id":"test-model","price_factor":0}]}"#;
        let models = parse_metadata(good, "fixture").unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].credit_multiplier, None);
        assert!(parse_metadata(good, "other").is_err());
        assert!(parse_metadata(
            &good.replace("schema_version\":1", "schema_version\":2"),
            "fixture"
        )
        .is_err());
    }

    #[test]
    fn reserved_ids_cannot_be_replaced() {
        let path = std::env::current_exe().unwrap();
        let specs = vec![("codex".into(), path)];
        assert!(Registry::new(&specs, Path::new("/")).is_err());
        assert!(!valid_provider_id("../invalid"));
    }
}
