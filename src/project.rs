//! Offline project discovery. Names and bounded structure, not secrets or arbitrary instructions.
use crate::contracts::{Role, SCHEMA_VERSION};
use crate::path_policy;
use crate::store;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuratedContext {
    pub project_name: String,
    pub domain: String,
    pub goal: String,
    pub complexity: String,
    pub signals: Vec<String>,
    pub test_commands: Vec<String>,
    pub manifest_excerpts: Vec<(String, String)>,
    pub context_digest: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleSpec {
    pub role: Role,
    pub specialization: String,
    pub task_classes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub schema_version: u32,
    pub name: String,
    pub domain: String,
    pub goal: String,
    pub signals: Vec<String>,
    pub scanned_files: usize,
    pub scan_truncated: bool,
    pub roles: Vec<RoleSpec>,
    pub disabled_providers: Vec<String>,
    #[serde(default)]
    pub test_commands: Vec<String>,
    #[serde(default)]
    pub artifact_types: Vec<String>,
    #[serde(default)]
    pub deterministic_ops: Vec<String>,
    #[serde(default)]
    pub complexity: String,
}

const SKIP: &[&str] = &[
    ".git",
    ".crewweave",
    "node_modules",
    "target",
    "vendor",
    "dist",
    "build",
    ".venv",
    "venv",
    "__pycache__",
    ".cache",
    ".idea",
];

fn walk(
    root: &Path,
    dir: &Path,
    depth: usize,
    count: &mut usize,
    signals: &mut Vec<String>,
    truncated: &mut bool,
) {
    if depth > 6 {
        *truncated = true;
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    // No symlink traversal or arbitrary file reads.
    for entry in entries.flatten() {
        if *count >= 3000 {
            *truncated = true;
            return;
        }
        *count += 1;
        let name = entry.file_name().to_string_lossy().into_owned();
        if SKIP.contains(&name.as_str()) || name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if crate::path_policy::is_reparse_or_symlink(&meta) {
            continue;
        }
        let kind = meta.file_type();
        if kind.is_dir() {
            walk(root, &path, depth + 1, count, signals, truncated);
        } else if kind.is_file() {
            let lower = name.to_ascii_lowercase();
            let significant = [
                "cargo.toml",
                "package.json",
                "pyproject.toml",
                "go.mod",
                "pubspec.yaml",
                "build.gradle",
                "pom.xml",
                "requirements.txt",
                "readme.md",
            ]
            .contains(&lower.as_str())
                || lower.ends_with(".csv")
                || lower.ends_with(".ipynb")
                || lower.ends_with(".rs")
                || lower.ends_with(".ts")
                || lower.ends_with(".py")
                || lower.ends_with(".md")
                || lower.ends_with(".mp3")
                || lower.ends_with(".wav");
            if significant && signals.len() < 128 {
                if let Ok(relative) = path.strip_prefix(root) {
                    signals.push(relative.to_string_lossy().into_owned());
                }
            }
        }
    }
}

pub fn inspect(root: &Path, goal: &str, disabled: Vec<String>) -> Project {
    let mut count = 0;
    let mut signals = Vec::new();
    let mut truncated = false;
    walk(root, root, 0, &mut count, &mut signals, &mut truncated);
    signals.sort();
    let text = format!(
        "{} {}",
        root.file_name().unwrap_or_default().to_string_lossy(),
        goal
    )
    .to_ascii_lowercase();
    let software = signals.iter().any(|path| {
        [
            "Cargo.toml",
            "package.json",
            "pyproject.toml",
            "go.mod",
            "pubspec.yaml",
            "build.gradle",
            "pom.xml",
            ".rs",
            ".ts",
            ".py",
        ]
        .iter()
        .any(|suffix| path.ends_with(suffix))
    });
    let domain = if [
        "song", "music", "lyrics", "audio", "novel", "story", "video", "content",
    ]
    .iter()
    .any(|word| text.contains(word))
    {
        "content"
    } else if ["research", "investigate", "literature review"]
        .iter()
        .any(|word| text.contains(word))
    {
        "research"
    } else if ["data analysis", "dataset", "analytics"]
        .iter()
        .any(|word| text.contains(word))
        || signals
            .iter()
            .any(|path| path.ends_with(".csv") || path.ends_with(".ipynb"))
    {
        "data"
    } else if software {
        "software"
    } else {
        "general"
    };
    let (specialist, reviewer, classes) = match domain {
        "software" => (
            "Software engineer",
            "Code and test reviewer",
            vec!["implementation", "bug fix", "tests"],
        ),
        "content" => (
            "Content creator",
            "Editorial and factual reviewer",
            vec!["drafting", "creative production", "revision"],
        ),
        "research" => (
            "Research analyst",
            "Evidence reviewer",
            vec!["research", "source synthesis", "analysis"],
        ),
        "data" => (
            "Data analyst",
            "Reproducibility reviewer",
            vec!["data cleaning", "analysis", "validation"],
        ),
        _ => (
            "Domain specialist",
            "Independent reviewer",
            vec!["execution", "analysis"],
        ),
    };
    let lower_goal = goal.to_ascii_lowercase();
    let complexity = if lower_goal.split_whitespace().count() <= 6
        && !lower_goal.contains("and")
        && signals.len() <= 2
    {
        "simple".to_owned()
    } else if signals.len() >= 10 || lower_goal.split_whitespace().count() >= 18 {
        "multi_stage".to_owned()
    } else {
        "standard".to_owned()
    };
    let roles = roles_for_domain(domain, &complexity, specialist, reviewer, &classes);

    let test_commands = detect_test_commands(root, &signals);
    let artifact_types = match domain {
        "software" => vec!["source".into(), "tests".into(), "diff".into()],
        "content" => vec!["markdown".into(), "editorial".into()],
        "research" => vec!["report".into(), "evidence".into()],
        "data" => vec!["analysis".into(), "metrics".into()],
        _ => vec!["report".into()],
    };
    let deterministic_ops = match domain {
        "software" => vec![
            "sha256-digest".into(),
            "diff".into(),
            "allowed-test-command".into(),
        ],
        _ => vec!["sha256-digest".into(), "diff".into()],
    };

    Project {
        schema_version: SCHEMA_VERSION,
        name: root
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        domain: domain.into(),
        goal: goal.into(),
        signals,
        scanned_files: count,
        scan_truncated: truncated,
        roles,
        disabled_providers: disabled,
        test_commands,
        artifact_types,
        deterministic_ops,
        complexity,
    }
}

fn read_bounded_manifest(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > 64 * 1024 {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let slice = &bytes[..bytes.len().min(8192)];
    Some(String::from_utf8_lossy(slice).into_owned())
}

fn detect_test_commands(root: &Path, signals: &[String]) -> Vec<String> {
    let mut cmds = Vec::new();
    if signals.iter().any(|s| s.eq_ignore_ascii_case("Cargo.toml")) {
        cmds.push("cargo test".to_owned());
    }
    if signals
        .iter()
        .any(|s| s.eq_ignore_ascii_case("package.json"))
    {
        if let Some(pkg) = read_bounded_manifest(&root.join("package.json")) {
            if pkg.contains("\"test\"") {
                cmds.push("npm test".to_owned());
            }
        }
    }
    if signals
        .iter()
        .any(|s| s.eq_ignore_ascii_case("pyproject.toml"))
    {
        cmds.push("pytest".to_owned());
    }
    cmds
}

fn roles_for_domain(
    domain: &str,
    complexity: &str,
    specialist: &str,
    reviewer: &str,
    classes: &[&str],
) -> Vec<RoleSpec> {
    if complexity == "simple" && domain == "general" {
        return vec![RoleSpec {
            role: Role::Specialist,
            specialization: "Focused single-agent deliverable".into(),
            task_classes: vec!["execution".into(), "summarization".into()],
        }];
    }
    match domain {
        "software" => vec![
            RoleSpec {
                role: Role::Specialist,
                specialization: specialist.into(),
                task_classes: classes.iter().map(|s| (*s).to_owned()).collect(),
            },
            RoleSpec {
                role: Role::Assistant,
                specialization: "Deterministic test and build verifier".into(),
                task_classes: vec!["testing".into(), "verification".into()],
            },
            RoleSpec {
                role: Role::Reviewer,
                specialization: reviewer.into(),
                task_classes: vec!["review".into(), "verification".into()],
            },
        ],
        "content" => vec![
            RoleSpec {
                role: Role::Specialist,
                specialization: specialist.into(),
                task_classes: classes.iter().map(|s| (*s).to_owned()).collect(),
            },
            RoleSpec {
                role: Role::Reviewer,
                specialization: reviewer.into(),
                task_classes: vec!["fact_checking".into(), "review".into()],
            },
            RoleSpec {
                role: Role::Manager,
                specialization: "Editorial coordinator".into(),
                task_classes: vec!["planning".into(), "editing".into()],
            },
        ],
        "research" | "data" => vec![
            RoleSpec {
                role: Role::Specialist,
                specialization: specialist.into(),
                task_classes: classes.iter().map(|s| (*s).to_owned()).collect(),
            },
            RoleSpec {
                role: Role::Reviewer,
                specialization: reviewer.into(),
                task_classes: vec!["review".into(), "verification".into()],
            },
        ],
        _ => vec![
            RoleSpec {
                role: Role::Manager,
                specialization: "Task planner".into(),
                task_classes: vec!["planning".into()],
            },
            RoleSpec {
                role: Role::Specialist,
                specialization: specialist.into(),
                task_classes: classes.iter().map(|s| (*s).to_owned()).collect(),
            },
            RoleSpec {
                role: Role::Reviewer,
                specialization: reviewer.into(),
                task_classes: vec!["review".into()],
            },
        ],
    }
}

fn is_sensitive_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with(".env")
        || lower.contains("secret")
        || lower.contains("token")
        || lower.contains("credential")
        || lower.ends_with(".key")
        || lower.ends_with(".pem")
        || lower.ends_with(".pfx")
}

pub fn curate_context(root: &Path, project: &Project) -> CuratedContext {
    let mut excerpts = Vec::new();
    let mut total_bytes = 0usize;
    let candidates = [
        "Cargo.toml",
        "package.json",
        "pyproject.toml",
        "README.md",
        "AGENTS.md",
    ];
    for name in candidates {
        if is_sensitive_filename(name) || total_bytes >= 12 * 1024 {
            continue;
        }
        let Ok(rel) = path_policy::validate_rel_path(name) else {
            continue;
        };
        if path_policy::verify_containment(root, &rel).is_err() {
            continue;
        }
        if let Some(text) = read_bounded_manifest(&root.join(&rel)) {
            let take = text.chars().take(2048).collect::<String>();
            total_bytes += take.len();
            excerpts.push((name.to_owned(), take));
        }
    }
    let payload = serde_json::json!({
        "project_name": project.name,
        "domain": project.domain,
        "goal": project.goal,
        "signals": project.signals,
        "test_commands": project.test_commands,
        "excerpts": excerpts,
    });
    let context_digest = store::digest(&serde_json::to_vec(&payload).unwrap_or_default());
    CuratedContext {
        project_name: project.name.clone(),
        domain: project.domain.clone(),
        goal: project.goal.clone(),
        complexity: project.complexity.clone(),
        signals: project.signals.iter().take(40).cloned().collect(),
        test_commands: project.test_commands.clone(),
        manifest_excerpts: excerpts,
        context_digest,
    }
}
