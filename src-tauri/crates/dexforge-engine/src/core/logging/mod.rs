mod redaction;

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{reload, Layer};

use crate::core::error::{CoreError, CoreResult};
use crate::core::events::{AppEvent, EventBus};
use crate::core::time::now_millis;

pub use redaction::{Redactor, REDACTED};

const MAX_LOG_FILE_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl LogLevel {
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "trace" => Some(Self::Trace),
            "debug" => Some(Self::Debug),
            "info" => Some(Self::Info),
            "warn" | "warning" => Some(Self::Warn),
            "error" => Some(Self::Error),
            _ => None,
        }
    }

    fn filter(self) -> LevelFilter {
        match self {
            Self::Trace => LevelFilter::TRACE,
            Self::Debug => LevelFilter::DEBUG,
            Self::Info => LevelFilter::INFO,
            Self::Warn => LevelFilter::WARN,
            Self::Error => LevelFilter::ERROR,
        }
    }

    fn from_level(level: &Level) -> Self {
        match *level {
            Level::TRACE => Self::Trace,
            Level::DEBUG => Self::Debug,
            Level::INFO => Self::Info,
            Level::WARN => Self::Warn,
            Level::ERROR => Self::Error,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Trace => "TRACE",
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LogRecord {
    pub sequence: u64,
    pub timestamp: i64,
    pub level: LogLevel,
    pub target: String,
    pub message: String,
}

struct Sink {
    buffer: Mutex<VecDeque<LogRecord>>,
    capacity: usize,
    sequence: Mutex<u64>,
    redactor: Redactor,
    bus: Mutex<Option<EventBus>>,
    file: Mutex<Option<File>>,
    echo_stderr: bool,
}

impl Sink {
    fn push(&self, level: LogLevel, target: &str, message: &str) {
        let message = self.redactor.redact(message);
        let record = {
            let mut sequence = self.sequence.lock().unwrap_or_else(|p| p.into_inner());
            *sequence += 1;
            LogRecord {
                sequence: *sequence,
                timestamp: now_millis(),
                level,
                target: target.to_string(),
                message,
            }
        };
        {
            let mut buffer = self.buffer.lock().unwrap_or_else(|p| p.into_inner());
            if buffer.len() >= self.capacity {
                buffer.pop_front();
            }
            buffer.push_back(record.clone());
        }
        let line = format!(
            "{} {:5} {} {}",
            record.timestamp,
            record.level.label(),
            record.target,
            record.message
        );
        if let Some(file) = self.file.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
            let _ = writeln!(file, "{line}");
        }
        if self.echo_stderr {
            eprintln!("{line}");
        }
        let bus = self.bus.lock().unwrap_or_else(|p| p.into_inner()).clone();
        if let Some(bus) = bus {
            bus.publish(AppEvent::Log(record));
        }
    }
}

struct MessageVisitor {
    message: String,
    fields: String,
}

impl Visit for MessageVisitor {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message.push_str(value);
        } else {
            let _ = write!(self.fields, " {}={}", field.name(), value);
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let _ = write!(self.message, "{value:?}");
        } else {
            let _ = write!(self.fields, " {}={:?}", field.name(), value);
        }
    }
}

struct CaptureLayer {
    sink: Arc<Sink>,
}

impl<S: Subscriber> Layer<S> for CaptureLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let mut visitor = MessageVisitor {
            message: String::new(),
            fields: String::new(),
        };
        event.record(&mut visitor);
        let metadata = event.metadata();
        let text = format!("{}{}", visitor.message, visitor.fields);
        self.sink.push(
            LogLevel::from_level(metadata.level()),
            metadata.target(),
            &text,
        );
    }
}

#[derive(Debug, Clone)]
pub struct LoggingConfig {
    pub log_dir: Option<PathBuf>,
    pub level: LogLevel,
    pub buffer_capacity: usize,
    pub echo_stderr: bool,
}

