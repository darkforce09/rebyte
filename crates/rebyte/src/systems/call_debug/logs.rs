//! `rebyte logs <job>`: prints a job's log file, without `DEBUG` lines unless asked, and with
//! `--follow` keeps printing new lines until the job is no longer queued or running.

use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::time::Duration;

use rebyte_core::job_context::{LogLevel, emit_stdout};
use rebyte_core::{db_access as store, workspace as paths};
use rebyte_storage::{Database, JobState};

const FOLLOW_POLL: Duration = Duration::from_millis(500);

/// Whether a log line is printed: `DEBUG` lines only with `debug`.
pub(super) fn shown(line: &str, debug: bool) -> bool {
    debug || LogLevel::of_line(line) != Some(LogLevel::Debug)
}

fn job_is_live(job_id: i64) -> bool {
    let Ok(root) = paths::root() else {
        return false;
    };
    Database::open_ro(&store::db_path_for(&root))
        .ok()
        .and_then(|db| db.jobs().get(job_id).ok().flatten())
        .is_some_and(|job| matches!(job.state, JobState::Queued | JobState::Running))
}

/// Prints job `job_id`'s log; see the module docs.
pub fn show_job_log(job_id: i64, follow: bool, debug: bool) -> Result<i32, crate::Error> {
    let root = paths::root()?;
    let path = paths::job_log_path_for(&root, job_id);
    let file = std::fs::File::open(&path).map_err(|source| crate::Error::Io {
        op: "opening",
        path: path.clone(),
        source,
    })?;
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    loop {
        line.clear();
        let read = reader
            .read_line(&mut line)
            .map_err(|source| crate::Error::Io {
                op: "reading",
                path: path.clone(),
                source,
            })?;
        if read > 0 && line.ends_with('\n') {
            let text = line.trim_end_matches('\n');
            if shown(text, debug) {
                emit_stdout(text);
            }
            continue;
        }
        if read > 0 {
            // A partial last line: re-read it once the writer finishes it.
            let back = i64::try_from(read).unwrap_or(0);
            let _ = reader.seek(SeekFrom::Current(-back));
        }
        if !follow || !job_is_live(job_id) {
            if read > 0 && shown(line.trim_end(), debug) {
                emit_stdout(line.trim_end());
            }
            return Ok(0);
        }
        std::thread::sleep(FOLLOW_POLL);
    }
}
