#![forbid(unsafe_code)]

//! sigmaos-task-scheduler — cron/at job scheduler CLI.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Arg, ArgAction, Command};
use serde_json::json;
use sigmaos_task_scheduler_lib::{SysClock, SysRunner, TaskScheduler};

fn main() -> ExitCode {
    let cli = Command::new("sigmaos-task-scheduler")
        .version(env!("CARGO_PKG_VERSION"))
        .about("Cron/at task scheduler with persistent job store")
        .arg(
            Arg::new("state-dir")
                .long("state-dir")
                .value_name("DIR")
                .env("SIGMAOS_TASKSCHED_STATE")
                .default_value("/var/lib/sigmaos-task-scheduler")
                .help("State directory"),
        )
        .arg(
            Arg::new("json")
                .long("json")
                .action(ArgAction::SetTrue)
                .global(true)
                .help("JSON output"),
        )
        .arg(
            Arg::new("user")
                .long("user")
                .env("USER")
                .default_value("root")
                .global(true)
                .help("Run-as user label"),
        )
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(
            Command::new("add-cron")
                .about("Add cron job")
                .arg(
                    Arg::new("expr")
                        .required(true)
                        .help("5-field cron: min hour dom mon dow"),
                )
                .arg(Arg::new("cmd").required(true).num_args(1..)),
        )
        .subcommand(
            Command::new("add-at")
                .about("Add one-shot job")
                .arg(
                    Arg::new("time")
                        .required(true)
                        .help("YYYY-MM-DD HH:MM or unix epoch"),
                )
                .arg(Arg::new("cmd").required(true).num_args(1..)),
        )
        .subcommand(Command::new("list").about("List jobs"))
        .subcommand(
            Command::new("remove").about("Remove job").arg(
                Arg::new("id")
                    .required(true)
                    .value_parser(clap::value_parser!(u64)),
            ),
        )
        .subcommand(
            Command::new("enable").about("Enable job").arg(
                Arg::new("id")
                    .required(true)
                    .value_parser(clap::value_parser!(u64)),
            ),
        )
        .subcommand(
            Command::new("disable").about("Disable job").arg(
                Arg::new("id")
                    .required(true)
                    .value_parser(clap::value_parser!(u64)),
            ),
        )
        .subcommand(
            Command::new("run-due").about("Run due jobs").arg(
                Arg::new("dry-run")
                    .long("dry-run")
                    .action(ArgAction::SetTrue),
            ),
        )
        .subcommand(Command::new("due").about("List currently-due jobs"))
        .subcommand(Command::new("recompute").about("Recompute next_run for cron jobs"))
        .subcommand(
            Command::new("validate-cron")
                .about("Validate a cron expression")
                .arg(Arg::new("expr").required(true)),
        )
        .subcommand(Command::new("status").about("Scheduler status"));

    let m = cli.get_matches();
    let dir = PathBuf::from(m.get_one::<String>("state-dir").unwrap());
    let json_mode = m.get_flag("json");
    let user = m.get_one::<String>("user").unwrap().clone();
    let sched = TaskScheduler::new(dir, SysClock, SysRunner);

    let result = match m.subcommand() {
        Some(("add-cron", a)) => cmd_add_cron(&sched, json_mode, &user, a),
        Some(("add-at", a)) => cmd_add_at(&sched, json_mode, &user, a),
        Some(("list", _)) => cmd_list(&sched, json_mode),
        Some(("remove", a)) => cmd_remove(&sched, json_mode, *a.get_one::<u64>("id").unwrap()),
        Some(("enable", a)) => {
            cmd_toggle(&sched, json_mode, *a.get_one::<u64>("id").unwrap(), true)
        }
        Some(("disable", a)) => {
            cmd_toggle(&sched, json_mode, *a.get_one::<u64>("id").unwrap(), false)
        }
        Some(("run-due", a)) => cmd_run_due(&sched, json_mode, a.get_flag("dry-run")),
        Some(("due", _)) => cmd_due(&sched, json_mode),
        Some(("recompute", _)) => cmd_recompute(&sched, json_mode),
        Some(("validate-cron", a)) => cmd_validate(a.get_one::<String>("expr").unwrap(), json_mode),
        Some(("status", _)) => cmd_status(&sched, json_mode),
        _ => unreachable!(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("sigmaos-task-scheduler: {e}");
            ExitCode::from(1)
        }
    }
}

fn out(j: bool, text: String, val: serde_json::Value) -> Result<(), String> {
    if j {
        println!("{}", serde_json::to_string_pretty(&val).unwrap());
    } else {
        print!("{text}");
    }
    Ok(())
}
fn merr(e: sigmaos_task_scheduler_lib::SchedulerError) -> String {
    e.to_string()
}
fn cmd_text(cmd: &clap::ArgMatches) -> String {
    cmd.get_many::<String>("cmd")
        .map(|v| v.cloned().collect::<Vec<_>>().join(" "))
        .unwrap_or_default()
}

