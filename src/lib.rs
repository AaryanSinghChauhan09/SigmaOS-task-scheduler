//! SigmaOS-task-scheduler — cron/at job scheduling with persistent store.
//!
//! 5-field cron expressions + one-shot `at` jobs, atomic JSON state,
//! Clock/Runner abstractions for testability.
#![forbid(unsafe_code)]

pub mod cron;
pub mod manager;
pub mod model;
pub mod runner;
pub mod state;

pub use cron::{
    fmt_time, next_after, parse as parse_cron, parse_time, validate as validate_cron, CronError,
    CronExpr,
};
pub use manager::{RunReport, SchedulerError, TaskScheduler};
pub use model::{CronFields, Job, JobKind, Schedule, State};
pub use runner::{Clock, FakeClock, RecordingRunner, Runner, RunnerError, SysClock, SysRunner};
pub use state::StateStore;
