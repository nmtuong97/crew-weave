//! Bounded, shell-free execution of explicitly approved provider binaries.
use crate::contracts::{AgentError, AgentOutcome, ErrorKind};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

pub const OUTPUT_LIMIT: usize = 4 * 1024 * 1024;

pub struct Output {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub elapsed_ms: u128,
}

pub fn command(exe: &Path, cwd: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    cmd
}

pub fn terminate(child: &mut Child) {
    // Best-effort descendant cleanup. A provider is not an OS isolation boundary.
    #[cfg(unix)]
    {
        let group = format!("-{}", child.id());
        let _ = Command::new("/bin/kill")
            .args(["-KILL", &group])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(windows)]
    {
        if let Some(root) = std::env::var_os("SystemRoot") {
            let tool = std::path::PathBuf::from(root)
                .join("System32")
                .join("taskkill.exe");
            let pid = child.id().to_string();
            let _ = Command::new(tool)
                .args(["/PID", &pid, "/T", "/F"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn read_bounded<R: Read + Send + 'static>(reader: R) -> Receiver<AgentOutcome<String>> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = reader
            .take((OUTPUT_LIMIT + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| AgentError::new(ErrorKind::Failed, "provider output read failed"))
            .and_then(|_| {
                if bytes.len() > OUTPUT_LIMIT {
                    Err(AgentError::new(
                        ErrorKind::InvalidOutput,
                        "provider output exceeded limit",
                    ))
                } else {
                    Ok(String::from_utf8_lossy(&bytes).into_owned())
                }
            });
        let _ = sender.send(result);
    });
    receiver
}

fn receive(receiver: Receiver<AgentOutcome<String>>, deadline: Instant) -> AgentOutcome<String> {
    receiver
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .map_err(|_| AgentError::new(ErrorKind::Timeout, "provider output did not close"))?
}

pub fn run(
    exe: &Path,
    cwd: &Path,
    args: &[String],
    input: Option<&str>,
    timeout: Duration,
) -> AgentOutcome<Output> {
    let start = Instant::now();
    let deadline = start + timeout;
    let mut child = command(exe, cwd)
        .args(args)
        .spawn()
        .map_err(|_| AgentError::new(ErrorKind::Unavailable, "could not start provider CLI"))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let stdin = child.stdin.take();
    let (Some(stdout), Some(stderr), Some(mut stdin)) = (stdout, stderr, stdin) else {
        terminate(&mut child);
        return Err(AgentError::new(ErrorKind::Failed, "missing process pipes"));
    };
    let out = read_bounded(stdout);
    let err = read_bounded(stderr);
    let data = input.unwrap_or_default().as_bytes().to_vec();
    thread::spawn(move || {
        let _ = stdin.write_all(&data);
    });

    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(20));
            }
            Ok(None) => {
                terminate(&mut child);
                return Err(AgentError::new(ErrorKind::Timeout, "provider timed out"));
            }
            Err(_) => {
                terminate(&mut child);
                return Err(AgentError::new(ErrorKind::Failed, "process wait failed"));
            }
        }
    };

    let collected = (|| {
        Ok(Output {
            success: status.success(),
            stdout: receive(out, deadline)?,
            stderr: receive(err, deadline)?,
            elapsed_ms: start.elapsed().as_millis(),
        })
    })();
    if collected.is_err() {
        terminate(&mut child);
    }
    collected
}

pub fn classify_failure(text: &str) -> AgentError {
    let lower = text.to_ascii_lowercase();
    let kind = if lower.contains("quota")
        || lower.contains("rate limit")
        || lower.contains("rate_limit")
        || lower.contains("credit exhausted")
        || lower.contains("insufficient credit")
        || lower.contains("429")
    {
        ErrorKind::QuotaExhausted
    } else if lower.contains("unauthenticated")
        || lower.contains("authentication")
        || lower.contains("unauthorized")
        || lower.contains("sign in")
        || lower.contains("login required")
        || lower.contains("401")
    {
        ErrorKind::AuthRequired
    } else if lower.contains("permission denied")
        || lower.contains("policy denied")
        || lower.contains("approval required")
    {
        ErrorKind::PolicyDenied
    } else if lower.contains("timed out") || lower.contains("timeout") {
        ErrorKind::Timeout
    } else if lower.contains("connection reset") || lower.contains("temporarily unavailable") {
        ErrorKind::Transient
    } else {
        ErrorKind::Failed
    };
    // Never persist raw provider logs: they may contain secrets.
    AgentError::new(
        kind,
        "provider reported failure; inspect its official CLI locally",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // The same Rust test binary acts as a deterministic child process. No shell
    // script, provider account or real subscription is needed.
    #[test]
    #[ignore = "subprocess fixture, invoked only by the timeout test"]
    fn fixture_sleeps() {
        thread::sleep(Duration::from_secs(5));
    }

    #[test]
    fn timeout_stops_supervised_child() {
        let exe = std::env::current_exe().unwrap();
        let cwd = std::env::temp_dir();
        let args = [
            "--ignored",
            "--exact",
            "process::tests::fixture_sleeps",
            "--nocapture",
        ]
        .map(str::to_owned);
        let start = Instant::now();
        let result = run(&exe, &cwd, &args, None, Duration::from_millis(100));
        assert!(matches!(
            result,
            Err(AgentError {
                kind: ErrorKind::Timeout,
                ..
            })
        ));
        assert!(start.elapsed() < Duration::from_secs(4));
    }

    #[test]
    fn errors_are_normalized_without_leaking_raw_text() {
        let e = classify_failure("429 rate limit; private token=example");
        assert_eq!(e.kind, ErrorKind::QuotaExhausted);
        assert!(!e.message.contains("example"));
    }
}
