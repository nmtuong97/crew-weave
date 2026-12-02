use super::*;

pub struct Qoder;

fn parse_models(text: &str) -> AgentOutcome<Vec<Model>> {
    if let Ok(value) = serde_json::from_str::<Value>(text) {
        return nonempty_models(json_models(&value, "qoder --list-models"));
    }
    // Accept recognizable IDs only, not prose, headings or arbitrary login output.
    let models = text
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let id = line.split_whitespace().next()?;
            let lower = id.to_ascii_lowercase();
            let known_tier = [
                "auto",
                "efficient",
                "fast",
                "performance",
                "ultimate",
                "sonus",
                "cantus",
            ]
            .contains(&lower.as_str());
            let known_prefix = [
                "gpt-",
                "claude-",
                "gemini-",
                "qwen",
                "deepseek-",
                "qoder-",
                "kimi-",
                "glm-",
                "step-",
                "minimax-",
            ]
            .iter()
            .any(|prefix| lower.starts_with(prefix));
            if !known_tier && !known_prefix {
                return None;
            }
            model(id, line, vec![], "qoder --list-models")
        })
        .collect();
    nonempty_models(models)
}

fn normalize(output: process::Output, request: &AgentRequest) -> AgentOutcome<AgentResult> {
    let output = checked(output)?;
    let value: Value = serde_json::from_str(&output.stdout).map_err(|_| invalid_output())?;
    if value.get("is_error").and_then(Value::as_bool) == Some(true)
        || value.get("error").is_some_and(|error| !error.is_null())
        || value
            .get("status")
            .and_then(Value::as_str)
            .is_some_and(|status| !["success", "SUCCESS", "completed"].contains(&status))
    {
        return Err(process::classify_failure(&value.to_string()));
    }
    let text = value
        .get("result")
        .or_else(|| value.get("response"))
        .and_then(Value::as_str)
        .ok_or_else(invalid_output)?;
    let mut result = make_result("qoder", request, text, output.elapsed_ms)?;
    result.session_id = value
        .get("session_id")
        .and_then(Value::as_str)
        .map(str::to_owned);
    result.input_tokens = value.pointer("/usage/input_tokens").and_then(Value::as_u64);
    result.output_tokens = value
        .pointer("/usage/output_tokens")
        .and_then(Value::as_u64);
    Ok(result)
}

impl AgentAdapter for Qoder {
    fn id(&self) -> &str {
        "qoder"
    }

    fn executables(&self) -> &'static [&'static str] {
        &["qoder", "qodercli"]
    }

    fn permissions(&self) -> &'static [Permission] {
        // Native permissions are not equivalent to a CrewWeave-enforced read-only sandbox.
        &[Permission::ProviderNativeReview]
    }

    fn list_models(&self, exe: &Executable, cwd: &Path) -> AgentOutcome<Vec<Model>> {
        parse_models(&list_command(exe, cwd, &["--list-models"])?)
    }

    fn execute(&self, exe: &Executable, request: &AgentRequest) -> AgentOutcome<AgentResult> {
        validate_request(self, request)?;
        let mut args = vec![
            "-p".to_owned(),
            "--output-format".to_owned(),
            "json".to_owned(),
            "--permission-mode".to_owned(),
            "default".to_owned(),
            "--model".to_owned(),
            request.model.clone(),
        ];
        if let Some(effort) = request.effort.as_deref() {
            args.extend(["--reasoning-effort".to_owned(), effort.to_owned()]);
        }
        normalize(
            process::run(
                &exe.path,
                &request.workspace,
                &args,
                Some(&request.prompt),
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
    fn parses_json_and_known_tier_fixture() {
        assert_eq!(
            parse_models(r#"{"models":[{"id":"efficient"}]}"#).unwrap()[0].id,
            "efficient"
        );
        assert_eq!(
            parse_models("Available models:\nefficient Efficient tier").unwrap()[0].id,
            "efficient"
        );
        let list = parse_models(
            "MODEL\nAuto\nUltimate\nFast\nEfficient\nSonus\nCantus\nQwen4-Max\nStep-5\nKimi-K3.1-Pro\nGLM-5.4\nDeepSeek-V4-Pro\nMiniMax-M3.1-Flash\n",
        )
        .unwrap();
        assert_eq!(list.len(), 12);
        assert!(list.iter().all(|m| m.id != "MODEL"));
        assert!(parse_models("Please sign in first").is_err());
    }
}
