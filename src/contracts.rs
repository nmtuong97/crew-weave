//! Provider-neutral, versioned runtime contracts.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tier {
    Economy,
    Balanced,
    Expert,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscoveryStatus {
    Detected,
    AdapterRequired,
    Verified,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    Unsupported,
    Unavailable,
    AuthRequired,
    QuotaExhausted,
    PolicyDenied,
    Timeout,
    InvalidOutput,
    Transient,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentError {
    pub kind: ErrorKind,
    pub message: String,
}

impl AgentError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for AgentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.message)
    }
}

impl std::error::Error for AgentError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    pub display_name: String,
    pub efforts: Vec<String>,
    pub tier: Tier,
    // Tier is a routing estimate, not a provider quality or pricing claim.
    pub tier_source: String,
    pub source: String,
    pub quota_remaining: Option<u64>,
    pub credit_multiplier: Option<String>,
    #[serde(default)]
    pub credit_multiplier_source: Option<String>,
    // Empty means the CLI did not report input modalities.
    #[serde(default)]
    pub input_modalities: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageWindow {
    pub bucket: String,
    pub window: String,
    pub used_percent: f64,
    pub duration_minutes: Option<u64>,
    pub resets_at: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageSnapshot {
    pub source: String,
    pub observed_at: u64,
    pub windows: Vec<UsageWindow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelMetadata {
    pub models: Vec<Model>,
    pub usage: Option<UsageSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Executable {
    pub path: PathBuf,
    pub bytes: u64,
    pub modified_ns: u128,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    ReadOnly,
    WorkspaceWrite,
    ProviderNativeReview,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Provider {
    pub id: String,
    pub executable: Executable,
    pub status: DiscoveryStatus,
    pub version: Option<String>,
    pub models: Vec<Model>,
    pub permissions: Vec<Permission>,
    pub manual_by_default: bool,
    #[serde(default)]
    pub human_handoff_only: bool,
    pub error: Option<AgentError>,
    pub verified_at: Option<u64>,
    #[serde(default)]
    pub usage: Option<UsageSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Inventory {
    pub schema_version: u32,
    pub scanned_at: u64,
    pub providers: Vec<Provider>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Architect,
    Manager,
    Specialist,
    Reviewer,
    Assistant,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Self::Architect => "architect",
            Self::Manager => "manager",
            Self::Specialist => "specialist",
            Self::Reviewer => "reviewer",
            Self::Assistant => "assistant",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRequest {
    pub schema_version: u32,
    pub run_id: String,
    pub task_id: String,
    pub role: Role,
    pub workspace: PathBuf,
    pub prompt: String,
    pub model: String,
    pub effort: Option<String>,
    pub permission: Permission,
    pub timeout_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentResult {
    pub schema_version: u32,
    pub provider: String,
    pub model: String,
    pub response: String,
    pub session_id: Option<String>,
    pub elapsed_ms: u128,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    #[serde(default)]
    pub attested_model: Option<String>,
    #[serde(default)]
    pub usage_provenance: Option<String>,
    #[serde(default)]
    pub usage_valid: bool,
}

/// Redacted structural diagnostics for an explicitly supplied CLI output file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseDiagnostic {
    pub encoding: String,
    pub output_bytes: usize,
    pub terminal_status: Option<String>,
    pub response_bytes: Option<usize>,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub error: Option<AgentError>,
}

pub type AgentOutcome<T> = Result<T, AgentError>;

pub trait AgentAdapter: Send + Sync {
    fn id(&self) -> &str;
    fn executables(&self) -> &'static [&'static str];
    fn permissions(&self) -> &'static [Permission];
    fn explicit_executable(&self) -> Option<&Executable> {
        None
    }
    fn manual_by_default(&self) -> bool {
        false
    }
    /// A human-only adapter may be discovered but cannot enter an automated run.
    fn human_handoff_only(&self) -> bool {
        false
    }
    fn diagnose_response(&self, _bytes: &[u8]) -> AgentOutcome<ResponseDiagnostic> {
        Err(AgentError::new(
            ErrorKind::Unsupported,
            "offline response diagnostics unavailable for this adapter",
        ))
    }
    fn list_models(&self, exe: &Executable, cwd: &std::path::Path) -> AgentOutcome<Vec<Model>>;
    fn inspect(&self, exe: &Executable, cwd: &std::path::Path) -> AgentOutcome<ModelMetadata> {
        Ok(ModelMetadata {
            models: self.list_models(exe, cwd)?,
            usage: None,
        })
    }
    fn execute(&self, exe: &Executable, request: &AgentRequest) -> AgentOutcome<AgentResult>;
}