impl Default for LoggingConfig {
    fn default() -> Self {
        Self {
            log_dir: None,
            level: LogLevel::Info,
            buffer_capacity: 5000,
            echo_stderr: cfg!(debug_assertions),
        }
    }
}

type FilterHandle = reload::Handle<LevelFilter, tracing_subscriber::Registry>;

#[derive(Clone)]
pub struct LoggingEngine {
    sink: Arc<Sink>,
    filter: Option<FilterHandle>,
    log_file: Option<PathBuf>,
    dispatch: Option<tracing::Dispatch>,
}

static GLOBAL: OnceLock<LoggingEngine> = OnceLock::new();

impl LoggingEngine {
    pub fn init_global(config: LoggingConfig) -> CoreResult<LoggingEngine> {
        if let Some(existing) = GLOBAL.get() {
            existing.set_level(config.level)?;
            return Ok(existing.clone());
        }
        let (engine, layer, filter_layer) = Self::build(config)?;
        tracing_subscriber::registry()
            .with(filter_layer)
            .with(layer)
            .try_init()
            .map_err(|error| {
                CoreError::Internal(format!("logging already initialised: {error}"))
            })?;
        let _ = GLOBAL.set(engine.clone());
        Ok(GLOBAL.get().cloned().unwrap_or(engine))
    }

    pub fn scoped(config: LoggingConfig) -> CoreResult<(LoggingEngine, tracing::Dispatch)> {
        let (mut engine, layer, filter_layer) = Self::build(config)?;
        let dispatch = tracing::Dispatch::new(
            tracing_subscriber::registry()
                .with(filter_layer)
                .with(layer),
        );
        engine.dispatch = Some(dispatch.clone());
        Ok((engine, dispatch))
    }

    pub fn dispatch(&self) -> Option<&tracing::Dispatch> {
        self.dispatch.as_ref()
    }

    fn build(
        config: LoggingConfig,
    ) -> CoreResult<(
        LoggingEngine,
        CaptureLayer,
        reload::Layer<LevelFilter, tracing_subscriber::Registry>,
    )> {
        let (file, log_file) = match &config.log_dir {
            Some(dir) => {
                let (file, path) = open_log_file(dir)?;
                (Some(file), Some(path))
            }
            None => (None, None),
        };
        let sink = Arc::new(Sink {
            buffer: Mutex::new(VecDeque::with_capacity(config.buffer_capacity.min(1024))),
            capacity: config.buffer_capacity.max(1),
            sequence: Mutex::new(0),
            redactor: Redactor::new(),
            bus: Mutex::new(None),
            file: Mutex::new(file),
            echo_stderr: config.echo_stderr,
        });
        let (filter_layer, handle) = reload::Layer::new(config.level.filter());
        let engine = LoggingEngine {
            sink: sink.clone(),
            filter: Some(handle),
            log_file,
            dispatch: None,
        };
        Ok((engine, CaptureLayer { sink }, filter_layer))
    }

    pub fn attach_bus(&self, bus: EventBus) {
        *self.sink.bus.lock().unwrap_or_else(|p| p.into_inner()) = Some(bus);
    }

    pub fn redactor(&self) -> &Redactor {
        &self.sink.redactor
    }

    pub fn log_file(&self) -> Option<&Path> {
        self.log_file.as_deref()
    }

    pub fn set_level(&self, level: LogLevel) -> CoreResult<()> {
        if let Some(handle) = &self.filter {
            handle
                .modify(|filter| *filter = level.filter())
                .map_err(|error| {
                    CoreError::Internal(format!("failed to change log level: {error}"))
                })?;
        }
        Ok(())
    }

    pub fn recent(&self, limit: usize) -> Vec<LogRecord> {
        let buffer = self.sink.buffer.lock().unwrap_or_else(|p| p.into_inner());
        let skip = buffer.len().saturating_sub(limit);
        buffer.iter().skip(skip).cloned().collect()
    }