fn cmd_add_cron(
    s: &TaskScheduler<SysClock, SysRunner>,
    j: bool,
    user: &str,
    a: &clap::ArgMatches,
) -> Result<(), String> {
    let job = s
        .add_cron(a.get_one::<String>("expr").unwrap(), &cmd_text(a), user)
        .map_err(merr)?;
    out(
        j,
        format!(
            "cron job #{} added: {} -> {}\n",
            job.id,
            job.schedule_cron(),
            job.command
        ),
        json!({"job": job}),
    )
}

fn cmd_add_at(
    s: &TaskScheduler<SysClock, SysRunner>,
    j: bool,
    user: &str,
    a: &clap::ArgMatches,
) -> Result<(), String> {
    let job = s
        .add_at(a.get_one::<String>("time").unwrap(), &cmd_text(a), user)
        .map_err(merr)?;
    out(
        j,
        format!(
            "at job #{} at {} -> {}\n",
            job.id,
            sigmaos_task_scheduler_lib::fmt_time(job.next_run),
            job.command
        ),
        json!({"job": job}),
    )
}

fn cmd_list(s: &TaskScheduler<SysClock, SysRunner>, j: bool) -> Result<(), String> {
    let jobs = s.jobs().map_err(merr)?;
    if j {
        return out(true, String::new(), json!({"jobs": jobs}));
    }
    for jb in jobs {
        println!(
            "#{} {:?} user={} enabled={} next={} runs={} cmd={}",
            jb.id,
            jb.kind,
            jb.user,
            jb.enabled,
            if jb.next_run > 0 {
                sigmaos_task_scheduler_lib::fmt_time(jb.next_run)
            } else {
                "-".into()
            },
            jb.runs,
            jb.command
        );
    }
    Ok(())
}

fn cmd_remove(s: &TaskScheduler<SysClock, SysRunner>, j: bool, id: u64) -> Result<(), String> {
    s.remove(id).map_err(merr)?;
    out(j, format!("job #{} removed\n", id), json!({"removed": id}))
}

fn cmd_toggle(
    s: &TaskScheduler<SysClock, SysRunner>,
    j: bool,
    id: u64,
    on: bool,
) -> Result<(), String> {
    let job = s.set_enabled(id, on).map_err(merr)?;
    out(
        j,
        format!("job #{} {}\n", id, if on { "enabled" } else { "disabled" }),
        json!({"job": job}),
    )
}

fn cmd_run_due(s: &TaskScheduler<SysClock, SysRunner>, j: bool, dry: bool) -> Result<(), String> {
    let rep = s.run_due(dry).map_err(merr)?;
    out(
        j,
        format!("ran {} jobs (dry={})\n", rep.ran.len(), dry),
        json!({"ran": rep.ran, "skipped": rep.skipped, "dry_run": dry}),
    )
}

fn cmd_due(s: &TaskScheduler<SysClock, SysRunner>, j: bool) -> Result<(), String> {
    let jobs = s.due().map_err(merr)?;
    if j {
        return out(true, String::new(), json!({"due": jobs}));
    }
    for jb in jobs {
        println!(
            "#{} due={} cmd={}",
            jb.id,
            sigmaos_task_scheduler_lib::fmt_time(jb.next_run),
            jb.command
        );
    }
    Ok(())
}

fn cmd_recompute(s: &TaskScheduler<SysClock, SysRunner>, j: bool) -> Result<(), String> {
    let n = s.recompute().map_err(merr)?;
    out(
        j,
        format!("recomputed {} cron jobs\n", n),
        json!({"recomputed": n}),
    )
}

fn cmd_validate(expr: &str, j: bool) -> Result<(), String> {
    match sigmaos_task_scheduler_lib::validate_cron(expr) {
        Ok(()) => out(
            j,
            format!("valid: {}\n", expr),
            json!({"valid": true, "expr": expr}),
        ),
        Err(e) => Err(format!("invalid cron '{expr}': {e}")),
    }
}

fn cmd_status(s: &TaskScheduler<SysClock, SysRunner>, j: bool) -> Result<(), String> {
    let jobs = s.jobs().map_err(merr)?;
    let enabled = jobs.iter().filter(|x| x.enabled).count();
    let due = s.due().map_err(merr)?.len();
    out(
        j,
        format!("jobs={} enabled={} due_now={}\n", jobs.len(), enabled, due),
        json!({"jobs": jobs.len(), "enabled": enabled, "due_now": due}),
    )
}
