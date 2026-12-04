//! Per-job log file (`.rebyte/logs/job-<id>.log`): every line a job emits, with a
//! UTC timestamp and a level, appended across resumes.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

/// Severity of a job log line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    /// Provider internals: pacing waits, transport retries, pool trips.
    Debug,
    /// Progress lines (the job's stdout).
    Info,
    /// Problems the job reports (the job's stderr).
    Warn,
}

impl LogLevel {
    /// The level's fixed-width tag as written in the file.
    pub fn tag(self) -> &'static str {
        match self {
            Self::Debug => "DEBUG",
            Self::Info => "INFO ",
            Self::Warn => "WARN ",
        }
    }

    /// The level a log line carries, read from its tag after the timestamp.
    pub fn of_line(line: &str) -> Option<Self> {
        let rest = line.split_once(' ')?.1;
        [Self::Debug, Self::Info, Self::Warn]
            .into_iter()
            .find(|level| rest.starts_with(level.tag().trim_end()))
    }
}

/// An open, append-only job log file.
pub struct JobLog {
    file: Mutex<File>,
}

impl JobLog {
    /// Opens (creating it and its folder) the log file at `path` for appending.
    pub fn open(path: &Path) -> std::io::Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(Self {
            file: Mutex::new(file),
        })
    }

    /// Appends `text`, one timestamped line per line of text; write errors are ignored so a
    /// full disk never stops the job.
    pub fn write(&self, level: LogLevel, text: &str) {
        let stamp = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ");
        let mut block = String::with_capacity(text.len() + 32);
        for line in text.lines() {
            block.push_str(&format!("{stamp} {} {line}\n", level.tag()));
        }
        if text.is_empty() {
            block.push_str(&format!("{stamp} {}\n", level.tag()));
        }
        let mut file = self.file.lock().unwrap_or_else(|err| err.into_inner());
        let _ = file.write_all(block.as_bytes());
    }
}
