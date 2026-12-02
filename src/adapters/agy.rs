use super::*;

pub struct Antigravity;

fn parse_models(text: &str) -> AgentOutcome<Vec<Model>> {
    let models = text
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let id = line.split_whitespace().next()?;
            // Official list uses model slugs followed by tab- or space-separated labels.
            let has_sep = line.contains('\t') || line.contains("  ");
            if !id.contains('-') || !has_sep || line == id {
                return None;
            }
            let label = line[id.len()..].trim();
            let label = if label.is_empty() { line } else { label };
            model(id, label, vec![], "agy models")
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
    result.input_tokens = value.pointer("/usage/input_tokens").and_then(Value::as_u64);
    result.output_tokens = value
        .pointer("/usage/output_tokens")
        .and_then(Value::as_u64);
    Ok(result)
}

impl AgentAdapter for Antigravity {
    fn id(&self) -> &str {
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
        let mut args = vec![
            "-p".to_owned(),
            request.prompt.clone(),
            "--output-format".to_owned(),
            "json".to_owned(),
            "--model".to_owned(),
            request.model.clone(),
            "--mode".to_owned(),
            "plan".to_owned(),
            "--sandbox".to_owned(),
            "--print-timeout".to_owned(),
            format!("{}s", request.timeout_seconds),
        ];
        if let Some(effort) = request.effort.as_deref() {
            if ["low", "medium", "high", "xhigh", "max"].contains(&effort) {
                args.extend(["--effort".to_owned(), effort.to_owned()]);
            }
        }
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
        let models = parse_models(
            "gemini-4-neon-high  Gemini 4 Neon (High)\ngemini-4-neon-low\tGemini 4 Neon (Low)\n",
        )
        .unwrap();
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].id, "gemini-4-neon-high");
        assert_eq!(models[0].tier, Tier::Expert);
        assert_eq!(models[1].id, "gemini-4-neon-low");
        assert_eq!(models[1].display_name, "Gemini 4 Neon (Low)");
    }

    #[test]
    fn normalizes_json_envelope_with_usage() {
        let request = AgentRequest {
            schema_version: SCHEMA_VERSION,
            run_id: "r1".into(),
            task_id: "t1".into(),
            role: Role::Reviewer,
            model: "gemini-4-neon-low".into(),
            effort: None,
            permission: Permission::ProviderNativeReview,
            workspace: std::env::temp_dir(),
            prompt: "Reply OK".into(),
            timeout_seconds: 30,
        };
        let output = process::Output {
            success: true,
            stdout: r#"{"conversation_id":"conv-1","status":"SUCCESS","response":"OK\n","usage":{"input_tokens":100,"output_tokens":12}}"#.into(),
            stderr: String::new(),
            elapsed_ms: 42,
        };
        let result = normalize(output, &request).unwrap();
        assert_eq!(result.session_id.as_deref(), Some("conv-1"));
        assert_eq!(result.input_tokens, Some(100));
        assert_eq!(result.output_tokens, Some(12));
    }

    #[test]
    fn manual_default_is_explicit() {
        assert!(Antigravity.manual_by_default());
        assert!(!Antigravity
            .permissions()
            .contains(&Permission::WorkspaceWrite));
    }
}
