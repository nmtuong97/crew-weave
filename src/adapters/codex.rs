use super::*;
use serde_json::json;
use std::io::{BufRead, BufReader, Write};
use std::process::Stdio;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Instant;

pub struct Codex;

fn rpc_read(rx: &Receiver<Value>, id: u64, deadline: Instant) -> AgentOutcome<Value> {
    loop {
        let response = rx
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_| AgentError::new(ErrorKind::Timeout, "app-server response missing"))?;
        if response.get("id").and_then(Value::as_u64) != Some(id) {
            continue;
        }
        if response.get("error").is_some() {
            return Err(process::classify_failure(&response.to_string()));
        }
        return response.get("result").cloned().ok_or_else(invalid_output);
    }
}

fn rpc_send(writer: &mut impl Write, request: &Value) -> AgentOutcome<()> {
    writeln!(writer, "{request}")
        .and_then(|_| writer.flush())
        .map_err(|_| AgentError::new(ErrorKind::Failed, "app-server input failed"))
}

fn parse_usage(value: &Value, observed_at: u64) -> Option<UsageSnapshot> {
    let limits = value.get("rateLimits")?;
    let bucket = limits
        .get("limitId")
        .and_then(Value::as_str)
        .unwrap_or("default");
    if !valid_model_id(bucket) {
        return None;
    }
    let windows: Vec<UsageWindow> = ["primary", "secondary"]
        .into_iter()
        .filter_map(|name| {
            let window = limits.get(name)?;
            let percent = window.get("usedPercent")?.as_f64()?;
            if !(0.0..=1000.0).contains(&percent) {
                return None;
            }
            Some(UsageWindow {
                bucket: bucket.to_owned(),
                window: name.to_owned(),
                used_percent: percent,
                duration_minutes: window.get("windowDurationMins").and_then(Value::as_u64),
                resets_at: window.get("resetsAt").and_then(Value::as_u64),
            })
        })
        .collect();
    if windows.is_empty() {
        None
    } else {
        Some(UsageSnapshot {
            source: "codex app-server account/rateLimits/read".into(),
            observed_at,
            windows,
        })
    }
}

fn list_via_app_server(exe: &Executable, cwd: &Path) -> AgentOutcome<ModelMetadata> {
    let mut child = process::command(&exe.path, cwd)
        .arg("app-server")
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| AgentError::new(ErrorKind::Unavailable, "app-server unavailable"))?;
    let result = (|| {
        let mut writer = child.stdin.take().ok_or_else(invalid_output)?;
        let stdout = child.stdout.take().ok_or_else(invalid_output)?;
        let (tx, rx) = mpsc::sync_channel(64);
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().take(4096) {
                let Ok(line) = line else { break };
                if line.len() > process::OUTPUT_LIMIT {
                    break;
                }
                if let Ok(value) = serde_json::from_str::<Value>(&line) {
                    if tx.send(value).is_err() {
                        break;
                    }
                }
            }
        });
        let deadline = Instant::now() + Duration::from_secs(25);
        rpc_send(
            &mut writer,
            &json!({"method":"initialize","id":1,"params":{
                "clientInfo":{"name":"crewweave","title":"CrewWeave","version":env!("CARGO_PKG_VERSION")}
            }}),
        )?;
        rpc_read(&rx, 1, deadline)?;
        rpc_send(&mut writer, &json!({"method":"initialized"}))?;
        let mut models = Vec::new();
        let mut cursor = None::<String>;
        for id in 2..=21 {
            rpc_send(
                &mut writer,
                &json!({"method":"model/list","id":id,"params":{
                    "limit":50,"includeHidden":false,"cursor":cursor
                }}),
            )?;
            let page = rpc_read(&rx, id, deadline)?;
            models.extend(json_models(&page, "codex app-server model/list"));
            cursor = page
                .get("nextCursor")
                .and_then(Value::as_str)
                .map(str::to_owned);
            if cursor.is_none() {
                let models = nonempty_models(models)?;
                // Metadata only; do not read account identities, reset-credit IDs,
                // credentials, or call any mutation/reset API.
                let usage = rpc_send(
                    &mut writer,
                    &json!({"method":"account/rateLimits/read","id":22}),
                )
                .and_then(|_| rpc_read(&rx, 22, Instant::now() + Duration::from_secs(5)))
                .ok()
                .and_then(|value| parse_usage(&value, crate::discovery::now()));
                return Ok(ModelMetadata { models, usage });
            }
        }
        Err(AgentError::new(
            ErrorKind::InvalidOutput,
            "model list pagination limit reached",
        ))
    })();
    process::terminate(&mut child);
    result
}

