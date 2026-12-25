//! TaskScheduler — job CRUD, due computation, execution.

use crate::cron::{self, CronExpr};
use crate::model::{CronFields, Job, JobKind, Schedule, State};
use crate::runner::{Clock, Runner};
use crate::state::StateStore;
use std::io;
use std::path::PathBuf;
use thiserror::Error;

/// Errors.
#[derive(Debug, Error)]
pub enum SchedulerError {
    /// Io.
    #[error("io: {0}")]
    Io(#[from] io::Error),
    /// State.
    #[error("state: {0}")]
    State(String),
    /// Bad cron expression.
    #[error("cron: {0}")]
    Cron(#[from] cron::CronError),
    /// Bad time spec.
    #[error("time: {0}")]
    Time(String),
    /// Not found.
    #[error("not found: job {0}")]
    NotFound(u64),
    /// Spawn failure.
    #[error("spawn: {0}")]
    Spawn(String),
}

/// The scheduler service.
pub struct TaskScheduler<C: Clock, R: Runner> {
    store: StateStore,
    clock: C,
    runner: R,
}

/// What `run_due` did.
#[derive(Debug, Clone)]
pub struct RunReport {
    /// Jobs executed.
    pub ran: Vec<u64>,
    /// Jobs skipped (disabled/none due).
    pub skipped: usize,
}

impl<C: Clock, R: Runner> TaskScheduler<C, R> {
    /// New scheduler.
    pub fn new(dir: impl Into<PathBuf>, clock: C, runner: R) -> Self {
        Self {
            store: StateStore::new(dir),
            clock,
            runner,
        }
    }

    /// Clock handle (for tests/inspection).
    pub fn clock(&self) -> &C {
        &self.clock
    }
    /// Runner handle (for tests/inspection).
    pub fn runner(&self) -> &R {
        &self.runner
    }

    fn load(&self) -> Result<State, SchedulerError> {
        self.store
            .load()
            .map_err(|e| SchedulerError::State(e.to_string()))
    }
    fn save(&self, s: &State) -> Result<(), SchedulerError> {
        self.store
            .save(s)
            .map_err(|e| SchedulerError::State(e.to_string()))
    }

    /// Add a cron job. `expr` is 5-field cron; `at` computed from clock.
    pub fn add_cron(&self, expr: &str, command: &str, user: &str) -> Result<Job, SchedulerError> {
        let ce = cron::parse(expr)?;
        let now = self.clock.now();
        let next = cron::next_after(&ce, now).unwrap_or(0);
        let mut s = self.load()?;
        let id = s.next_id;
        s.next_id += 1;
        let job = Job {
            id,
            kind: JobKind::Cron,
            schedule: Schedule::Cron(CronFields::from(&ce)),
            command: command.into(),
            user: user.into(),
            enabled: true,
            created: now,
            last_run: 0,
            last_result: String::new(),
            next_run: next,
            runs: 0,
        };
        s.jobs.push(job.clone());
        self.save(&s)?;
        Ok(job)
    }

    /// Add a one-shot `at` job. `spec` is `YYYY-MM-DD HH:MM` or unix seconds.
    pub fn add_at(&self, spec: &str, command: &str, user: &str) -> Result<Job, SchedulerError> {
        let at = if spec.chars().all(|c| c.is_ascii_digit()) {
            spec.parse::<u64>()
                .map_err(|_| SchedulerError::Time("bad epoch".into()))?
        } else {
            cron::parse_time(spec).map_err(SchedulerError::Time)?
        };
        let now = self.clock.now();
        let mut s = self.load()?;
        let id = s.next_id;
        s.next_id += 1;
        let job = Job {
            id,
            kind: JobKind::At,
            schedule: Schedule::At { at },
            command: command.into(),
            user: user.into(),
            enabled: true,
            created: now,
            last_run: 0,
            last_result: String::new(),
            next_run: at,
            runs: 0,
        };
        s.jobs.push(job.clone());
        self.save(&s)?;
        Ok(job)
    }

    /// List jobs.
    pub fn jobs(&self) -> Result<Vec<Job>, SchedulerError> {
        Ok(self.load()?.jobs)
    }

    /// Get job.
    pub fn job(&self, id: u64) -> Result<Job, SchedulerError> {
        self.load()?
            .job(id)
            .cloned()
            .ok_or(SchedulerError::NotFound(id))
    }

    /// Remove job.
    pub fn remove(&self, id: u64) -> Result<(), SchedulerError> {
        let mut s = self.load()?;
        if !s.jobs.iter().any(|j| j.id == id) {
            return Err(SchedulerError::NotFound(id));
        }
        s.jobs.retain(|j| j.id != id);
        self.save(&s)
    }

    /// Enable/disable job.
    pub fn set_enabled(&self, id: u64, on: bool) -> Result<Job, SchedulerError> {
        let mut s = self.load()?;
        let j = s
            .jobs
            .iter_mut()
            .find(|j| j.id == id)
            .ok_or(SchedulerError::NotFound(id))?;
        j.enabled = on;
        let out = j.clone();
        self.save(&s)?;
        Ok(out)
    }

    /// Recompute next_run for all cron jobs (call periodically / on clock change).
    pub fn recompute(&self) -> Result<usize, SchedulerError> {
        let mut s = self.load()?;
        let now = self.clock.now();
        let mut n = 0;
        for j in s.jobs.iter_mut() {
            if let Schedule::Cron(cf) = &j.schedule {
                let e = cf.expr();
                j.next_run = cron::next_after(&e, now).unwrap_or(0);
                n += 1;
            }
        }
        self.save(&s)?;
        Ok(n)
    }

    /// Jobs due at current clock time.
    pub fn due(&self) -> Result<Vec<Job>, SchedulerError> {
        let now = self.clock.now();
        Ok(self
            .load()?
            .jobs
            .into_iter()
            .filter(|j| j.enabled && j.next_run > 0 && j.next_run <= now)
            .collect())
    }

    /// Execute all due jobs. `dry_run` reports without spawning.
    pub fn run_due(&self, dry_run: bool) -> Result<RunReport, SchedulerError> {
        let due = self.due()?;
        let mut ran = Vec::new();
        let mut s = self.load()?;
        let now = self.clock.now();
        for d in &due {
            if dry_run {
                ran.push(d.id);
                continue;
            }
            match self.runner.spawn(&d.command) {
                Ok(pid) => {
                    if let Some(j) = s.jobs.iter_mut().find(|j| j.id == d.id) {
                        j.last_run = now;
                        j.runs += 1;
                        j.last_result = format!("spawned pid {pid}");
                        // advance schedule
                        match &j.schedule {
                            Schedule::Cron(cf) => {
                                let e: CronExpr = cf.expr();
                                j.next_run = cron::next_after(&e, now).unwrap_or(0);
                            }
                            Schedule::At { .. } => {
                                j.next_run = 0; // one-shot consumed
                            }
                        }
                    }
                    ran.push(d.id);
                }
                Err(e) => {
                    if let Some(j) = s.jobs.iter_mut().find(|j| j.id == d.id) {
                        j.last_result = format!("spawn failed: {e}");
                    }
                }
            }
        }
        if !dry_run {
            self.save(&s)?;
        }
        Ok(RunReport {
            ran,
            skipped: s.jobs.len().saturating_sub(due.len()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cron::parse_time;
    use crate::runner::{FakeClock, RecordingRunner};

    fn sched_at(t: &str) -> (tempfile::TempDir, TaskScheduler<FakeClock, RecordingRunner>) {
        let d = tempfile::tempdir().unwrap();
        let s = TaskScheduler::new(
            d.path().to_path_buf(),
            FakeClock::at(parse_time(t).unwrap()),
            RecordingRunner::default(),
        );
        (d, s)
    }

    #[test]
    fn add_cron_computes_next_run() {
        // Arrange
        let (_d, s) = sched_at("2024-01-01 00:00");
        // Act — daily 09:30
        let j = s.add_cron("30 9 * * *", "echo hi", "root").unwrap();
        // Assert
        assert_eq!(cron::fmt_time(j.next_run), "2024-01-01 09:30");
        assert_eq!(j.kind, JobKind::Cron);
    }

    #[test]
    fn add_at_accepts_datetime_and_epoch() {
        // Arrange
        let (_d, s) = sched_at("2024-01-01 00:00");
        // Act
        let j1 = s.add_at("2024-01-02 10:00", "cmd1", "u").unwrap();
        let j2 = s.add_at("1704150000", "cmd2", "u").unwrap();
        // Assert
        assert_eq!(j1.next_run, cron::parse_time("2024-01-02 10:00").unwrap());
        assert_eq!(j2.next_run, 1704150000);
    }

    #[test]
    fn bad_cron_rejected() {
        // Arrange
        let (_d, s) = sched_at("2024-01-01 00:00");
        // Act + Assert
        assert!(s.add_cron("not a cron", "x", "u").is_err());
    }

    #[test]
    fn run_due_executes_and_advances() {
        // Arrange — job at 00:05, clock at 00:00
        let (_d, s) = sched_at("2024-01-01 00:00");
        let j = s
            .add_at("2024-01-01 00:05", "touch /tmp/x", "root")
            .unwrap();
        // Act — advance past due, run
        s.clock().advance(600);
        let rep = s.run_due(false).unwrap();
        // Assert
        assert_eq!(rep.ran, vec![j.id]);
        assert_eq!(s.runner().spawned.lock().unwrap().len(), 1);
        let j2 = s.job(j.id).unwrap();
        assert_eq!(j2.runs, 1);
        assert_eq!(j2.next_run, 0); // one-shot consumed
    }

    #[test]
    fn cron_job_reschedules_after_run() {
        // Arrange — every minute cron
        let (_d, s) = sched_at("2024-01-01 00:00");
        let j = s.add_cron("* * * * *", "tick", "root").unwrap();
        // Act — advance 2 min, run due
        s.clock().advance(120);
        s.run_due(false).unwrap();
        // Assert — next_run advanced beyond now
        let j2 = s.job(j.id).unwrap();
        assert!(j2.next_run > s.clock().now());
        assert_eq!(j2.runs, 1);
    }

    #[test]
    fn dry_run_does_not_spawn_or_mutate() {
        // Arrange
        let (_d, s) = sched_at("2024-01-01 00:00");
        s.add_at("2024-01-01 00:01", "x", "u").unwrap();
        s.clock().advance(120);
        // Act
        let rep = s.run_due(true).unwrap();
        // Assert
        assert_eq!(rep.ran.len(), 1);
        assert!(s.runner().spawned.lock().unwrap().is_empty());
        assert_eq!(s.job(0).unwrap().runs, 0);
    }

    #[test]
    fn disable_skips_job() {
        // Arrange
        let (_d, s) = sched_at("2024-01-01 00:00");
        let j = s.add_at("2024-01-01 00:01", "x", "u").unwrap();
        s.set_enabled(j.id, false).unwrap();
        s.clock().advance(120);
        // Act
        let rep = s.run_due(false).unwrap();
        // Assert
        assert!(rep.ran.is_empty());
    }

    #[test]
    fn remove_and_recompute() {
        // Arrange
        let (_d, s) = sched_at("2024-01-01 00:00");
        let j = s.add_cron("0 * * * *", "hourly", "u").unwrap();
        s.clock().advance(7200);
        // Act
        s.recompute().unwrap();
        // Assert — next_run is next hour boundary after 02:00 → 03:00
        assert_eq!(
            cron::fmt_time(s.job(j.id).unwrap().next_run),
            "2024-01-01 03:00"
        );
        s.remove(j.id).unwrap();
        assert!(s.job(j.id).is_err());
    }

    #[test]
    fn spawn_failure_recorded_not_fatal() {
        // Arrange — runner that fails
        let d = tempfile::tempdir().unwrap();
        let r = RecordingRunner::default();
        *r.fail.lock().unwrap() = true;
        let s = TaskScheduler::new(
            d.path().to_path_buf(),
            FakeClock::at(parse_time("2024-01-01 00:00").unwrap()),
            r,
        );
        let j = s.add_at("2024-01-01 00:01", "x", "u").unwrap();
        s.clock().advance(120);
        // Act
        s.run_due(false).unwrap();
        // Assert — job still exists, error recorded
        assert!(s.job(j.id).unwrap().last_result.contains("spawn failed"));
    }
}
