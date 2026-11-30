use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::io::{AsyncBufReadExt, BufReader, Lines};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

use crate::core::error::{CoreError, CoreResult};

#[derive(Debug, Clone)]
pub struct CommandSpec {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    pub env: Vec<(OsString, OsString)>,
    pub current_dir: Option<PathBuf>,
    pub timeout: Duration,
}

impl CommandSpec {
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            env: Vec::new(),
            current_dir: None,
            timeout: Duration::from_secs(60),
        }
    }

    pub fn arg(mut self, value: impl Into<OsString>) -> Self {
        self.args.push(value.into());
        self
    }

    pub fn args<I, S>(mut self, values: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        self.args.extend(values.into_iter().map(Into::into));
        self
    }

    pub fn env(mut self, key: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.env.push((key.into(), value.into()));
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn display(&self) -> String {
        let mut parts = vec![self.program.display().to_string()];
        parts.extend(
            self.args
                .iter()
                .map(|arg| arg.to_string_lossy().into_owned()),
        );
        parts.join(" ")
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessOutput {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u64,
}

impl ProcessOutput {
    pub fn success(&self) -> bool {
        self.exit_code == Some(0)
    }

    pub fn combined(&self) -> String {
        match (self.stdout.trim().is_empty(), self.stderr.trim().is_empty()) {
            (false, false) => format!("{}\n{}", self.stdout.trim_end(), self.stderr.trim_end()),
            (false, true) => self.stdout.trim_end().to_string(),
            (true, false) => self.stderr.trim_end().to_string(),
            (true, true) => String::new(),
        }
    }
}

fn build_command(spec: &CommandSpec) -> Command {
    let mut command = Command::new(&spec.program);
    command
        .args(&spec.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    for (key, value) in &spec.env {
        command.env(key, value);
    }
    if let Some(dir) = &spec.current_dir {
        command.current_dir(dir);
    }
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

pub async fn run_process(
    spec: &CommandSpec,
    cancel: Option<&CancellationToken>,
) -> CoreResult<ProcessOutput> {
    let mut command = build_command(spec);
    let started = Instant::now();
    let child = command
        .spawn()
        .map_err(|error| CoreError::io(format!("starting `{}`", spec.program.display()), error))?;
    let never = CancellationToken::new();
    let token = cancel.unwrap_or(&never);

    let output = tokio::select! {
        biased;
        _ = token.cancelled() => return Err(CoreError::Cancelled),
        result = tokio::time::timeout(spec.timeout, child.wait_with_output()) => match result {
            Ok(output) => output.map_err(|error| CoreError::io(format!("running `{}`", spec.program.display()), error))?,
            Err(_) => return Err(CoreError::Timeout { seconds: spec.timeout.as_secs() }),
        },
    };

    Ok(ProcessOutput {
        exit_code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputStream {
    Stdout,
    Stderr,
}

pub async fn run_process_streaming(
    spec: &CommandSpec,
    cancel: &CancellationToken,
    mut on_line: impl FnMut(OutputStream, &str) + Send,
) -> CoreResult<ProcessOutput> {
    let mut command = build_command(spec);
    let started = Instant::now();
    let mut child = command
        .spawn()
        .map_err(|error| CoreError::io(format!("starting `{}`", spec.program.display()), error))?;
    let running = |error| CoreError::io(format!("running `{}`", spec.program.display()), error);
    let mut stdout_lines = child.stdout.take().map(|out| BufReader::new(out).lines());
    let mut stderr_lines = child.stderr.take().map(|err| BufReader::new(err).lines());
    let mut stdout = String::new();
    let mut stderr = String::new();

    let collect = async {
        while stdout_lines.is_some() || stderr_lines.is_some() {
            let (stream, line) = tokio::select! {
                line = next_line(&mut stdout_lines) => (OutputStream::Stdout, line.map_err(running)?),
                line = next_line(&mut stderr_lines) => (OutputStream::Stderr, line.map_err(running)?),
            };
            let Some(line) = line else {
                match stream {
                    OutputStream::Stdout => stdout_lines = None,
                    OutputStream::Stderr => stderr_lines = None,
                }
                continue;
            };
            on_line(stream, &line);
            let target = match stream {
                OutputStream::Stdout => &mut stdout,
                OutputStream::Stderr => &mut stderr,
            };
            target.push_str(&line);
            target.push('\n');
        }
        child.wait().await.map_err(running)
    };

    let status = tokio::select! {
        biased;
        _ = cancel.cancelled() => return Err(CoreError::Cancelled),
        result = tokio::time::timeout(spec.timeout, collect) => match result {
            Ok(status) => status?,
            Err(_) => return Err(CoreError::Timeout { seconds: spec.timeout.as_secs() }),
        },
    };

    Ok(ProcessOutput {
        exit_code: status.code(),
        stdout,
        stderr,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

async fn next_line<R: tokio::io::AsyncBufRead + Unpin>(
    lines: &mut Option<Lines<R>>,
) -> std::io::Result<Option<String>> {
    match lines {
        Some(lines) => lines.next_line().await,
        None => std::future::pending().await,
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn captures_output_and_exit_code() {
        let spec = CommandSpec::new("sh").args(["-c", "echo out; echo err 1>&2; exit 3"]);
        let output = run_process(&spec, None).await.unwrap();
        assert_eq!(output.exit_code, Some(3));
        assert_eq!(output.stdout.trim(), "out");
        assert_eq!(output.stderr.trim(), "err");
    }

    #[tokio::test]
    async fn enforces_timeout() {
        let spec = CommandSpec::new("sh")
            .args(["-c", "sleep 30"])
            .timeout(Duration::from_millis(200));
        assert!(matches!(
            run_process(&spec, None).await,
            Err(CoreError::Timeout { .. })
        ));
    }

    #[tokio::test]
    async fn honours_cancellation() {
        let token = CancellationToken::new();
        let spec = CommandSpec::new("sh").args(["-c", "sleep 30"]);
        let trigger = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            trigger.cancel();
        });
        assert!(matches!(
            run_process(&spec, Some(&token)).await,
            Err(CoreError::Cancelled)
        ));
    }

    #[tokio::test]
    async fn streams_lines_from_both_outputs() {
        let spec =
            CommandSpec::new("sh").args(["-c", "echo one; echo two 1>&2; echo three; exit 4"]);
        let mut seen = Vec::new();
        let output = run_process_streaming(&spec, &CancellationToken::new(), |stream, line| {
            seen.push((stream, line.to_string()))
        })
        .await
        .unwrap();
        assert_eq!(output.exit_code, Some(4));
        assert_eq!(output.stdout, "one\nthree\n");
        assert_eq!(output.stderr, "two\n");
        assert_eq!(seen.len(), 3);
        assert!(seen.contains(&(OutputStream::Stderr, "two".to_string())));
    }

    #[tokio::test]
    async fn streaming_honours_cancellation() {
        let token = CancellationToken::new();
        let trigger = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            trigger.cancel();
        });
        let spec = CommandSpec::new("sh").args(["-c", "echo started; sleep 30"]);
        assert!(matches!(
            run_process_streaming(&spec, &token, |_, _| {}).await,
            Err(CoreError::Cancelled)
        ));
    }

    #[tokio::test]
    async fn reports_missing_program() {
        let spec = CommandSpec::new("/definitely/not/a/program");
        assert!(matches!(
            run_process(&spec, None).await,
            Err(CoreError::Io { .. })
        ));
    }
}
