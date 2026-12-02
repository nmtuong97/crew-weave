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

fn is_terminal_envelope(value: &Value) -> bool {
    value.is_object()
        && (value.get("type").and_then(Value::as_str) == Some("result")
            || value.get("result").is_some()
            || value.get("response").is_some()
            || value.get("is_error").is_some()
            || value.get("error").is_some())
}

fn is_documented_notice_line(line: &str) -> bool {
    line.starts_with("Skill command '") && line.contains("' was renamed to '")
}

fn parse_result_json(stdout: &str) -> AgentOutcome<Value> {
    if let Ok(value) = serde_json::from_str::<Value>(stdout) {
        return if is_terminal_envelope(&value) {
            Ok(value)
        } else {
            Err(invalid_output())
        };
    }
    let mut matches = Vec::new();
    for line in stdout.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line.starts_with('{') && line.ends_with('}') {
            let value = serde_json::from_str::<Value>(line).map_err(|_| invalid_output())?;
            if is_terminal_envelope(&value) {
                matches.push(value);
            } else {
                return Err(invalid_output());
            }
        } else if !is_documented_notice_line(line) {
            return Err(invalid_output());
        }
    }
    if matches.len() == 1 {
        Ok(matches.remove(0))
    } else {
        // Reject missing, duplicate, or conflicting terminal envelopes.
        Err(invalid_output())
    }
}