fn normalize(output: process::Output, request: &AgentRequest) -> AgentOutcome<AgentResult> {
    let output = checked(output)?;
    let mut complete = false;
    let mut response = None;
    let mut session = None;
    let mut input_tokens = None;
    let mut output_tokens = None;
    for line in output.stdout.lines().filter(|line| !line.trim().is_empty()) {
        let event: Value = serde_json::from_str(line).map_err(|_| invalid_output())?;
        match event.get("type").and_then(Value::as_str) {
            Some("thread.started") => {
                session = event
                    .get("thread_id")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
            }
            Some("turn.completed") => {
                complete = true;
                input_tokens = event.pointer("/usage/input_tokens").and_then(Value::as_u64);
                output_tokens = event
                    .pointer("/usage/output_tokens")
                    .and_then(Value::as_u64);
            }
            Some("turn.failed" | "error") => {
                return Err(process::classify_failure(&event.to_string()))
            }
            Some("item.completed")
                if event.pointer("/item/type").and_then(Value::as_str) == Some("agent_message") =>
            {
                response = event
                    .pointer("/item/text")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
            }
            _ => {}
        }
    }
    if !complete {
        return Err(invalid_output());
    }
    let mut result = make_result(
        "codex",
        request,
        &response.ok_or_else(invalid_output)?,
        output.elapsed_ms,
    )?;
    result.session_id = session;
    result.input_tokens = input_tokens;
    result.output_tokens = output_tokens;
    Ok(result)
}

impl AgentAdapter for Codex {
    fn id(&self) -> &'static str {
        "codex"
    }

    fn executables(&self) -> &'static [&'static str] {
        &["codex"]
    }

    fn permissions(&self) -> &'static [Permission] {
        &[Permission::ReadOnly, Permission::WorkspaceWrite]
    }

    fn list_models(&self, exe: &Executable, cwd: &Path) -> AgentOutcome<Vec<Model>> {
        list_via_app_server(exe, cwd).map(|metadata| metadata.models)
    }

    fn inspect(&self, exe: &Executable, cwd: &Path) -> AgentOutcome<ModelMetadata> {
        list_via_app_server(exe, cwd)
    }

    fn execute(&self, exe: &Executable, request: &AgentRequest) -> AgentOutcome<AgentResult> {
        validate_request(self, request)?;
        let sandbox = match request.permission {
            Permission::ReadOnly => "read-only",
            Permission::WorkspaceWrite => "workspace-write",
            Permission::ProviderNativeReview => {
                return Err(AgentError::new(
                    ErrorKind::PolicyDenied,
                    "unsupported permission",
                ))
            }
        };
        let mut args = vec![
            "-a".to_owned(),
            "never".to_owned(),
            "exec".to_owned(),
            "--json".to_owned(),
            "--sandbox".to_owned(),
            sandbox.to_owned(),
            "--skip-git-repo-check".to_owned(),
            "--ephemeral".to_owned(),
            "--model".to_owned(),
            request.model.clone(),
        ];
        if let Some(effort) = &request.effort {
            args.extend([
                "-c".to_owned(),
                format!("model_reasoning_effort=\"{effort}\""),
            ]);
        }
        args.push("-".to_owned());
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
    use crate::contracts::Role;

    #[test]
    fn quota_snapshot_is_bounded_and_does_not_capture_credit_ids() {
        let fixture = json!({"rateLimits":{"limitId":"codex","primary":{
            "usedPercent":91.5,"windowDurationMins":300,"resetsAt":12345
        },"secondary":null},"rateLimitResetCredits":{"credits":[{"id":"secret-id"}]}});
        let usage = parse_usage(&fixture, 100).expect("quota fixture");
        assert_eq!(usage.windows[0].used_percent, 91.5);
        assert_eq!(usage.windows[0].resets_at, Some(12345));
        assert!(!serde_json::to_string(&usage).unwrap().contains("secret-id"));
        assert!(parse_usage(&json!({}), 100).is_none());
    }

    fn request() -> AgentRequest {
        AgentRequest {
            schema_version: SCHEMA_VERSION,
            run_id: "run".into(),
            task_id: "plan".into(),
            role: Role::Manager,
            workspace: std::path::PathBuf::new(),
            prompt: "test".into(),
            model: "fixture-model".into(),
            effort: None,
            permission: Permission::ReadOnly,
            timeout_seconds: 10,
        }
    }

    #[test]
    fn normalizes_jsonl_fixture() {
        let output = process::Output {
            success: true,
            stdout: concat!(
                "{\"type\":\"thread.started\",\"thread_id\":\"fixture\"}\n",
                "{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"report\"}}\n",
                "{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":12,\"output_tokens\":3}}\n"
            ).into(),
            stderr: String::new(), elapsed_ms: 1,
        };
        let result = normalize(output, &request()).expect("valid fixture");
        assert_eq!(result.response, "report");
        assert_eq!(result.input_tokens, Some(12));
    }

    #[test]
    fn exit_zero_without_completed_turn_is_not_success() {
        let output = process::Output {
            success: true,
            stdout: "{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"partial\"}}".into(),
            stderr: String::new(), elapsed_ms: 1,
        };
        assert_eq!(
            normalize(output, &request()).unwrap_err().kind,
            ErrorKind::InvalidOutput
        );
    }
}
