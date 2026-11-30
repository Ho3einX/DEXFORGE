use serde::Serialize;
use std::path::PathBuf;

pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("I/O error while {context}: {source}")]
    Io {
        context: String,
        #[source]
        source: std::io::Error,
    },
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("database migration {version} failed: {reason}")]
    Migration { version: u32, reason: String },
    #[error("invalid setting `{key}`: {reason}")]
    InvalidSetting { key: String, reason: String },
    #[error("tool `{tool}` is not available. Open Tools > Toolchain Manager to detect it or set its path")]
    ToolNotFound { tool: String },
    #[error("tool `{tool}` failed with exit code {code:?}: {stderr}")]
    ToolFailed {
        tool: String,
        code: Option<i32>,
        stderr: String,
    },
    #[error("unknown tool `{0}`")]
    UnknownTool(String),
    #[error("path does not exist: {0}")]
    PathNotFound(PathBuf),
    #[error("invalid APK: {0}")]
    InvalidApk(String),
    #[error("project {0} was not found")]
    ProjectNotFound(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("{} saved edit(s) would be replaced: {}. Confirm to overwrite them", .files.len(), summarize(.files))]
    EditsWouldBeLost { files: Vec<String> },
    #[error("job {0} was not found")]
    JobNotFound(String),
    #[error("operation was cancelled")]
    Cancelled,
    #[error("operation timed out after {seconds} s")]
    Timeout { seconds: u64 },
    #[error("{0} is not implemented yet")]
    NotImplemented(&'static str),
    #[error("internal error: {0}")]
    Internal(String),
}

fn summarize(files: &[String]) -> String {
    const SHOWN: usize = 3;
    let mut text = files
        .iter()
        .take(SHOWN)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    if files.len() > SHOWN {
        text.push_str(&format!(" and {} more", files.len() - SHOWN));
    }
    text
}

impl CoreError {
    pub fn io(context: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Io { .. } => "io",
            Self::Database(_) => "database",
            Self::Serialization(_) => "serialization",
            Self::Migration { .. } => "migration",
            Self::InvalidSetting { .. } => "invalid_setting",
            Self::ToolNotFound { .. } => "tool_not_found",
            Self::ToolFailed { .. } => "tool_failed",
            Self::UnknownTool(_) => "unknown_tool",
            Self::PathNotFound(_) => "path_not_found",
            Self::InvalidApk(_) => "invalid_apk",
            Self::ProjectNotFound(_) => "project_not_found",
            Self::InvalidInput(_) => "invalid_input",
            Self::EditsWouldBeLost { .. } => "edits_would_be_lost",
            Self::JobNotFound(_) => "job_not_found",
            Self::Cancelled => "cancelled",
            Self::Timeout { .. } => "timeout",
            Self::NotImplemented(_) => "not_implemented",
            Self::Internal(_) => "internal",
        }
    }

    pub fn payload(&self) -> ErrorPayload {
        ErrorPayload {
            code: self.code().to_string(),
            message: self.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct ErrorPayload {
    pub code: String,
    pub message: String,
}

impl From<CoreError> for ErrorPayload {
    fn from(value: CoreError) -> Self {
        value.payload()
    }
}

impl Serialize for CoreError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.payload().serialize(serializer)
    }
}