    pub fn clear(&self) {
        self.sink
            .buffer
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clear();
    }

    pub fn record_frontend(&self, level: LogLevel, message: &str) {
        match level {
            LogLevel::Trace => tracing::trace!(target: "frontend", "{message}"),
            LogLevel::Debug => tracing::debug!(target: "frontend", "{message}"),
            LogLevel::Info => tracing::info!(target: "frontend", "{message}"),
            LogLevel::Warn => tracing::warn!(target: "frontend", "{message}"),
            LogLevel::Error => tracing::error!(target: "frontend", "{message}"),
        }
    }
}

fn open_log_file(dir: &Path) -> CoreResult<(File, PathBuf)> {
    std::fs::create_dir_all(dir).map_err(|error| {
        CoreError::io(format!("creating log directory {}", dir.display()), error)
    })?;
    let path = dir.join("dexforge.log");
    if let Ok(metadata) = std::fs::metadata(&path) {
        if metadata.len() > MAX_LOG_FILE_BYTES {
            let _ = std::fs::rename(&path, dir.join("dexforge.log.1"));
        }
    }
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| CoreError::io(format!("opening log file {}", path.display()), error))?;
    Ok((file, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scoped(level: LogLevel, dir: Option<PathBuf>) -> (LoggingEngine, tracing::Dispatch) {
        LoggingEngine::scoped(LoggingConfig {
            log_dir: dir,
            level,
            buffer_capacity: 3,
            echo_stderr: false,
        })
        .unwrap()
    }

    #[test]
    fn captured_events_are_redacted_everywhere() {
        let dir = tempfile::tempdir().unwrap();
        let (engine, dispatch) = scoped(LogLevel::Info, Some(dir.path().to_path_buf()));
        let bus = EventBus::default();
        let mut events = bus.subscribe();
        engine.attach_bus(bus);
        tracing::dispatcher::with_default(&dispatch, || {
            tracing::info!(
                command = "apksigner --ks-pass pass:hunter22",
                "signing with password=letmein"
            );
        });
        let records = engine.recent(10);
        assert_eq!(records.len(), 1);
        assert!(!records[0].message.contains("hunter22"));
        assert!(!records[0].message.contains("letmein"));
        assert!(records[0].message.contains(REDACTED));

        match events.try_recv().unwrap() {
            AppEvent::Log(record) => assert!(!record.message.contains("letmein")),
            other => panic!("unexpected event {other:?}"),
        }

        let file = std::fs::read_to_string(engine.log_file().unwrap()).unwrap();
        assert!(file.contains("signing with"));
        assert!(!file.contains("hunter22"));
        assert!(!file.contains("letmein"));
    }

    #[test]
    fn buffer_is_bounded_and_level_is_adjustable() {
        let (engine, dispatch) = scoped(LogLevel::Warn, None);
        tracing::dispatcher::with_default(&dispatch, || {
            tracing::info!("hidden");
            for index in 0..5 {
                tracing::warn!("visible {index}");
            }
        });
        let records = engine.recent(10);
        assert_eq!(records.len(), 3);
        assert_eq!(records[2].message, "visible 4");
        assert!(records.iter().all(|r| r.level == LogLevel::Warn));

        engine.set_level(LogLevel::Debug).unwrap();
        tracing::dispatcher::with_default(&dispatch, || tracing::debug!("now shown"));
        assert_eq!(engine.recent(1)[0].message, "now shown");
    }

    #[test]
    fn runtime_secrets_are_redacted() {
        let (engine, dispatch) = scoped(LogLevel::Info, None);
        engine.redactor().register_secret("Zebra!Keystore");
        tracing::dispatcher::with_default(&dispatch, || tracing::info!("opened Zebra!Keystore"));
        assert_eq!(engine.recent(1)[0].message, "opened [REDACTED]");
    }
}
