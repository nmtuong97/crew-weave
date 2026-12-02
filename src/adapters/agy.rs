use super::*;

pub struct Antigravity;

fn parse_models(text: &str) -> AgentOutcome<Vec<Model>> {
    let models = text
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let id = line.split_whitespace().next()?;
            // Official list uses model slugs followed by labels.
            if !id.contains('-') || !line.contains("  ") || line == id {
                return None;
            }
            model(id, line, vec![], "agy models")
        })
        .collect();
    nonempty_models(models)
}

fn normalize(output: process::Output, request: &AgentRequest) -> AgentOutcome<AgentResult> {
    let output = checked(output)?;
    let value: Value = serde_json::from_str(&output.stdout).map_err(|_| invalid_output())?;
    if value.get("status").and_then(Value::as_str) != Some("SUCCESS") {
        return Err(process::classify_failure(&value.to_string()));
    }
    let text = value
        .get("response")
        .and_then(Value::as_str)
        .ok_or_else(invalid_output)?;
    let mut result = make_result("antigravity", request, text, output.elapsed_ms)?;
    result.session_id = value
        .get("conversation_id")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Ok(result)
}

impl AgentAdapter for Antigravity {
    fn id(&self) -> &'static str {
        "antigravity"
    }

    fn executables(&self) -> &'static [&'static str] {
        &["agy", "antigravity"]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[Permission::ProviderNativeReview]
    }

    fn manual_by_default(&self) -> bool {
        true
    }

    fn list_models(&self, exe: &Executable, cwd: &Path) -> AgentOutcome<Vec<Model>> {
        parse_models(&list_command(exe, cwd, &["models"])?)
    }

    fn execute(&self, exe: &Executable, request: &AgentRequest) -> AgentOutcome<AgentResult> {
        validate_request(self, request)?;
        let args = vec![
            "-p".to_owned(),
            request.prompt.clone(),
            "--output-format".to_owned(),
            "json".to_owned(),
            "--model".to_owned(),
            request.model.clone(),
            "--mode".to_owned(),
            "default".to_owned(),
            "--sandbox".to_owned(),
            "--print-timeout".to_owned(),
            format!("{}s", request.timeout_seconds),
        ];
        normalize(
            process::run(
                &exe.path,
                &request.workspace,
                &args,
                None,
                Duration::from_secs(request.timeout_seconds),
            )?,
            request,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_model_slug_fixture() {
        let models = parse_models("gemini-4-neon-high  Gemini 4 Neon (High)\n").unwrap();
        assert_eq!(models[0].id, "gemini-4-neon-high");
        assert_eq!(models[0].tier, Tier::Expert);
    }

    #[test]
    fn manual_default_is_explicit() {
        assert!(Antigravity.manual_by_default());
        assert!(!Antigravity
            .permissions()
            .contains(&Permission::WorkspaceWrite));
    }
}
