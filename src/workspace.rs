//! Isolated run staging, Windows path containment, typed verifiers, transactional promotion, and safe rollback.
use crate::contracts::SCHEMA_VERSION;
use crate::dag;
use crate::discovery;
use crate::ledger;
use crate::path_policy;
use crate::process;
use crate::runtime;
use crate::store::{self, Layout, RunLock};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAX_ARTIFACT_FILE_BYTES: usize = 1024 * 1024;
const MAX_STAGED_PROJECT_FILES: usize = 2000;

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
    #[serde(default)]
    pub attempt: u32,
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
    #[serde(default)]
    pub attempt: u32,
    pub bundle_sha256: String,
    #[serde(default)]
    pub base_hashes_digest: String,
    #[serde(default)]
    pub manifest_sha256: String,
    #[serde(default)]
    pub review_verdict: Option<String>,
    pub files: Vec<ManifestEntry>,
    pub verifiers: Vec<VerifierResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromotionApproval {
    pub schema_version: u32,
    pub run_id: String,
    pub bundle_sha256: String,
    pub manifest_sha256: String,
    pub base_hashes_digest: String,
    pub approved_by: String,
    pub approved_at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransactionStatus {
    Pending,
    Applying,
    Committed,
    RecoveryRequired,
    RolledBack,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalOp {
    pub path: String,
    pub op: ArtifactOpKind,
    pub original_sha256: Option<String>,
    pub expected_new_sha256: Option<String>,
    pub snapshot_sha256: Option<String>,
    pub applied: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromotionJournal {
    pub schema_version: u32,
    pub tx_id: String,
    pub run_id: String,
    pub bundle_sha256: String,
    pub status: TransactionStatus,
    pub ops: Vec<JournalOp>,
    pub created_at: u64,
    pub updated_at: u64,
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

pub fn validate_rel_path(rel: &str) -> io::Result<PathBuf> {
    path_policy::validate_rel_path(rel)
}

fn staging_dir(layout: &Layout, run_id: &str) -> io::Result<PathBuf> {
    let run_dir = layout.run_dir(run_id, false)?;
    let dir = run_dir.join("staging");
    store::safe_dir(&dir)?;
    Ok(dir)
}

pub fn staged_project_dir(layout: &Layout, run_id: &str) -> io::Result<PathBuf> {
    let run_dir = layout.run_dir(run_id, false)?;
    let dir = run_dir.join("staged_project");
    store::safe_dir(&dir)?;
    Ok(dir)
}

fn rollback_dir(layout: &Layout, run_id: &str) -> io::Result<PathBuf> {
    let run_dir = layout.run_dir(run_id, false)?;
    let dir = run_dir.join("rollback");
    store::safe_dir(&dir)?;
    Ok(dir)
}

fn compute_base_hashes_digest(entries: &[ManifestEntry]) -> String {
    let bases: Vec<(&str, Option<&str>)> = entries
        .iter()
        .map(|e| (e.path.as_str(), e.base_sha256.as_deref()))
        .collect();
    store::digest(&serde_json::to_vec(&bases).unwrap_or_default())
}

fn compute_manifest_sha256(
    run_id: &str,
    task_id: &str,
    attempt: u32,
    bundle_sha256: &str,
    base_hashes_digest: &str,
) -> String {
    let payload = serde_json::json!({
        "run_id": run_id,
        "task_id": task_id,
        "attempt": attempt,
        "bundle_sha256": bundle_sha256,
        "base_hashes_digest": base_hashes_digest,
    });
    store::digest(&serde_json::to_vec(&payload).unwrap_or_default())
}

fn verify_run_provenance(
    layout: &Layout,
    run_id: &str,
    task_id: &str,
    changes: &[ArtifactChange],
) -> io::Result<()> {
    if let Ok(dag_state) = dag::load_dag(layout, run_id) {
        if dag_state.canceled {
            return Err(store::invalid("cannot stage artifact for canceled DAG run"));
        }
        let task = dag_state
            .tasks
            .iter()
            .find(|t| t.spec.id == task_id)
            .ok_or_else(|| store::invalid("bundle task_id not found in DAG run"))?;
        let default_report = format!("{task_id}.md");
        let explicit_outputs: Vec<String> = task
            .spec
            .expected_outputs
            .iter()
            .filter(|p| p.as_str() != default_report)
            .map(|p| p.replace('\\', "/").to_ascii_lowercase())
            .collect();
        if !explicit_outputs.is_empty() {
            for c in changes {
                let norm = c.path.replace('\\', "/").to_ascii_lowercase();
                if !explicit_outputs.contains(&norm) {
                    return Err(store::invalid(
                        "artifact path outside approved task expected_outputs scope",
                    ));
                }
            }
        }
        return Ok(());
    }
    if let Ok(run_state) = runtime::load(layout, run_id) {
        if !run_state.tasks.iter().any(|t| t.id == task_id) {
            return Err(store::invalid("bundle task_id not found in run"));
        }
        return Ok(());
    }
    Err(store::invalid(
        "cannot stage artifact: run_id does not exist",
    ))
}

fn copy_project_to_staged(src: &Path, dst: &Path, count: &mut usize) -> io::Result<()> {
    for entry in fs::read_dir(src)? {
        if *count >= MAX_STAGED_PROJECT_FILES {
            return Err(store::invalid("project exceeds staged file limit"));
        }
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if matches!(
            name.as_str(),
            ".git" | ".crewweave" | "target" | "node_modules" | "dist"
        ) {
            continue;
        }
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)?;
        if path_policy::is_reparse_or_symlink(&meta) {
            continue;
        }
        let dst_path = dst.join(&name);
        if meta.is_dir() {
            fs::create_dir_all(&dst_path)?;
            copy_project_to_staged(&path, &dst_path, count)?;
        } else if meta.is_file() && meta.len() <= MAX_ARTIFACT_FILE_BYTES as u64 {
            *count += 1;
            fs::copy(&path, &dst_path)?;
        }
    }
    Ok(())
}

fn materialize_staged_project(
    layout: &Layout,
    run_id: &str,
    entries: &[ManifestEntry],
    stage: &Path,
) -> io::Result<()> {
    let staged_proj = staged_project_dir(layout, run_id)?;
    let mut count = 0usize;
    copy_project_to_staged(&layout.project, &staged_proj, &mut count)?;
    for entry in entries {
        let rel = validate_rel_path(&entry.path)?;
        match entry.op {
            ArtifactOpKind::Create | ArtifactOpKind::Modify => {
                let bytes = store::read(&stage.join(&rel))?;
                path_policy::write_contained(&staged_proj, &rel, &bytes)?;
            }
            ArtifactOpKind::Delete => {
                let target = staged_proj.join(&rel);
                if target.exists() {
                    path_policy::remove_contained(&staged_proj, &rel)?;
                }
            }
        }
    }
    Ok(())
}

pub fn stage_bundle(layout: &Layout, bundle: &ArtifactBundle) -> io::Result<ArtifactManifest> {
    if bundle.schema_version != SCHEMA_VERSION || bundle.changes.is_empty() {
        return Err(store::invalid("invalid artifact bundle"));
    }
    verify_run_provenance(layout, &bundle.run_id, &bundle.task_id, &bundle.changes)?;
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
        path_policy::verify_containment(&layout.project, &rel)?;
        let target = layout.project.join(&rel);
        let target_exists = fs::symlink_metadata(&target).is_ok();

        match change.op {
            ArtifactOpKind::Create => {
                if target_exists {
                    return Err(store::invalid(
                        "create conflict: target file already exists",
                    ));
                }
                path_policy::check_case_collision_for_create(&layout.project, &rel)?;
                let text = change
                    .content
                    .as_deref()
                    .ok_or_else(|| store::invalid("create requires content"))?;
                if text.len() > MAX_ARTIFACT_FILE_BYTES {
                    return Err(store::invalid("artifact content exceeds size limit"));
                }
                path_policy::write_contained(&stage, &rel, text.as_bytes())?;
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
                let actual_base =
                    store::digest(&path_policy::read_contained(&layout.project, &rel)?);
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
                path_policy::write_contained(&stage, &rel, text.as_bytes())?;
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
                let actual_base =
                    store::digest(&path_policy::read_contained(&layout.project, &rel)?);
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

    materialize_staged_project(layout, &bundle.run_id, &entries, &stage)?;
    let bundle_bytes = serde_json::to_vec(&entries).unwrap_or_default();
    let bundle_sha256 = store::digest(&bundle_bytes);
    let base_hashes_digest = compute_base_hashes_digest(&entries);
    let manifest_sha256 = compute_manifest_sha256(
        &bundle.run_id,
        &bundle.task_id,
        bundle.attempt,
        &bundle_sha256,
        &base_hashes_digest,
    );
    let manifest = ArtifactManifest {
        schema_version: SCHEMA_VERSION,
        run_id: bundle.run_id.clone(),
        task_id: bundle.task_id.clone(),
        attempt: bundle.attempt,
        bundle_sha256,
        base_hashes_digest,
        manifest_sha256,
        review_verdict: None,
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
    if manifest.run_id != run_id {
        return Err(store::invalid("manifest run_id mismatch"));
    }
    let stage = staging_dir(layout, run_id)?;
    let expected_bundle = store::digest(&serde_json::to_vec(&manifest.files).unwrap_or_default());
    if manifest.bundle_sha256 != expected_bundle {
        return Err(store::invalid("manifest bundle digest mismatch"));
    }
    if !manifest.base_hashes_digest.is_empty() {
        let expected_bases = compute_base_hashes_digest(&manifest.files);
        if manifest.base_hashes_digest != expected_bases {
            return Err(store::invalid("manifest base hashes digest mismatch"));
        }
    }
    if !manifest.manifest_sha256.is_empty() {
        let expected_manifest = compute_manifest_sha256(
            &manifest.run_id,
            &manifest.task_id,
            manifest.attempt,
            &manifest.bundle_sha256,
            &manifest.base_hashes_digest,
        );
        if manifest.manifest_sha256 != expected_manifest {
            return Err(store::invalid("manifest digest mismatch"));
        }
    }
    for entry in &manifest.files {
        let rel = validate_rel_path(&entry.path)?;
        if matches!(entry.op, ArtifactOpKind::Create | ArtifactOpKind::Modify) {
            let bytes = path_policy::read_contained(&stage, &rel)?;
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
    // Run only on isolated staged_project, never on active project.
    let staged_proj = staged_project_dir(layout, run_id)?;
    let name = exe
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let allowed = matches!(name.as_str(), "cargo" | "cargo.exe" | "git" | "git.exe");
    if !allowed {
        return Err(store::invalid("verifier executable is not in allowlist"));
    }
    let out = process::run(exe, &staged_proj, args, None, Duration::from_secs(60))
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

pub fn run_typed_verifier(
    layout: &Layout,
    run_id: &str,
    verifier_id: &str,
    artifact_bytes: &[u8],
) -> io::Result<VerifierResult> {
    let res = match verifier_id {
        "nonempty" => {
            let ok = artifact_bytes.iter().any(|b| !b.is_ascii_whitespace());
            VerifierResult {
                verifier: "nonempty".into(),
                passed: ok,
                summary: if ok {
                    "artifact is non-empty".into()
                } else {
                    "artifact is empty".into()
                },
            }
        }
        "sha256" => {
            let run_dir = layout.run_dir(run_id, false)?;
            if run_dir.join("manifest.json").exists() {
                let ok = verify_manifest(layout, run_id).is_ok();
                VerifierResult {
                    verifier: "sha256".into(),
                    passed: ok,
                    summary: if ok {
                        "manifest sha256 verified".into()
                    } else {
                        "manifest sha256 verification failed".into()
                    },
                }
            } else {
                let ok = !artifact_bytes.is_empty();
                VerifierResult {
                    verifier: "sha256".into(),
                    passed: ok,
                    summary: "artifact sha256 computed".into(),
                }
            }
        }
        "artifact_schema" => {
            let ok = verify_manifest(layout, run_id).is_ok();
            VerifierResult {
                verifier: "artifact_schema".into(),
                passed: ok,
                summary: if ok {
                    "artifact manifest schema valid".into()
                } else {
                    "missing or invalid artifact manifest".into()
                },
            }
        }
        "cargo_check" | "cargo_test" => {
            let staged_proj = staged_project_dir(layout, run_id)?;
            if !staged_proj.join("Cargo.toml").exists() {
                VerifierResult {
                    verifier: verifier_id.into(),
                    passed: false,
                    summary: "Cargo.toml missing in staged_project".into(),
                }
            } else {
                let cargo_exe = if cfg!(windows) { "cargo.exe" } else { "cargo" };
                let args = if verifier_id == "cargo_check" {
                    vec!["check".to_owned()]
                } else {
                    vec!["test".to_owned()]
                };
                let out = process::run(
                    Path::new(cargo_exe),
                    &staged_proj,
                    &args,
                    None,
                    Duration::from_secs(120),
                )
                .map_err(|e| store::invalid(&e.message))?;
                VerifierResult {
                    verifier: verifier_id.into(),
                    passed: out.success,
                    summary: if out.success {
                        format!("{verifier_id} passed on staged_project")
                    } else {
                        format!("{verifier_id} failed on staged_project")
                    },
                }
            }
        }
        "rubric_check" => {
            let text = String::from_utf8_lossy(artifact_bytes);
            let non_empty_lines = text.lines().filter(|l| !l.trim().is_empty()).count();
            let has_todo = text.contains("TODO") || text.contains("TBD");
            let ok = non_empty_lines >= 2 && !has_todo;
            VerifierResult {
                verifier: "rubric_check".into(),
                passed: ok,
                summary: if ok {
                    "content rubric passed".into()
                } else {
                    "content rubric failed (too short or contains TODO/TBD)".into()
                },
            }
        }
        _ => {
            return Err(store::invalid("unsupported verifier_id"));
        }
    };
    let run_dir = layout.run_dir(run_id, false)?;
    if run_dir.join("manifest.json").exists() {
        if let Ok(mut manifest) = verify_manifest(layout, run_id) {
            manifest.verifiers.push(res.clone());
            store::write_json(&run_dir.join("manifest.json"), &manifest)?;
        }
    }
    Ok(res)
}

pub fn set_manifest_review_verdict(layout: &Layout, run_id: &str, verdict: &str) -> io::Result<()> {
    let run_dir = layout.run_dir(run_id, false)?;
    let manifest_path = run_dir.join("manifest.json");
    if manifest_path.exists() {
        let mut manifest = verify_manifest(layout, run_id)?;
        manifest.review_verdict = Some(verdict.to_owned());
        store::write_json(&manifest_path, &manifest)?;
    }
    Ok(())
}

pub fn approve_promotion(
    layout: &Layout,
    run_id: &str,
    expected_bundle_sha256: &str,
    approved_by: &str,
) -> io::Result<PromotionApproval> {
    let manifest = verify_manifest(layout, run_id)?;
    if manifest.bundle_sha256 != expected_bundle_sha256 {
        return Err(store::invalid("promotion approval bundle digest mismatch"));
    }
    let approval = PromotionApproval {
        schema_version: SCHEMA_VERSION,
        run_id: run_id.to_owned(),
        bundle_sha256: manifest.bundle_sha256,
        manifest_sha256: manifest.manifest_sha256,
        base_hashes_digest: manifest.base_hashes_digest,
        approved_by: approved_by.to_owned(),
        approved_at: discovery::now(),
    };
    let run_dir = layout.run_dir(run_id, false)?;
    store::write_json(&run_dir.join("promotion_approval.json"), &approval)?;
    Ok(approval)
}

fn verify_run_accepted(layout: &Layout, run_id: &str) -> io::Result<()> {
    if let Ok(dag_state) = dag::load_dag(layout, run_id) {
        if dag_state.canceled || dag_state.blocked() || !dag_state.all_accepted() {
            return Err(store::invalid("promotion blocked: DAG run is not accepted"));
        }
        return Ok(());
    }
    if let Ok(run_state) = runtime::load(layout, run_id) {
        if run_state.blocked() || !run_state.accepted() {
            return Err(store::invalid("promotion blocked: run is not accepted"));
        }
        return Ok(());
    }
    Err(store::invalid("promotion blocked: unknown run_id"))
}

pub fn promote(
    layout: &Layout,
    run_id: &str,
    expected_bundle_sha256: &str,
) -> io::Result<PromotionRecord> {
    promote_inner(layout, run_id, expected_bundle_sha256, None)
}

fn promote_inner(
    layout: &Layout,
    run_id: &str,
    expected_bundle_sha256: &str,
    fault_after_ops: Option<usize>,
) -> io::Result<PromotionRecord> {
    let run_dir = layout.run_dir(run_id, false)?;
    let _lock = RunLock::acquire(&run_dir, false)?;

    verify_run_accepted(layout, run_id)?;
    let manifest = verify_manifest(layout, run_id)?;
    if manifest.bundle_sha256 != expected_bundle_sha256 {
        return Err(store::invalid("promotion bundle digest mismatch"));
    }
    if manifest.verifiers.is_empty() || !manifest.verifiers.iter().all(|v| v.passed) {
        return Err(store::invalid(
            "promotion blocked: required verifiers have not passed",
        ));
    }
    if let Some(verdict) = manifest.review_verdict.as_deref() {
        if verdict != "pass" {
            return Err(store::invalid(
                "promotion blocked: review verdict is not PASS",
            ));
        }
    }
    let approval: PromotionApproval = store::read_json(&run_dir.join("promotion_approval.json"))
        .map_err(|_| store::invalid("promotion blocked: explicit promotion approval missing"))?;
    if approval.schema_version != SCHEMA_VERSION
        || approval.run_id != run_id
        || approval.bundle_sha256 != manifest.bundle_sha256
        || approval.manifest_sha256 != manifest.manifest_sha256
        || approval.base_hashes_digest != manifest.base_hashes_digest
    {
        return Err(store::invalid(
            "promotion blocked: promotion approval digest mismatch or stale",
        ));
    }

    let stage = staging_dir(layout, run_id)?;
    let rb = rollback_dir(layout, run_id)?;

    // Conflict check before mutating any file in layout.project.
    for entry in &manifest.files {
        let rel = validate_rel_path(&entry.path)?;
        path_policy::verify_containment(&layout.project, &rel)?;
        let target = layout.project.join(&rel);
        let exists = fs::symlink_metadata(&target).is_ok();
        match entry.op {
            ArtifactOpKind::Create => {
                if exists {
                    return Err(store::invalid("promotion conflict: target now exists"));
                }
                path_policy::check_case_collision_for_create(&layout.project, &rel)?;
            }
            ArtifactOpKind::Modify | ArtifactOpKind::Delete => {
                if !exists {
                    return Err(store::invalid("promotion conflict: target missing"));
                }
                let actual = store::digest(&path_policy::read_contained(&layout.project, &rel)?);
                if entry.base_sha256.as_deref() != Some(actual.as_str()) {
                    return Err(store::invalid(
                        "promotion conflict: target changed after staging",
                    ));
                }
            }
        }
    }

    // Save rollback snapshots and build durable journal BEFORE mutating any target file.
    let mut ops = Vec::with_capacity(manifest.files.len());
    for entry in &manifest.files {
        let rel = validate_rel_path(&entry.path)?;
        let snapshot_sha = if matches!(entry.op, ArtifactOpKind::Modify | ArtifactOpKind::Delete) {
            let orig = path_policy::read_contained(&layout.project, &rel)?;
            let sha = store::digest(&orig);
            path_policy::write_contained(&rb, &rel, &orig)?;
            Some(sha)
        } else {
            None
        };
        ops.push(JournalOp {
            path: entry.path.clone(),
            op: entry.op,
            original_sha256: entry.base_sha256.clone(),
            expected_new_sha256: entry.new_sha256.clone(),
            snapshot_sha256: snapshot_sha,
            applied: false,
        });
    }

    let journal_path = run_dir.join("promotion_journal.json");
    let now = discovery::now();
    let mut journal = PromotionJournal {
        schema_version: SCHEMA_VERSION,
        tx_id: store::unique_id(),
        run_id: run_id.to_owned(),
        bundle_sha256: manifest.bundle_sha256.clone(),
        status: TransactionStatus::Pending,
        ops,
        created_at: now,
        updated_at: now,
    };
    store::write_json(&journal_path, &journal)?;

    // Apply staged changes transactionally.
    journal.status = TransactionStatus::Applying;
    journal.updated_at = discovery::now();
    store::write_json(&journal_path, &journal)?;

    for idx in 0..journal.ops.len() {
        if fault_after_ops.is_some_and(|limit| idx >= limit) {
            journal.status = TransactionStatus::RecoveryRequired;
            journal.updated_at = discovery::now();
            store::write_json(&journal_path, &journal)?;
            return Err(store::invalid(
                "injected promotion fault; recovery required",
            ));
        }
        let rel = validate_rel_path(&journal.ops[idx].path)?;
        match journal.ops[idx].op {
            ArtifactOpKind::Create | ArtifactOpKind::Modify => {
                let staged_bytes = path_policy::read_contained(&stage, &rel)?;
                path_policy::write_contained(&layout.project, &rel, &staged_bytes)?;
            }
            ArtifactOpKind::Delete => {
                path_policy::remove_contained(&layout.project, &rel)?;
            }
        }
        journal.ops[idx].applied = true;
        journal.updated_at = discovery::now();
        store::write_json(&journal_path, &journal)?;
    }

    journal.status = TransactionStatus::Committed;
    journal.updated_at = discovery::now();
    store::write_json(&journal_path, &journal)?;

    let record = PromotionRecord {
        schema_version: SCHEMA_VERSION,
        run_id: run_id.to_owned(),
        bundle_sha256: manifest.bundle_sha256,
        promoted_at: discovery::now(),
        files: manifest.files,
        rolled_back: false,
    };
    store::write_json(&run_dir.join("promotion.json"), &record)?;
    let _ = ledger::append_event_idempotent(
        layout,
        run_id,
        &format!("promote-{}", journal.tx_id),
        "promoted",
        &format!("tx={} files={}", journal.tx_id, record.files.len()),
    );
    Ok(record)
}

pub fn recover_promotion(layout: &Layout, run_id: &str) -> io::Result<PromotionJournal> {
    let run_dir = layout.run_dir(run_id, false)?;
    let _lock = RunLock::acquire(&run_dir, false)?;
    let journal_path = run_dir.join("promotion_journal.json");
    let mut journal: PromotionJournal = store::read_json(&journal_path)?;
    if !matches!(
        journal.status,
        TransactionStatus::RecoveryRequired | TransactionStatus::Applying
    ) {
        return Ok(journal);
    }
    let rb = rollback_dir(layout, run_id)?;
    for op in journal.ops.iter().rev() {
        if !op.applied {
            continue;
        }
        let rel = validate_rel_path(&op.path)?;
        match op.op {
            ArtifactOpKind::Create => {
                if layout.project.join(&rel).exists() {
                    path_policy::remove_contained(&layout.project, &rel)?;
                }
            }
            ArtifactOpKind::Modify | ArtifactOpKind::Delete => {
                let orig = path_policy::read_contained(&rb, &rel)?;
                if Some(store::digest(&orig)) != op.snapshot_sha256 {
                    return Err(store::invalid("rollback snapshot tampered during recovery"));
                }
                path_policy::write_contained(&layout.project, &rel, &orig)?;
            }
        }
    }
    journal.status = TransactionStatus::RolledBack;
    journal.updated_at = discovery::now();
    store::write_json(&journal_path, &journal)?;
    Ok(journal)
}

pub fn rollback(layout: &Layout, run_id: &str) -> io::Result<PromotionRecord> {
    let run_dir = layout.run_dir(run_id, false)?;
    let _lock = RunLock::acquire(&run_dir, false)?;
    let mut record: PromotionRecord = store::read_json(&run_dir.join("promotion.json"))?;
    if record.rolled_back {
        return Ok(record);
    }
    let rb = rollback_dir(layout, run_id)?;

    // 1. Verify every rollback snapshot integrity and check for post-promotion user edits BEFORE mutating.
    for entry in &record.files {
        let rel = validate_rel_path(&entry.path)?;
        path_policy::verify_containment(&layout.project, &rel)?;
        let target = layout.project.join(&rel);
        let exists = fs::symlink_metadata(&target).is_ok();
        match entry.op {
            ArtifactOpKind::Create => {
                if !exists {
                    return Err(store::invalid(
                        "rollback conflict: promoted file was deleted by user",
                    ));
                }
                let actual = store::digest(&path_policy::read_contained(&layout.project, &rel)?);
                if entry.new_sha256.as_deref() != Some(actual.as_str()) {
                    return Err(store::invalid(
                        "rollback conflict: promoted file was modified after promotion",
                    ));
                }
            }
            ArtifactOpKind::Modify => {
                if !exists {
                    return Err(store::invalid(
                        "rollback conflict: modified file was deleted after promotion",
                    ));
                }
                let actual = store::digest(&path_policy::read_contained(&layout.project, &rel)?);
                if entry.new_sha256.as_deref() != Some(actual.as_str()) {
                    return Err(store::invalid(
                        "rollback conflict: file was edited by user after promotion",
                    ));
                }
                let orig = path_policy::read_contained(&rb, &rel)?;
                if entry.base_sha256.as_deref() != Some(store::digest(&orig).as_str()) {
                    return Err(store::invalid("rollback snapshot hash mismatch"));
                }
            }
            ArtifactOpKind::Delete => {
                if exists {
                    return Err(store::invalid(
                        "rollback conflict: deleted file was recreated after promotion",
                    ));
                }
                let orig = path_policy::read_contained(&rb, &rel)?;
                if entry.base_sha256.as_deref() != Some(store::digest(&orig).as_str()) {
                    return Err(store::invalid("rollback snapshot hash mismatch"));
                }
            }
        }
    }

    // 2. Apply rollback safely.
    for entry in &record.files {
        let rel = validate_rel_path(&entry.path)?;
        match entry.op {
            ArtifactOpKind::Create => {
                path_policy::remove_contained(&layout.project, &rel)?;
            }
            ArtifactOpKind::Modify | ArtifactOpKind::Delete => {
                let orig = path_policy::read_contained(&rb, &rel)?;
                path_policy::write_contained(&layout.project, &rel, &orig)?;
            }
        }
    }
    record.rolled_back = true;
    store::write_json(&run_dir.join("promotion.json"), &record)?;
    let journal_path = run_dir.join("promotion_journal.json");
    if journal_path.exists() {
        if let Ok(mut journal) = store::read_json::<PromotionJournal>(&journal_path) {
            journal.status = TransactionStatus::RolledBack;
            journal.updated_at = discovery::now();
            let _ = store::write_json(&journal_path, &journal);
        }
    }
    let _ = ledger::append_event_idempotent(
        layout,
        run_id,
        &format!("rollback-{}", record.bundle_sha256),
        "rolled_back",
        "safe rollback completed",
    );
    Ok(record)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::Registry;
    use crate::contracts::Inventory;
    use crate::project;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("crewweave-ws-{tag}-{}", store::unique_id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn create_accepted_mock_run(layout: &Layout) -> String {
        let proj = project::inspect(&layout.project, "update notes", vec![]);
        let inv = Inventory {
            schema_version: SCHEMA_VERSION,
            scanned_at: 0,
            providers: vec![],
        };
        let pol = runtime::Policy {
            mock: true,
            approved_providers: vec![],
            native_review: false,
            allow_manual: false,
            max_calls: 3,
            timeout_seconds: 10,
            campaign_id: "default".into(),
            require_independent_reviewer: false,
        };
        runtime::create(
            &Registry::default(),
            layout,
            &proj,
            "update notes",
            pol,
            &inv,
        )
        .unwrap()
        .id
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
        let run_id = create_accepted_mock_run(&layout);

        let base_sha = store::digest(b"original\n");
        let bundle = ArtifactBundle {
            schema_version: SCHEMA_VERSION,
            run_id: run_id.clone(),
            task_id: "work".into(),
            attempt: 1,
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
        // Unapproved promotion must fail.
        assert!(promote(&layout, &run_id, &manifest.bundle_sha256).is_err());

        approve_promotion(&layout, &run_id, &manifest.bundle_sha256, "human").unwrap();
        let rec = promote(&layout, &run_id, &manifest.bundle_sha256).unwrap();
        assert!(!rec.rolled_back);
        assert_eq!(
            fs::read_to_string(dir.join("notes.md")).unwrap(),
            "updated\n"
        );
        assert_eq!(
            fs::read_to_string(dir.join("out/report.md")).unwrap(),
            "# Report\n"
        );

        let rb = rollback(&layout, &run_id).unwrap();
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
        let run_id = create_accepted_mock_run(&layout);

        let bundle = ArtifactBundle {
            schema_version: SCHEMA_VERSION,
            run_id: run_id.clone(),
            task_id: "work".into(),
            attempt: 1,
            changes: vec![ArtifactChange {
                path: "app.txt".into(),
                op: ArtifactOpKind::Modify,
                base_sha256: Some(store::digest(b"v1\n")),
                content: Some("v2\n".into()),
            }],
        };
        let manifest = stage_bundle(&layout, &bundle).unwrap();
        approve_promotion(&layout, &run_id, &manifest.bundle_sha256, "human").unwrap();
        // External edit creates conflict.
        fs::write(dir.join("app.txt"), "external\n").unwrap();
        assert!(promote(&layout, &run_id, &manifest.bundle_sha256).is_err());
        assert_eq!(
            fs::read_to_string(dir.join("app.txt")).unwrap(),
            "external\n"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn mid_promotion_fault_recovers_and_rollback_preserves_user_edits() {
        let dir = temp_dir("fault");
        fs::write(dir.join("a.txt"), "a1\n").unwrap();
        fs::write(dir.join("b.txt"), "b1\n").unwrap();
        let layout = Layout::open(&dir).unwrap();
        let run_id = create_accepted_mock_run(&layout);

        let bundle = ArtifactBundle {
            schema_version: SCHEMA_VERSION,
            run_id: run_id.clone(),
            task_id: "work".into(),
            attempt: 1,
            changes: vec![
                ArtifactChange {
                    path: "a.txt".into(),
                    op: ArtifactOpKind::Modify,
                    base_sha256: Some(store::digest(b"a1\n")),
                    content: Some("a2\n".into()),
                },
                ArtifactChange {
                    path: "b.txt".into(),
                    op: ArtifactOpKind::Modify,
                    base_sha256: Some(store::digest(b"b1\n")),
                    content: Some("b2\n".into()),
                },
            ],
        };
        let manifest = stage_bundle(&layout, &bundle).unwrap();
        approve_promotion(&layout, &run_id, &manifest.bundle_sha256, "human").unwrap();

        // Inject fault after 1st file.
        assert!(promote_inner(&layout, &run_id, &manifest.bundle_sha256, Some(1)).is_err());
        assert_eq!(fs::read_to_string(dir.join("a.txt")).unwrap(), "a2\n");
        assert_eq!(fs::read_to_string(dir.join("b.txt")).unwrap(), "b1\n");

        // Recover safely rolls back partial mutation.
        let j = recover_promotion(&layout, &run_id).unwrap();
        assert_eq!(j.status, TransactionStatus::RolledBack);
        assert_eq!(fs::read_to_string(dir.join("a.txt")).unwrap(), "a1\n");

        // Full promotion succeeds, then user edits b.txt -> rollback must refuse!
        promote(&layout, &run_id, &manifest.bundle_sha256).unwrap();
        fs::write(dir.join("b.txt"), "user-edit\n").unwrap();
        assert!(rollback(&layout, &run_id).is_err());
        assert_eq!(
            fs::read_to_string(dir.join("b.txt")).unwrap(),
            "user-edit\n"
        );
        let _ = fs::remove_dir_all(dir);
    }
}
