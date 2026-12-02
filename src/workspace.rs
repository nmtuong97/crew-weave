//! Isolated run staging, Windows path containment, typed verifiers, promotion, and rollback.
use crate::contracts::SCHEMA_VERSION;
use crate::discovery;
use crate::process;
use crate::store::{self, Layout};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

const MAX_ARTIFACT_FILE_BYTES: usize = 1024 * 1024;
const WINDOWS_RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactOpKind {
    Create,
    Modify,
    Delete,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactChange {
    pub path: String,
    pub op: ArtifactOpKind,
    pub base_sha256: Option<String>,
    pub content: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactBundle {
    pub schema_version: u32,
    pub run_id: String,
    pub task_id: String,
    pub changes: Vec<ArtifactChange>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestEntry {
    pub path: String,
    pub op: ArtifactOpKind,
    pub base_sha256: Option<String>,
    pub new_sha256: Option<String>,
    pub bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifierResult {
    pub verifier: String,
    pub passed: bool,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactManifest {
    pub schema_version: u32,
    pub run_id: String,
    pub task_id: String,
    pub bundle_sha256: String,
    pub files: Vec<ManifestEntry>,
    pub verifiers: Vec<VerifierResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromotionRecord {
    pub schema_version: u32,
    pub run_id: String,
    pub bundle_sha256: String,
    pub promoted_at: u64,
    pub files: Vec<ManifestEntry>,
    pub rolled_back: bool,
}

/// Strictly validate a relative artifact path for Windows and cross-platform safety.
pub fn validate_rel_path(rel: &str) -> io::Result<PathBuf> {
    if rel.is_empty()
        || rel.len() > 240
        || rel.contains('\0')
        || rel.contains(':')
        || rel.starts_with('/')
        || rel.starts_with('\\')
    {
        return Err(store::invalid("unsafe artifact path"));
    }
    let normalized = rel.replace('\\', "/");
    let mut out = PathBuf::new();
    for part in normalized.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return Err(store::invalid("path traversal or empty component rejected"));
        }
        let stem = part.split('.').next().unwrap_or(part);
        if WINDOWS_RESERVED
            .iter()
            .any(|res| stem.eq_ignore_ascii_case(res))
        {
            return Err(store::invalid("Windows reserved filename rejected"));
        }
        if part.ends_with(' ') || part.ends_with('.') {
            return Err(store::invalid("trailing space or dot in filename rejected"));
        }
        out.push(part);
    }
    for comp in out.components() {
        if !matches!(comp, Component::Normal(_)) {
            return Err(store::invalid("non-normal path component rejected"));
        }
    }
    Ok(out)
}

fn ensure_no_symlink_ancestors(root: &Path, rel: &Path) -> io::Result<()> {
    let mut cur = root.to_path_buf();
    for comp in rel.components() {
        cur.push(comp);
        match fs::symlink_metadata(&cur) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(store::invalid("symlink or reparse point rejected"));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => break,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn staging_dir(layout: &Layout, run_id: &str) -> io::Result<PathBuf> {
    let run_dir = layout.run_dir(run_id, false)?;
    let dir = run_dir.join("staging");
    store::safe_dir(&dir)?;
    Ok(dir)
}

fn rollback_dir(layout: &Layout, run_id: &str) -> io::Result<PathBuf> {
    let run_dir = layout.run_dir(run_id, false)?;
    let dir = run_dir.join("rollback");
    store::safe_dir(&dir)?;
    Ok(dir)
}

pub fn stage_bundle(layout: &Layout, bundle: &ArtifactBundle) -> io::Result<ArtifactManifest> {
    if bundle.schema_version != SCHEMA_VERSION || bundle.changes.is_empty() {
        return Err(store::invalid("invalid artifact bundle"));
    }
    let stage = staging_dir(layout, &bundle.run_id)?;
    let mut seen_lower = BTreeSet::new();
    let mut entries = Vec::new();

    for change in &bundle.changes {
        let rel = validate_rel_path(&change.path)?;
        let lower = change.path.replace('\\', "/").to_ascii_lowercase();
        if !seen_lower.insert(lower) {
            return Err(store::invalid(
                "duplicate or case-colliding path in artifact bundle",
            ));
        }
        if rel.starts_with(".crewweave") || rel.starts_with(".git") {
            return Err(store::invalid(
                "cannot modify .crewweave or .git via artifact bundle",
            ));
        }
        ensure_no_symlink_ancestors(&layout.project, &rel)?;
        let target = layout.project.join(&rel);
        let target_exists = target.exists();

        match change.op {
            ArtifactOpKind::Create => {
                if target_exists {
                    return Err(store::invalid(
                        "create conflict: target file already exists",
                    ));
                }
                let text = change
                    .content
                    .as_deref()
                    .ok_or_else(|| store::invalid("create requires content"))?;
                if text.len() > MAX_ARTIFACT_FILE_BYTES {
                    return Err(store::invalid("artifact content exceeds size limit"));
                }
                let staged = stage.join(&rel);
                if let Some(parent) = staged.parent() {
                    fs::create_dir_all(parent)?;
                }
                store::write(&staged, text.as_bytes())?;
                entries.push(ManifestEntry {
                    path: change.path.replace('\\', "/"),
                    op: ArtifactOpKind::Create,
                    base_sha256: None,
                    new_sha256: Some(store::digest(text.as_bytes())),
                    bytes: text.len(),
                });
            }
            ArtifactOpKind::Modify => {
                if !target_exists {
                    return Err(store::invalid("modify conflict: target file missing"));
                }
                let actual_base = store::digest(&store::read(&target)?);
                if change.base_sha256.as_deref() != Some(actual_base.as_str()) {
                    return Err(store::invalid(
                        "modify conflict: target file hash changed since planning",
                    ));
                }
                let text = change
                    .content
                    .as_deref()
                    .ok_or_else(|| store::invalid("modify requires content"))?;
                if text.len() > MAX_ARTIFACT_FILE_BYTES {
                    return Err(store::invalid("artifact content exceeds size limit"));
                }
                let staged = stage.join(&rel);
                if let Some(parent) = staged.parent() {
                    fs::create_dir_all(parent)?;
                }
                store::write(&staged, text.as_bytes())?;
                entries.push(ManifestEntry {
                    path: change.path.replace('\\', "/"),
                    op: ArtifactOpKind::Modify,
                    base_sha256: Some(actual_base),
                    new_sha256: Some(store::digest(text.as_bytes())),
                    bytes: text.len(),
                });
            }
            ArtifactOpKind::Delete => {
                if !target_exists {
                    return Err(store::invalid("delete conflict: target file missing"));
                }
                let actual_base = store::digest(&store::read(&target)?);
                if change.base_sha256.as_deref() != Some(actual_base.as_str()) {
                    return Err(store::invalid(
                        "delete conflict: target file hash changed since planning",
                    ));
                }
                entries.push(ManifestEntry {
                    path: change.path.replace('\\', "/"),
                    op: ArtifactOpKind::Delete,
                    base_sha256: Some(actual_base),
                    new_sha256: None,
                    bytes: 0,
                });
            }
        }
    }

    let bundle_bytes = serde_json::to_vec(&entries).unwrap_or_default();
    let manifest = ArtifactManifest {
        schema_version: SCHEMA_VERSION,
        run_id: bundle.run_id.clone(),
        task_id: bundle.task_id.clone(),
        bundle_sha256: store::digest(&bundle_bytes),
        files: entries,
        verifiers: vec![VerifierResult {
            verifier: "sha256_manifest".into(),
            passed: true,
            summary: "Staged artifact hashes computed".into(),
        }],
    };
    let run_dir = layout.run_dir(&bundle.run_id, false)?;
    store::write_json(&run_dir.join("manifest.json"), &manifest)?;
    Ok(manifest)
}

pub fn verify_manifest(layout: &Layout, run_id: &str) -> io::Result<ArtifactManifest> {
    let run_dir = layout.run_dir(run_id, false)?;
    let manifest: ArtifactManifest = store::read_json(&run_dir.join("manifest.json"))?;
    let stage = staging_dir(layout, run_id)?;
    let expected_bundle = store::digest(&serde_json::to_vec(&manifest.files).unwrap_or_default());
    if manifest.bundle_sha256 != expected_bundle {
        return Err(store::invalid("manifest bundle digest mismatch"));
    }
    for entry in &manifest.files {
        let rel = validate_rel_path(&entry.path)?;
        if matches!(entry.op, ArtifactOpKind::Create | ArtifactOpKind::Modify) {
            let staged = stage.join(&rel);
            let bytes = store::read(&staged)?;
            if bytes.len() != entry.bytes || Some(store::digest(&bytes)) != entry.new_sha256 {
                return Err(store::invalid("staged artifact hash mismatch"));
            }
        }
    }
    Ok(manifest)
}

pub fn run_allowed_verifier(
    layout: &Layout,
    run_id: &str,
    exe: &Path,
    args: &[String],
) -> io::Result<VerifierResult> {
    // Allowlist only non-shell direct invocations of known deterministic tools.
    let name = exe
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let allowed = matches!(name.as_str(), "cargo" | "cargo.exe" | "git" | "git.exe");
    if !allowed {
        return Err(store::invalid("verifier executable is not in allowlist"));
    }
    let out = process::run(exe, &layout.project, args, None, Duration::from_secs(60))
        .map_err(|e| store::invalid(&e.message))?;
    let res = VerifierResult {
        verifier: format!("{name} {}", args.join(" ")),
        passed: out.success,
        summary: if out.success {
            "passed".into()
        } else {
            "failed".into()
        },
    };
    let run_dir = layout.run_dir(run_id, false)?;
    if let Ok(mut manifest) = verify_manifest(layout, run_id) {
        manifest.verifiers.push(res.clone());
        store::write_json(&run_dir.join("manifest.json"), &manifest)?;
    }
    Ok(res)
}

pub fn promote(
    layout: &Layout,
    run_id: &str,
    expected_bundle_sha256: Option<&str>,
) -> io::Result<PromotionRecord> {
    let manifest = verify_manifest(layout, run_id)?;
    if let Some(expected) = expected_bundle_sha256 {
        if manifest.bundle_sha256 != expected {
            return Err(store::invalid("promotion bundle digest mismatch"));
        }
    }
    let stage = staging_dir(layout, run_id)?;
    let rb = rollback_dir(layout, run_id)?;

    // Conflict check before mutating any file in layout.project.
    for entry in &manifest.files {
        let rel = validate_rel_path(&entry.path)?;
        ensure_no_symlink_ancestors(&layout.project, &rel)?;
        let target = layout.project.join(&rel);
        match entry.op {
            ArtifactOpKind::Create => {
                if target.exists() {
                    return Err(store::invalid("promotion conflict: target now exists"));
                }
            }
            ArtifactOpKind::Modify | ArtifactOpKind::Delete => {
                if !target.exists() {
                    return Err(store::invalid("promotion conflict: target missing"));
                }
                let actual = store::digest(&store::read(&target)?);
                if entry.base_sha256.as_deref() != Some(actual.as_str()) {
                    return Err(store::invalid(
                        "promotion conflict: target changed after staging",
                    ));
                }
            }
        }
    }

    // Save rollback snapshot first.
    for entry in &manifest.files {
        let rel = validate_rel_path(&entry.path)?;
        let target = layout.project.join(&rel);
        if matches!(entry.op, ArtifactOpKind::Modify | ArtifactOpKind::Delete) {
            let orig = store::read(&target)?;
            let rb_file = rb.join(&rel);
            if let Some(parent) = rb_file.parent() {
                fs::create_dir_all(parent)?;
            }
            store::write(&rb_file, &orig)?;
        }
    }

    // Apply staged changes to target project.
    for entry in &manifest.files {
        let rel = validate_rel_path(&entry.path)?;
        let target = layout.project.join(&rel);
        match entry.op {
            ArtifactOpKind::Create | ArtifactOpKind::Modify => {
                let staged_bytes = store::read(&stage.join(&rel))?;
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                store::write(&target, &staged_bytes)?;
            }
            ArtifactOpKind::Delete => {
                fs::remove_file(&target)?;
            }
        }
    }

    let record = PromotionRecord {
        schema_version: SCHEMA_VERSION,
        run_id: run_id.to_owned(),
        bundle_sha256: manifest.bundle_sha256,
        promoted_at: discovery::now(),
        files: manifest.files,
        rolled_back: false,
    };
    let run_dir = layout.run_dir(run_id, false)?;
    store::write_json(&run_dir.join("promotion.json"), &record)?;
    Ok(record)
}

pub fn rollback(layout: &Layout, run_id: &str) -> io::Result<PromotionRecord> {
    let run_dir = layout.run_dir(run_id, false)?;
    let mut record: PromotionRecord = store::read_json(&run_dir.join("promotion.json"))?;
    if record.rolled_back {
        return Ok(record);
    }
    let rb = rollback_dir(layout, run_id)?;
    for entry in &record.files {
        let rel = validate_rel_path(&entry.path)?;
        ensure_no_symlink_ancestors(&layout.project, &rel)?;
        let target = layout.project.join(&rel);
        match entry.op {
            ArtifactOpKind::Create => {
                if target.exists() {
                    fs::remove_file(&target)?;
                }
            }
            ArtifactOpKind::Modify | ArtifactOpKind::Delete => {
                let orig = store::read(&rb.join(&rel))?;
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                store::write(&target, &orig)?;
            }
        }
    }
    record.rolled_back = true;
    store::write_json(&run_dir.join("promotion.json"), &record)?;
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("crewweave-ws-{tag}-{}", store::unique_id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn rejects_unsafe_windows_paths() {
        for bad in [
            "../secret.txt",
            "a\\..\\b.txt",
            "C:\\Windows\\win.ini",
            "\\\\?\\C:\\foo",
            "foo.txt:stream",
            "CON",
            "dir/nul.txt",
            "file. ",
            "",
        ] {
            assert!(validate_rel_path(bad).is_err(), "expected reject for {bad}");
        }
        assert!(validate_rel_path("src/lib.rs").is_ok());
    }

    #[test]
    fn stages_verifies_promotes_and_rolls_back_real_changes() {
        let dir = temp_dir("promote");
        fs::write(dir.join("notes.md"), "original\n").unwrap();
        let layout = Layout::open(&dir).unwrap();
        let run_id = "run-ws-1";
        layout.run_dir(run_id, true).unwrap();

        let base_sha = store::digest(b"original\n");
        let bundle = ArtifactBundle {
            schema_version: SCHEMA_VERSION,
            run_id: run_id.into(),
            task_id: "work".into(),
            changes: vec![
                ArtifactChange {
                    path: "notes.md".into(),
                    op: ArtifactOpKind::Modify,
                    base_sha256: Some(base_sha),
                    content: Some("updated\n".into()),
                },
                ArtifactChange {
                    path: "out/report.md".into(),
                    op: ArtifactOpKind::Create,
                    base_sha256: None,
                    content: Some("# Report\n".into()),
                },
            ],
        };

        let manifest = stage_bundle(&layout, &bundle).unwrap();
        assert_eq!(manifest.files.len(), 2);
        // Active project is still untouched before promote.
        assert_eq!(
            fs::read_to_string(dir.join("notes.md")).unwrap(),
            "original\n"
        );
        assert!(!dir.join("out/report.md").exists());

        let rec = promote(&layout, run_id, Some(&manifest.bundle_sha256)).unwrap();
        assert!(!rec.rolled_back);
        assert_eq!(
            fs::read_to_string(dir.join("notes.md")).unwrap(),
            "updated\n"
        );
        assert_eq!(
            fs::read_to_string(dir.join("out/report.md")).unwrap(),
            "# Report\n"
        );

        let rb = rollback(&layout, run_id).unwrap();
        assert!(rb.rolled_back);
        assert_eq!(
            fs::read_to_string(dir.join("notes.md")).unwrap(),
            "original\n"
        );
        assert!(!dir.join("out/report.md").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn refuses_promotion_on_target_conflict_or_tamper() {
        let dir = temp_dir("conflict");
        fs::write(dir.join("app.txt"), "v1\n").unwrap();
        let layout = Layout::open(&dir).unwrap();
        let run_id = "run-ws-2";
        layout.run_dir(run_id, true).unwrap();

        let bundle = ArtifactBundle {
            schema_version: SCHEMA_VERSION,
            run_id: run_id.into(),
            task_id: "work".into(),
            changes: vec![ArtifactChange {
                path: "app.txt".into(),
                op: ArtifactOpKind::Modify,
                base_sha256: Some(store::digest(b"v1\n")),
                content: Some("v2\n".into()),
            }],
        };
        let manifest = stage_bundle(&layout, &bundle).unwrap();
        // External edit creates conflict.
        fs::write(dir.join("app.txt"), "external\n").unwrap();
        assert!(promote(&layout, run_id, Some(&manifest.bundle_sha256)).is_err());
        assert_eq!(
            fs::read_to_string(dir.join("app.txt")).unwrap(),
            "external\n"
        );
        let _ = fs::remove_dir_all(dir);
    }
}