fn normalize(output: process::Output, request: &AgentRequest) -> AgentOutcome<AgentResult> {
    let output = checked(output)?;
    let value = parse_result_json(&output.stdout)?;
    if let Some(v) = value.get("is_error") {
        if !v.is_boolean() {
            return Err(invalid_output());
        }
    }
    if let Some(v) = value.get("subtype") {
        if !v.is_string() {
            return Err(invalid_output());
        }
    }
    if let Some(v) = value.get("status") {
        if !v.is_string() {
            return Err(invalid_output());
        }
    }
    if value.get("is_error").and_then(Value::as_bool) == Some(true)
        || value.get("error").is_some_and(|error| !error.is_null())
        || value
            .get("subtype")
            .and_then(Value::as_str)
            .is_some_and(|subtype| subtype != "success")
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
    if let Some(m) = value.get("model") {
        let Some(m_str) = m.as_str() else {
            return Err(invalid_output());
        };
        if !valid_model_id(m_str) {
            return Err(invalid_output());
        }
    }
    if let Some(u) = value.get("usage") {
        if !u.is_object() {
            return Err(invalid_output());
        }
        if let Some(inp) = u.get("input_tokens") {
            if !inp.is_u64() {
                return Err(invalid_output());
            }
        }
        if let Some(outp) = u.get("output_tokens") {
            if !outp.is_u64() {
                return Err(invalid_output());
            }
        }
    }
    let mut result = make_result("qoder", request, text, output.elapsed_ms)?;
    result.session_id = value
        .get("session_id")
        .and_then(Value::as_str)
        .map(str::to_owned);
    result.attested_model = value
        .get("model")
        .and_then(Value::as_str)
        .filter(|id| valid_model_id(id))
        .map(str::to_owned);
    result.input_tokens = value.pointer("/usage/input_tokens").and_then(Value::as_u64);
    result.output_tokens = value
        .pointer("/usage/output_tokens")
        .and_then(Value::as_u64);
    match (result.input_tokens, result.output_tokens) {
        (Some(0), Some(0)) => {
            result.usage_valid = false;
            result.usage_provenance = Some("qoder_reported_zero_unmeasured".to_owned());
        }
        (Some(i), Some(o)) if i > 0 || o > 0 => {
            result.usage_valid = true;
            result.usage_provenance = Some("qoder_cli_usage".to_owned());
        }
        (Some(i), None) | (None, Some(i)) if i > 0 => {
            result.usage_valid = true;
            result.usage_provenance = Some("qoder_partial_usage".to_owned());
        }
        _ => {
            result.usage_valid = false;
            result.usage_provenance = None;
        }
    }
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

    #[test]
    fn normalizes_json_after_skill_notice_line() {
        let request = AgentRequest {
            schema_version: SCHEMA_VERSION,
            run_id: "r1".into(),
            task_id: "t1".into(),
            role: Role::Manager,
            model: "DeepSeek-V4-Pro".into(),
            effort: None,
            permission: Permission::ProviderNativeReview,
            workspace: std::env::temp_dir(),
            prompt: "Reply OK".into(),
            timeout_seconds: 30,
        };
        let output = process::Output {
            success: true,
            stdout: "Skill command '/status' was renamed to '/status1' because it conflicts with built-in command.\n{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"OK\",\"usage\":{\"input_tokens\":10,\"output_tokens\":2},\"session_id\":\"sess-1\"}\n".into(),
            stderr: String::new(),
            elapsed_ms: 100,
        };
        let result = normalize(output, &request).unwrap();
        assert_eq!(result.response, "OK");
        assert_eq!(result.session_id.as_deref(), Some("sess-1"));
        assert_eq!(result.input_tokens, Some(10));
        assert_eq!(result.output_tokens, Some(2));
    }

    #[test]
    fn rejects_invalid_or_error_json_envelope() {
        let request = AgentRequest {
            schema_version: SCHEMA_VERSION,
            run_id: "r1".into(),
            task_id: "t1".into(),
            role: Role::Manager,
            model: "DeepSeek-V4-Pro".into(),
            effort: None,
            permission: Permission::ProviderNativeReview,
            workspace: std::env::temp_dir(),
            prompt: "Reply OK".into(),
            timeout_seconds: 30,
        };
        let bad = process::Output {
            success: true,
            stdout: "not json".into(),
            stderr: String::new(),
            elapsed_ms: 10,
        };
        assert_eq!(
            normalize(bad, &request).unwrap_err().kind,
            ErrorKind::InvalidOutput
        );

        let err_env = process::Output {
            success: true,
            stdout:
                r#"{"type":"result","subtype":"error","is_error":true,"result":"429 rate limit"}"#
                    .into(),
            stderr: String::new(),
            elapsed_ms: 10,
        };
        assert_eq!(
            normalize(err_env, &request).unwrap_err().kind,
            ErrorKind::QuotaExhausted
        );

        let dup_env = process::Output {
            success: true,
            stdout: "{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"OK\"}\n{\"type\":\"result\",\"subtype\":\"error\",\"is_error\":true,\"result\":\"failed\"}\n".into(),
            stderr: String::new(),
            elapsed_ms: 10,
        };
        assert_eq!(
            normalize(dup_env, &request).unwrap_err().kind,
            ErrorKind::InvalidOutput
        );

        let contradictory = process::Output {
            success: true,
            stdout: r#"{"type":"result","subtype":"success","is_error":true,"result":"OK"}"#.into(),
            stderr: String::new(),
            elapsed_ms: 10,
        };
        assert_eq!(
            normalize(contradictory, &request).unwrap_err().kind,
            ErrorKind::Failed
        );

        let zero_usage = process::Output {
            success: true,
            stdout: r#"{"type":"result","subtype":"success","is_error":false,"result":"OK","usage":{"input_tokens":0,"output_tokens":0}}"#.into(),
            stderr: String::new(),
            elapsed_ms: 10,
        };
        let zero_res = normalize(zero_usage, &request).unwrap();
        assert!(!zero_res.usage_valid);
        assert_eq!(
            zero_res.usage_provenance.as_deref(),
            Some("qoder_reported_zero_unmeasured")
        );

        // Truncated JSON, missing result, wrong field types, empty response, unexpected line, partial usage, attested model.
        for bad_stdout in [
            r#"{"type":"result","subtype":"success""#,
            r#"{"type":"result","subtype":"success","is_error":false}"#,
            r#"{"type":"result","subtype":"success","is_error":"false","result":"OK"}"#,
            r#"{"type":"result","subtype":"success","is_error":false,"result":"   "}"#,
            "Unexpected random stdout line\n{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"OK\"}\n",
            r#"{"type":"result","subtype":"success","is_error":false,"result":"OK","usage":{"input_tokens":"bad"}}"#,
            r#"{"type":"result","subtype":"success","is_error":false,"result":"OK","model":"--bad"}"#,
        ] {
            let out = process::Output {
                success: true,
                stdout: bad_stdout.into(),
                stderr: String::new(),
                elapsed_ms: 10,
            };
            assert_eq!(
                normalize(out, &request).unwrap_err().kind,
                ErrorKind::InvalidOutput,
                "expected InvalidOutput for {bad_stdout}"
            );
        }

        let partial = process::Output {
            success: true,
            stdout: r#"{"type":"result","subtype":"success","is_error":false,"result":"OK","model":"OtherModel","usage":{"input_tokens":42}}"#.into(),
            stderr: String::new(),
            elapsed_ms: 10,
        };
        let partial_res = normalize(partial, &request).unwrap();
        assert!(partial_res.usage_valid);
        assert_eq!(
            partial_res.usage_provenance.as_deref(),
            Some("qoder_partial_usage")
        );
        assert_eq!(partial_res.attested_model.as_deref(), Some("OtherModel"));
    }
}
