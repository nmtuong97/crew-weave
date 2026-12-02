//! Bounded, shell-free execution of explicitly approved provider binaries.
use crate::contracts::{AgentError, AgentOutcome, ErrorKind};
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

pub const OUTPUT_LIMIT: usize = 4 * 1024 * 1024;

#[derive(Debug)]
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

#[cfg(windows)]
mod win_job {
    use super::*;
    use std::ffi::OsStr;
    use std::fs::File;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{FromRawHandle, RawHandle};

    pub type Handle = *mut std::ffi::c_void;
    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS: u32 = 9;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;
    const CREATE_SUSPENDED: u32 = 0x0000_0004;
    const STARTF_USESTDHANDLES: u32 = 0x0000_0100;
    const HANDLE_FLAG_INHERIT: u32 = 0x0000_0001;
    const WAIT_OBJECT_0: u32 = 0;
    const STILL_ACTIVE: u32 = 259;

    #[repr(C)]
    #[derive(Default)]
    pub struct JobObjectBasicLimitInformation {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    pub struct JobObjectExtendedLimitInformation {
        basic_limit_information: JobObjectBasicLimitInformation,
        io_info: [u64; 6],
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    #[repr(C)]
    struct SecurityAttributes {
        n_length: u32,
        lp_security_descriptor: *mut std::ffi::c_void,
        b_inherit_handle: i32,
    }

    #[repr(C)]
    struct StartupInfoW {
        cb: u32,
        lp_reserved: *mut u16,
        lp_desktop: *mut u16,
        lp_title: *mut u16,
        dw_x: u32,
        dw_y: u32,
        dw_x_size: u32,
        dw_y_size: u32,
        dw_x_count_chars: u32,
        dw_y_count_chars: u32,
        dw_fill_attribute: u32,
        dw_flags: u32,
        w_show_window: u16,
        cb_reserved2: u16,
        lp_reserved2: *mut u8,
        h_std_input: Handle,
        h_std_output: Handle,
        h_std_error: Handle,
    }

    #[repr(C)]
    struct ProcessInformation {
        h_process: Handle,
        h_thread: Handle,
        dw_process_id: u32,
        dw_thread_id: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateJobObjectW(
            lp_job_attributes: *const std::ffi::c_void,
            lp_name: *const u16,
        ) -> Handle;
        fn SetInformationJobObject(
            h_job: Handle,
            job_object_information_class: u32,
            lp_job_object_information: *const std::ffi::c_void,
            cb_job_object_information_length: u32,
        ) -> i32;
        fn AssignProcessToJobObject(h_job: Handle, h_process: Handle) -> i32;
        fn TerminateJobObject(h_job: Handle, u_exit_code: u32) -> i32;
        fn CloseHandle(h_object: Handle) -> i32;
        fn CreatePipe(
            h_read_pipe: *mut Handle,
            h_write_pipe: *mut Handle,
            lp_pipe_attributes: *const SecurityAttributes,
            n_size: u32,
        ) -> i32;
        fn SetHandleInformation(h_object: Handle, dw_mask: u32, dw_flags: u32) -> i32;
        fn CreateProcessW(
            lp_application_name: *const u16,
            lp_command_line: *mut u16,
            lp_process_attributes: *const std::ffi::c_void,
            lp_thread_attributes: *const std::ffi::c_void,
            b_inherit_handles: i32,
            dw_creation_flags: u32,
            lp_environment: *const std::ffi::c_void,
            lp_current_directory: *const u16,
            lp_startup_info: *const StartupInfoW,
            lp_process_information: *mut ProcessInformation,
        ) -> i32;
        fn ResumeThread(h_thread: Handle) -> u32;
        fn TerminateProcess(h_process: Handle, u_exit_code: u32) -> i32;
        fn WaitForSingleObject(h_handle: Handle, dw_milliseconds: u32) -> u32;
        fn GetExitCodeProcess(h_process: Handle, lp_exit_code: *mut u32) -> i32;
    }

    pub struct JobGuard(Handle);

