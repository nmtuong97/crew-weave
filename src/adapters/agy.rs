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

// Inspect a user-supplied envelope without emitting conversation IDs, prompts,
// response text, raw diagnostics or provider error strings.
fn diagnose(bytes: &[u8]) -> ResponseDiagnostic {
    let mut result = ResponseDiagnostic {
        encoding: "utf-8".into(),
        output_bytes: bytes.len(),
        terminal_status: None,
        response_bytes: None,
        input_tokens: None,
        output_tokens: None,
        error: None,
    };
    let parsed = (|| -> AgentOutcome<()> {
        if bytes.len() > process::OUTPUT_LIMIT {
            return Err(AgentError::new(
                ErrorKind::InvalidOutput,
                "output exceeds diagnostic byte limit",
            ));
        }
        let text = if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
            let little = bytes.starts_with(&[0xff, 0xfe]);
            result.encoding = if little { "utf-16le" } else { "utf-16be" }.into();
            let (pairs, remainder) = bytes[2..].as_chunks::<2>();
            if !remainder.is_empty() {
                return Err(AgentError::new(
                    ErrorKind::InvalidOutput,
                    "incomplete UTF-16 code unit",
                ));
            }
            let units = pairs
                .iter()
                .map(|&pair| {
                    if little {
                        u16::from_le_bytes(pair)
                    } else {
                        u16::from_be_bytes(pair)
                    }
                })
                .collect::<Vec<_>>();
            String::from_utf16(&units)
                .map_err(|_| AgentError::new(ErrorKind::InvalidOutput, "invalid UTF-16 output"))?
        } else {
            let body = if let Some(body) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
                result.encoding = "utf-8-bom".into();
                body
            } else {
                bytes
            };
            std::str::from_utf8(body)
                .map_err(|_| AgentError::new(ErrorKind::InvalidOutput, "invalid UTF-8 output"))?
                .to_owned()
        };
        if text.trim().is_empty() {
            return Err(AgentError::new(ErrorKind::InvalidOutput, "empty stdout"));
        }
        let value: Value = serde_json::from_str(&text).map_err(|error| {
            AgentError::new(
                ErrorKind::InvalidOutput,
                format!(
                    "invalid single JSON envelope at line {}, column {}",
                    error.line(),
                    error.column()
                ),
            )
        })?;
        let status = value.get("status").and_then(Value::as_str).ok_or_else(|| {
            AgentError::new(
                ErrorKind::InvalidOutput,
                "missing or non-string terminal status",
            )
        })?;
        if ![
            "SUCCESS",
            "ERROR",
            "CANCELED",
            "INTERRUPTED",
            "INVALID",
            "WAITING",
            "RUNNING",
        ]
        .contains(&status)
        {
            return Err(AgentError::new(
                ErrorKind::InvalidOutput,
                "unrecognized terminal status",
            ));
        }
        result.terminal_status = Some(status.to_owned());
        result.input_tokens = value.pointer("/usage/input_tokens").and_then(Value::as_u64);
        result.output_tokens = value
            .pointer("/usage/output_tokens")
            .and_then(Value::as_u64);
        result.response_bytes = value.get("response").and_then(Value::as_str).map(str::len);
        match status {
            "SUCCESS" => {
                let response = value
                    .get("response")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        AgentError::new(
                            ErrorKind::InvalidOutput,
                            "SUCCESS without a string response",
                        )
                    })?;
                if response.trim().is_empty() || response.len() > 1024 * 1024 {
                    return Err(AgentError::new(
                        ErrorKind::InvalidOutput,
                        "SUCCESS with empty or oversized response",
                    ));
                }
                Ok(())
            }
            "ERROR" => Err(process::classify_failure(
                value
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            )),
            "WAITING" => Err(AgentError::new(
                ErrorKind::PolicyDenied,
                "provider waiting for input or approval",
            )),
            "RUNNING" => Err(AgentError::new(
                ErrorKind::InvalidOutput,
                "provider did not reach a terminal result",
            )),
            "CANCELED" | "INTERRUPTED" => Err(AgentError::new(
                ErrorKind::Failed,
                "provider run canceled or interrupted",
            )),
            _ => Err(AgentError::new(
                ErrorKind::InvalidOutput,
                "provider returned invalid state",
            )),
        }
    })();
    result.error = parsed.err();
    result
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

    fn human_handoff_only(&self) -> bool {
        true
    }

    fn diagnose_response(&self, bytes: &[u8]) -> AgentOutcome<ResponseDiagnostic> {
        Ok(diagnose(bytes))
    }

    fn list_models(&self, exe: &Executable, cwd: &Path) -> AgentOutcome<Vec<Model>> {
        parse_models(&list_command(exe, cwd, &["models"])?)
    }

    fn execute(&self, _exe: &Executable, _request: &AgentRequest) -> AgentOutcome<AgentResult> {
        // Official FAQ variants are inconsistent about consumer-plan orchestration.
        // Keep this adapter discovery/advisory-only until scope is unambiguously authorized.
        Err(AgentError::new(
            ErrorKind::PolicyDenied,
            "Antigravity requires direct human handoff; no automatic CLI invocation",
        ))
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
    fn offline_diagnostics_report_shape_and_usage_without_private_text() {
        let bytes = br#"{"conversation_id":"private-id","status":"SUCCESS","response":"private text","usage":{"input_tokens":100,"output_tokens":12}}"#;
        let result = diagnose(bytes);
        assert!(result.error.is_none());
        assert_eq!(result.input_tokens, Some(100));
        assert_eq!(result.output_tokens, Some(12));
        assert_eq!(result.response_bytes, Some(12));
        let json = serde_json::to_string(&result).unwrap();
        assert!(!json.contains("private-id"));
        assert!(!json.contains("private text"));
    }

    #[test]
    fn diagnostics_handle_powershell_encoding_and_fail_closed() {
        let mut bytes = vec![0xff, 0xfe];
        bytes.extend(
            r#"{"status":"SUCCESS","response":"OK"}"#
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        );
        let result = diagnose(&bytes);
        assert!(result.error.is_none());
        assert_eq!(result.encoding, "utf-16le");
        assert_eq!(diagnose(b"").error.unwrap().kind, ErrorKind::InvalidOutput);
        assert_eq!(
            diagnose(br#"{"status":"SUCCESS","response":""}"#)
                .error
                .unwrap()
                .kind,
            ErrorKind::InvalidOutput
        );
        assert_eq!(
            diagnose(br#"{"status":"ERROR","error":"rate limit private-id"}"#)
                .error
                .unwrap()
                .kind,
            ErrorKind::QuotaExhausted
        );
        assert_eq!(
            diagnose(br#"{"status":"WAITING"}"#).error.unwrap().kind,
            ErrorKind::PolicyDenied
        );
        assert!(diagnose(b"banner\n{}").error.is_some());
    }

    #[test]
    fn manual_default_is_explicit() {
        assert!(Antigravity.manual_by_default());
        assert!(Antigravity.human_handoff_only());
        assert!(!Antigravity
            .permissions()
            .contains(&Permission::WorkspaceWrite));
    }
}
