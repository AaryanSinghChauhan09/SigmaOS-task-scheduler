//! Job model — cron recurring + at one-shot scheduled tasks.

use crate::cron::CronExpr;
use serde::{Deserialize, Serialize};

/// Job kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobKind {
    /// Recurring cron schedule.
    Cron,
    /// One-shot at a unix time.
    At,
}

/// Schedule representation (serde-friendly).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Schedule {
    /// Cron expression (stored as parsed fields).
    Cron(CronFields),
    /// One-shot unix time.
    At { at: u64 },
}

/// Serializable cron fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CronFields {
    /// Cron expression text (canonical).
    pub expr: String,
    /// Minutes.
    pub minutes: Vec<u32>,
    /// Hours.
    pub hours: Vec<u32>,
    /// Days of month.
    pub dom: Vec<u32>,
    /// Months.
    pub months: Vec<u32>,
    /// Days of week.
    pub dow: Vec<u32>,
}

impl From<&CronExpr> for CronFields {
    fn from(e: &CronExpr) -> Self {
        Self {
            expr: e.to_string(),
            minutes: e.minutes.clone(),
            hours: e.hours.clone(),
            dom: e.dom.clone(),
            months: e.months.clone(),
            dow: e.dow.clone(),
        }
    }
}

impl CronFields {
    /// Rebuild CronExpr.
    pub fn expr(&self) -> CronExpr {
        CronExpr {
            minutes: self.minutes.clone(),
            hours: self.hours.clone(),
            dom: self.dom.clone(),
            months: self.months.clone(),
            dow: self.dow.clone(),
        }
    }
}

/// A scheduled job.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    /// Unique id.
    pub id: u64,
    /// Kind.
    pub kind: JobKind,
    /// Schedule.
    pub schedule: Schedule,
    /// Shell command.
    pub command: String,
    /// Run-as user (informational; execution uses current user).
    pub user: String,
    /// Enabled flag.
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Creation time.
    pub created: u64,
    /// Last run time (0 = never).
    #[serde(default)]
    pub last_run: u64,
    /// Last result.
    #[serde(default)]
    pub last_result: String,
    /// Next scheduled run (0 = none/expired).
    #[serde(default)]
    pub next_run: u64,
    /// Run count.
    #[serde(default)]
    pub runs: u64,
}

fn yes() -> bool {
    true
}

impl Job {
    /// Cron expression text if this is a cron job.
    pub fn schedule_cron(&self) -> String {
        match &self.schedule {
            Schedule::Cron(cf) => cf.expr.clone(),
            Schedule::At { at } => format!("@{at}"),
        }
    }
}

/// Whole scheduler state.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct State {
    /// Jobs.
    pub jobs: Vec<Job>,
    /// Next job id.
    pub next_id: u64,
}

impl State {
    /// Find job.
    pub fn job(&self, id: u64) -> Option<&Job> {
        self.jobs.iter().find(|j| j.id == id)
    }
}