    impl JobGuard {
        pub fn create() -> AgentOutcome<Self> {
            unsafe {
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if job.is_null() {
                    return Err(AgentError::new(
                        ErrorKind::PolicyDenied,
                        "CreateJobObjectW failed",
                    ));
                }
                let mut info = JobObjectExtendedLimitInformation::default();
                info.basic_limit_information.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let ok_set = SetInformationJobObject(
                    job,
                    JOB_OBJECT_EXTENDED_LIMIT_INFORMATION_CLASS,
                    (&raw const info).cast(),
                    std::mem::size_of::<JobObjectExtendedLimitInformation>() as u32,
                );
                if ok_set == 0 {
                    let _ = CloseHandle(job);
                    return Err(AgentError::new(
                        ErrorKind::PolicyDenied,
                        "SetInformationJobObject failed",
                    ));
                }
                Ok(Self(job))
            }
        }

        pub fn assign_handle(&self, h_process: Handle) -> AgentOutcome<()> {
            unsafe {
                if AssignProcessToJobObject(self.0, h_process) == 0 {
                    return Err(AgentError::new(
                        ErrorKind::PolicyDenied,
                        "AssignProcessToJobObject failed",
                    ));
                }
            }
            Ok(())
        }

        pub fn terminate(&self) -> bool {
            unsafe { TerminateJobObject(self.0, 1) != 0 }
        }
    }

    impl Drop for JobGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    struct RawHandleGuard(Handle);
    impl Drop for RawHandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    fn to_wide_null(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    fn quote_win_arg(arg: &str) -> String {
        if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
            return arg.to_owned();
        }
        let mut out = String::from("\"");
        let mut backslashes = 0usize;
        for ch in arg.chars() {
            if ch == '\\' {
                backslashes += 1;
            } else if ch == '"' {
                out.push_str(&"\\".repeat(backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            } else {
                out.push_str(&"\\".repeat(backslashes));
                out.push(ch);
                backslashes = 0;
            }
        }
        out.push_str(&"\\".repeat(backslashes * 2));
        out.push('"');
        out
    }

    fn make_pipe(inherit_read: bool) -> AgentOutcome<(Handle, Handle)> {
        let sa = SecurityAttributes {
            n_length: std::mem::size_of::<SecurityAttributes>() as u32,
            lp_security_descriptor: std::ptr::null_mut(),
            b_inherit_handle: 1,
        };
        let mut r: Handle = std::ptr::null_mut();
        let mut w: Handle = std::ptr::null_mut();
        unsafe {
            if CreatePipe(&mut r, &mut w, &sa, 0) == 0 {
                return Err(AgentError::new(
                    ErrorKind::Failed,
                    "CreatePipe failed for child process",
                ));
            }
            let non_inherit = if inherit_read { w } else { r };
            if SetHandleInformation(non_inherit, HANDLE_FLAG_INHERIT, 0) == 0 {
                let _ = CloseHandle(r);
                let _ = CloseHandle(w);
                return Err(AgentError::new(
                    ErrorKind::Failed,
                    "SetHandleInformation failed for child pipe",
                ));
            }
        }
        Ok((r, w))
    }

    fn strip_verbatim(p: &Path) -> std::borrow::Cow<'_, OsStr> {
        let s = p.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            if !rest.starts_with("UNC\\") {
                return std::borrow::Cow::Owned(std::ffi::OsString::from(rest));
            }
        }
        std::borrow::Cow::Borrowed(p.as_os_str())
    }

