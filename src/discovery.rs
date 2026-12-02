//! Bounded device inventory; discovery never executes unknown candidates.
use crate::adapters::Registry;
use crate::contracts::*;
use crate::process;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn fingerprint(path: &Path) -> std::io::Result<Executable> {
    let path = path.canonicalize()?;
    let metadata = fs::metadata(&path)?;
    if !metadata.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "not a file",
        ));
    }
    Ok(Executable {
        path,
        bytes: metadata.len(),
        modified_ns: metadata
            .modified()?
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
    })
}

fn executable_file(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        metadata.is_file()
    }
}

fn search_dirs(project: &Path) -> Vec<PathBuf> {
    let mut candidates = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default();
    for home in ["HOME", "USERPROFILE"]
        .into_iter()
        .filter_map(std::env::var_os)
    {
        let home = PathBuf::from(home);
        candidates.extend([
            home.join(".local").join("bin"),
            home.join(".cargo").join("bin"),
            home.join(".npm-global").join("bin"),
            home.join("scoop").join("shims"),
            home.join("AppData").join("Roaming").join("npm"),
            home.join(".qoder").join("bin").join("qodercli"),
        ]);
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(
            PathBuf::from(local)
                .join("Microsoft")
                .join("WinGet")
                .join("Links"),
        );
    }
    #[cfg(unix)]
    candidates.extend(["/usr/local/bin", "/usr/bin", "/opt/homebrew/bin"].map(PathBuf::from));
    let mut seen = BTreeSet::new();
    candidates
        .into_iter()
        .filter(|path| path.is_absolute())
        .filter_map(|path| path.canonicalize().ok())
        // Do not automatically launch executables from the repository under inspection.
        .filter(|path| !path.starts_with(project))
        .filter(|path| seen.insert(path.clone()))
        .take(256)
        .collect()
}

fn names(base: &str) -> Vec<String> {
    #[cfg(windows)]
    {
        vec![
            format!("{base}.exe"),
            format!("{base}.cmd"),
            format!("{base}.bat"),
            format!("{base}.ps1"),
            base.to_owned(),
        ]
    }
    #[cfg(not(windows))]
    {
        vec![base.to_owned()]
    }
}

fn find(dirs: &[PathBuf], candidates: &[&str], project: &Path) -> Option<Executable> {
    let mut fallback = None;
    for dir in dirs {
        for candidate in candidates {
            for name in names(candidate) {
                let path = dir.join(name);
                if executable_file(&path) {
                    if let Ok(exe) = fingerprint(&path) {
                        if !exe.path.starts_with(project) {
                            // Keep a non-launchable shim visible for diagnostics, but
                            // do not let it hide a native CLI later in the search path.
                            if launchable(&exe) {
                                return Some(exe);
                            }
                            if fallback.is_none() {
                                fallback = Some(exe);
                            }
                        }
                    }
                }
            }
        }
    }
    fallback
}

pub fn launchable(exe: &Executable) -> bool {
    #[cfg(windows)]
    {
        // Command scripts are not launched: Windows cmd argument escaping is not
        // equivalent to direct argv. Use a trusted native executable instead.
        exe.path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    }
    #[cfg(not(windows))]
    {
        executable_file(&exe.path)
    }
}

pub fn unchanged(exe: &Executable) -> bool {
    fingerprint(&exe.path).is_ok_and(|actual| actual == *exe)
}

const DISCOVERY_ONLY: &[(&str, &[&str])] = &[
    ("claude", &["claude"]),
    ("gemini", &["gemini"]),
    ("opencode", &["opencode"]),
    ("cursor", &["cursor-agent", "agent"]),
    ("copilot", &["copilot"]),
    ("aider", &["aider"]),
    ("amp", &["amp"]),
    ("cline", &["cline"]),
    ("goose", &["goose"]),
    ("kimi", &["kimi"]),
    ("pi", &["pi"]),
    ("amazon-q", &["q", "kiro-cli"]),
    ("augment", &["auggie"]),
    ("crush", &["crush"]),
];

