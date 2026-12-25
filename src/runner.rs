//! Clock + runner abstractions (testability).

use std::io;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Clock abstraction.
pub trait Clock {
    /// Current unix seconds.
    fn now(&self) -> u64;
}

/// System clock.
pub struct SysClock;

impl Clock for SysClock {
    fn now(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }
}

/// Deterministic clock for tests.
#[derive(Debug)]
pub struct FakeClock {
    /// Current time.
    pub now: Mutex<u64>,
}

impl FakeClock {
    /// New at t.
    pub fn at(t: u64) -> Self {
        Self { now: Mutex::new(t) }
    }
    /// Advance time.
    pub fn advance(&self, secs: u64) {
        *self.now.lock().unwrap() += secs;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> u64 {
        *self.now.lock().unwrap()
    }
}

/// Errors spawning jobs.
#[derive(Debug, thiserror::Error)]
pub enum RunnerError {
    /// Io failure.
    #[error("io: {0}")]
    Io(#[from] io::Error),
}

/// Spawns scheduled commands.
pub trait Runner {
    /// Spawn `sh -c command` detached; return pid.
    fn spawn(&self, command: &str) -> Result<u32, RunnerError>;
}

/// Production runner.
pub struct SysRunner;

impl Runner for SysRunner {
    fn spawn(&self, command: &str) -> Result<u32, RunnerError> {
        let child = Command::new("sh")
            .args(["-c", command])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(child.id())
    }
}

/// Recording fake: logs commands, returns synthetic pids.
#[derive(Debug, Default)]
pub struct RecordingRunner {
    /// Spawned commands.
    pub spawned: Mutex<Vec<String>>,
    /// Next pid.
    pub next_pid: Mutex<u32>,
    /// Fail spawns.
    pub fail: Mutex<bool>,
}

impl Runner for RecordingRunner {
    fn spawn(&self, command: &str) -> Result<u32, RunnerError> {
        if *self.fail.lock().unwrap() {
            return Err(RunnerError::Io(io::Error::other("spawn denied")));
        }
        self.spawned.lock().unwrap().push(command.to_string());
        let mut p = self.next_pid.lock().unwrap();
        *p += 1;
        Ok(*p)
    }
}