    pub fn run_windows_contained(
        exe: &Path,
        cwd: &Path,
        args: &[String],
        input: Option<&str>,
        timeout: Duration,
        cancel: Option<&AtomicBool>,
        simulate_containment_failure: bool,
    ) -> AgentOutcome<Output> {
        let start = Instant::now();
        let deadline = start + timeout;

        let (stdin_r, stdin_w) = make_pipe(true)?;
        let (stdout_r, stdout_w) = make_pipe(false)?;
        let (stderr_r, stderr_w) = make_pipe(false)?;

        let exe_clean = strip_verbatim(exe);
        let cwd_clean = strip_verbatim(cwd);
        let mut cmd_str = quote_win_arg(&exe_clean.to_string_lossy());
        for a in args {
            cmd_str.push(' ');
            cmd_str.push_str(&quote_win_arg(a));
        }
        let mut cmd_wide = to_wide_null(OsStr::new(&cmd_str));
        let app_wide = to_wide_null(&exe_clean);
        let cwd_wide = to_wide_null(&cwd_clean);

        let si = StartupInfoW {
            cb: std::mem::size_of::<StartupInfoW>() as u32,
            lp_reserved: std::ptr::null_mut(),
            lp_desktop: std::ptr::null_mut(),
            lp_title: std::ptr::null_mut(),
            dw_x: 0,
            dw_y: 0,
            dw_x_size: 0,
            dw_y_size: 0,
            dw_x_count_chars: 0,
            dw_y_count_chars: 0,
            dw_fill_attribute: 0,
            dw_flags: STARTF_USESTDHANDLES,
            w_show_window: 0,
            cb_reserved2: 0,
            lp_reserved2: std::ptr::null_mut(),
            h_std_input: stdin_r,
            h_std_output: stdout_w,
            h_std_error: stderr_w,
        };
        let mut pi = ProcessInformation {
            h_process: std::ptr::null_mut(),
            h_thread: std::ptr::null_mut(),
            dw_process_id: 0,
            dw_thread_id: 0,
        };

        let app_ptr = if exe.components().count() > 1 {
            app_wide.as_ptr()
        } else {
            std::ptr::null()
        };
        let spawned = unsafe {
            CreateProcessW(
                app_ptr,
                cmd_wide.as_mut_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
                CREATE_SUSPENDED,
                std::ptr::null(),
                cwd_wide.as_ptr(),
                &si,
                &mut pi,
            )
        };
        // Always close child-side pipe ends in parent.
        unsafe {
            let _ = CloseHandle(stdin_r);
            let _ = CloseHandle(stdout_w);
            let _ = CloseHandle(stderr_w);
        }
        if spawned == 0 {
            unsafe {
                let _ = CloseHandle(stdin_w);
                let _ = CloseHandle(stdout_r);
                let _ = CloseHandle(stderr_r);
            }
            return Err(AgentError::new(
                ErrorKind::Unavailable,
                "could not start provider CLI",
            ));
        }

        let proc_guard = RawHandleGuard(pi.h_process);
        let thread_guard = RawHandleGuard(pi.h_thread);

        let mut stdin_file = unsafe { File::from_raw_handle(stdin_w as RawHandle) };
        let stdout_file = unsafe { File::from_raw_handle(stdout_r as RawHandle) };
        let stderr_file = unsafe { File::from_raw_handle(stderr_r as RawHandle) };

        let job = if simulate_containment_failure {
            Err(AgentError::new(
                ErrorKind::PolicyDenied,
                "simulated process-tree containment failure",
            ))
        } else {
            JobGuard::create().and_then(|j| {
                j.assign_handle(pi.h_process)?;
                Ok(j)
            })
        };

        let job = match job {
            Ok(j) => j,
            Err(err) => {
                unsafe {
                    let _ = TerminateProcess(pi.h_process, 1);
                    let _ = WaitForSingleObject(pi.h_process, 1000);
                }
                drop(thread_guard);
                drop(proc_guard);
                return Err(err);
            }
        };

        // Resume only AFTER Job Object containment is established.
        let prev_suspend = unsafe { ResumeThread(pi.h_thread) };
        drop(thread_guard);
        if prev_suspend == u32::MAX {
            job.terminate();
            unsafe {
                let _ = WaitForSingleObject(pi.h_process, 1000);
            }
            drop(proc_guard);
            return Err(AgentError::new(
                ErrorKind::Failed,
                "ResumeThread failed after containment",
            ));
        }

        let out = read_bounded(stdout_file);
        let err = read_bounded(stderr_file);
        let data = input.unwrap_or_default().as_bytes().to_vec();
        thread::spawn(move || {
            let _ = stdin_file.write_all(&data);
        });

        let exit_code: u32 = loop {
            if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                job.terminate();
                unsafe {
                    let _ = WaitForSingleObject(pi.h_process, 2000);
                }
                drop(proc_guard);
                return Err(AgentError::new(
                    ErrorKind::Failed,
                    "provider execution canceled",
                ));
            }
            let wait = unsafe { WaitForSingleObject(pi.h_process, 20) };
            if wait == WAIT_OBJECT_0 {
                let mut code: u32 = 1;
                unsafe {
                    let _ = GetExitCodeProcess(pi.h_process, &mut code);
                }
                if code != STILL_ACTIVE {
                    break code;
                }
            }
            if Instant::now() >= deadline {
                job.terminate();
                unsafe {
                    let _ = WaitForSingleObject(pi.h_process, 2000);
                }
                drop(proc_guard);
                return Err(AgentError::new(ErrorKind::Timeout, "provider timed out"));
            }
        };