pub fn scan(
    registry: &Registry,
    project: &Path,
    probe_ids: &[String],
    custom: &[(String, PathBuf)],
    disabled: &[String],
) -> Inventory {
    let dirs = search_dirs(project);
    let mut providers = Vec::new();
    for adapter in registry.entries() {
        let id = adapter.id();
        if disabled.iter().any(|item| item == id) {
            continue;
        }
        let exe = custom
            .iter()
            .find(|(name, _)| name == id)
            .and_then(|(_, path)| fingerprint(path).ok())
            .filter(|exe| !exe.path.starts_with(project));
        // An explicit invalid path must not silently fall back to a different executable.
        let exe = if let Some(explicit) = adapter.explicit_executable() {
            Some(explicit.clone())
        } else if custom.iter().any(|(name, _)| name == id) {
            exe
        } else {
            find(&dirs, adapter.executables(), project)
        };
        let Some(exe) = exe else { continue };
        let mut provider = Provider {
            id: id.to_owned(),
            executable: exe,
            status: DiscoveryStatus::Detected,
            version: None,
            models: vec![],
            permissions: adapter.permissions().to_vec(),
            manual_by_default: adapter.manual_by_default(),
            human_handoff_only: adapter.human_handoff_only(),
            error: None,
            verified_at: None,
            usage: None,
        };
        if probe_ids.iter().any(|item| item == id) {
            let result = (|| {
                if !launchable(&provider.executable) {
                    return Err(AgentError::new(
                        ErrorKind::PolicyDenied,
                        "non-launchable CLI (Windows shims are discovery-only); install the official native CLI or specify a trusted native executable with --path",
                    ));
                }
                if !unchanged(&provider.executable) {
                    return Err(AgentError::new(
                        ErrorKind::PolicyDenied,
                        "executable changed; review its path and rescan",
                    ));
                }
                // Probe from a neutral directory, not the project: avoid project hooks.
                struct ProbeDirectory(PathBuf);
                impl Drop for ProbeDirectory {
                    fn drop(&mut self) {
                        let _ = fs::remove_dir_all(&self.0);
                    }
                }
                let probe_path = std::env::temp_dir()
                    .join(format!("crewweave-probe-{}", crate::store::unique_id()));
                fs::create_dir(&probe_path).map_err(|_| {
                    AgentError::new(
                        ErrorKind::PolicyDenied,
                        "cannot create isolated probe directory",
                    )
                })?;
                let probe_dir = ProbeDirectory(probe_path);
                let cwd = &probe_dir.0;
                let version = process::run(
                    &provider.executable.path,
                    cwd,
                    &["--version".to_owned()],
                    None,
                    Duration::from_secs(10),
                )?;
                if !version.success {
                    return Err(process::classify_failure(&version.stderr));
                }
                let version = version
                    .stdout
                    .lines()
                    .find(|line| !line.trim().is_empty())
                    .ok_or_else(|| {
                        AgentError::new(ErrorKind::InvalidOutput, "empty version output")
                    })?;
                provider.version = Some(version.chars().take(160).collect());
                let metadata = adapter.inspect(&provider.executable, cwd)?;
                if !unchanged(&provider.executable) {
                    return Err(AgentError::new(
                        ErrorKind::PolicyDenied,
                        "executable changed during probe",
                    ));
                }
                provider.models = metadata.models;
                provider.usage = metadata.usage;
                Ok(())
            })();
            match result {
                Ok(()) => {
                    provider.status = DiscoveryStatus::Verified;
                    provider.verified_at = Some(now());
                }
                Err(error) => {
                    provider.status = DiscoveryStatus::Blocked;
                    provider.error = Some(error);
                }
            }
        }
        providers.push(provider);
    }
    for (id, candidates) in DISCOVERY_ONLY {
        if disabled.iter().any(|item| item == id) || registry.by_id(id).is_some() {
            continue;
        }
        if let Some(exe) = find(&dirs, candidates, project) {
            providers.push(Provider {
                id: (*id).to_owned(),
                executable: exe,
                status: DiscoveryStatus::AdapterRequired,
                version: None,
                models: vec![],
                permissions: vec![],
                manual_by_default: true,
                human_handoff_only: true,
                error: None,
                verified_at: None,
                usage: None,
            });
        }
    }
    providers.sort_by(|a, b| a.id.cmp(&b.id));
    Inventory {
        schema_version: SCHEMA_VERSION,
        scanned_at: now(),
        providers,
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn native_executable_is_preferred_to_earlier_windows_shim() {
        let root = std::env::temp_dir().join(format!(
            "crewweave-native-test-{}",
            crate::store::unique_id()
        ));
        fs::create_dir(&root).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(root.clone());
        let shim_dir = root.join("shim");
        let native_dir = root.join("native");
        let project = root.join("project");
        for dir in [&shim_dir, &native_dir, &project] {
            fs::create_dir(dir).unwrap();
        }
        let shim = shim_dir.join("qoder.cmd");
        let native = native_dir.join("qoder.exe");
        fs::write(&shim, b"fixture shim; must never run").unwrap();
        fs::write(&native, b"fixture native; not executed").unwrap();
        let project = project.canonicalize().unwrap();
        let found = find(&[shim_dir.clone(), native_dir], &["qoder"], &project).unwrap();
        assert_eq!(found.path, native.canonicalize().unwrap());
        assert!(launchable(&found));
        let found = find(&[shim_dir], &["qoder"], &project).unwrap();
        assert_eq!(found.path, shim.canonicalize().unwrap());
        assert!(!launchable(&found));
    }
}
