use std::fs::File;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use rikka_power_profiles::{Profile, ProfileHold};
use rustix::io::Errno;
use rustix::process::{Pid, WaitOptions, getpid, set_child_subreaper, wait};

use crate::error::{Error, Result};
use crate::plan::Plan;

const APPLICATION: &str = "rikka-wine";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exit {
    pub code: Option<i32>,
    pub signal: Option<i32>,
    pub elapsed: Duration,
}

pub fn supervise(plan: &Plan, log: &Path, performance: Option<&str>) -> Result<Exit> {
    let io = |source| Error::Io {
        path: log.to_path_buf(),
        source,
    };
    if let Some(folder) = log.parent() {
        std::fs::create_dir_all(folder).map_err(io)?;
    }
    let mut output = File::create(log).map_err(io)?;
    set_child_subreaper(Some(getpid())).map_err(|errno| Error::Spawn(errno.into()))?;
    let _hold = performance.and_then(|reason| {
        match ProfileHold::acquire(Profile::Performance, reason, APPLICATION) {
            Ok(hold) => Some(hold),
            Err(error) => {
                let _ = writeln!(output, "rikka-wine: {error}");
                None
            }
        }
    });
    let _ = writeln!(
        output,
        "rikka-wine: {} {}",
        plan.program.display(),
        plan.arguments.join(" ")
    );
    let errors = output.try_clone().map_err(io)?;
    let started = Instant::now();
    let child = plan
        .command()
        .stdin(Stdio::null())
        .stdout(output)
        .stderr(errors)
        .spawn()
        .map_err(Error::Spawn)?;
    let main = Pid::from_child(&child);
    drop(child);
    let mut exit = Exit {
        code: None,
        signal: None,
        elapsed: Duration::ZERO,
    };
    loop {
        match wait(WaitOptions::empty()) {
            Ok(Some((pid, status))) if pid == main => {
                exit.code = status.exit_status();
                exit.signal = status.terminating_signal();
            }
            Ok(_) | Err(Errno::INTR) => {}
            Err(Errno::CHILD) => break,
            Err(errno) => return Err(Error::Spawn(errno.into())),
        }
    }
    exit.elapsed = started.elapsed();
    Ok(exit)
}

#[must_use]
pub fn logs(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut logs: Vec<_> = entries
        .filter_map(std::result::Result::ok)
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "log")
        })
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    logs.sort_by_key(|(modified, _)| std::cmp::Reverse(*modified));
    logs.into_iter().map(|(_, path)| path).collect()
}

pub fn prune_logs(folder: &Path, kept: usize) {
    for path in logs(folder).into_iter().skip(kept) {
        if let Err(error) = std::fs::remove_file(&path) {
            tracing::debug!("failed to remove old log {}: {error}", path.display());
        }
    }
}