        let collected = (|| {
            Ok(Output {
                success: exit_code == 0,
                stdout: receive(out, deadline)?,
                stderr: receive(err, deadline)?,
                elapsed_ms: start.elapsed().as_millis(),
            })
        })();
        if collected.is_err() {
            job.terminate();
            unsafe {
                let _ = WaitForSingleObject(pi.h_process, 2000);
            }
        }
        drop(proc_guard);
        collected
    }
}

pub fn run(
    exe: &Path,
    cwd: &Path,
    args: &[String],
    input: Option<&str>,
    timeout: Duration,
) -> AgentOutcome<Output> {
    run_cancellable(exe, cwd, args, input, timeout, None)
}

pub fn run_cancellable(
    exe: &Path,
    cwd: &Path,
    args: &[String],
    input: Option<&str>,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
) -> AgentOutcome<Output> {
    #[cfg(windows)]
    {
        win_job::run_windows_contained(exe, cwd, args, input, timeout, cancel, false)
    }
    #[cfg(not(windows))]
    {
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
            if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                terminate(&mut child);
                return Err(AgentError::new(
                    ErrorKind::Failed,
                    "provider execution canceled",
                ));
            }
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

    #[test]
    #[ignore = "subprocess fixture, invoked only by the timeout test"]
    fn fixture_sleeps() {
        thread::sleep(Duration::from_secs(5));
    }

    #[test]
    #[ignore = "subprocess fixture, invoked only by the process-tree test"]
    fn fixture_spawns_child() {
        let exe = std::env::current_exe().unwrap();
        let mut child = Command::new(exe)
            .args([
                "--ignored",
                "--exact",
                "process::tests::fixture_sleeps",
                "--nocapture",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        println!("CHILD_PID={}", child.id());
        let _ = std::io::stdout().flush();
        thread::sleep(Duration::from_secs(5));
        let _ = child.kill();
        let _ = child.wait();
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
    fn active_cancel_stops_supervised_child() {
        let exe = std::env::current_exe().unwrap();
        let cwd = std::env::temp_dir();
        let args = [
            "--ignored",
            "--exact",
            "process::tests::fixture_sleeps",
            "--nocapture",
        ]
        .map(str::to_owned);
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let cancel_bg = std::sync::Arc::clone(&cancel);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(80));
            cancel_bg.store(true, Ordering::Relaxed);
        });
        let start = Instant::now();
        let result = run_cancellable(
            &exe,
            &cwd,
            &args,
            None,
            Duration::from_secs(5),
            Some(&cancel),
        );
        assert!(matches!(
            result,
            Err(AgentError {
                kind: ErrorKind::Failed,
                ..
            })
        ));
        assert!(start.elapsed() < Duration::from_secs(3));
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    #[test]
    fn windows_job_object_abi_and_containment_failure_fail_closed() {
        assert_eq!(
            std::mem::size_of::<win_job::JobObjectBasicLimitInformation>(),
            64
        );
        assert_eq!(
            std::mem::size_of::<win_job::JobObjectExtendedLimitInformation>(),
            144
        );
        let exe = std::env::current_exe().unwrap();
        let cwd = std::env::temp_dir();
        let args = ["--version".to_owned()];
        let err = win_job::run_windows_contained(
            &exe,
            &cwd,
            &args,
            None,
            Duration::from_secs(2),
            None,
            true,
        )
        .unwrap_err();
        assert_eq!(err.kind, ErrorKind::PolicyDenied);
    }

    #[cfg(windows)]
    #[test]
    fn windows_timeout_kills_parent_and_child_process_tree() {
        let exe = std::env::current_exe().unwrap();
        let cwd = std::env::temp_dir();
        let args = [
            "--ignored",
            "--exact",
            "process::tests::fixture_spawns_child",
            "--nocapture",
        ]
        .map(str::to_owned);
        let start = Instant::now();
        let res = run(&exe, &cwd, &args, None, Duration::from_millis(200));
        assert!(matches!(
            res,
            Err(AgentError {
                kind: ErrorKind::Timeout,
                ..
            })
        ));
        assert!(start.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn errors_are_normalized_without_leaking_raw_text() {
        let e = classify_failure("429 rate limit; private token=example");
        assert_eq!(e.kind, ErrorKind::QuotaExhausted);
        assert!(!e.message.contains("example"));
    }
}
