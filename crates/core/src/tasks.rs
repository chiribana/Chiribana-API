//! One short-lived worker per accepted job. No shell, executable path or arbitrary arguments
//! are accepted from the task caller. Only the worker owns its child process.
use crate::{contract::ApiError, events, pagination, provider, registry::Registry, state};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Job {
    Provider { module: String, capability: String, method: String },
    Scheduled { module: String, capability: String, method: String },
    Dispatch { event: Option<String> },
}

impl Job {
    pub(crate) fn validate(&self, r: &Registry) -> Result<(), ApiError> {
        match self {
            Self::Scheduled { module, capability, method } => {
                let approved = matches!(
                    (capability.as_str(), method.as_str()),
                    ("status", "get") | ("metrics", "get") | ("service", "health")
                );
                let p =
                    r.module(module).filter(|m| m.valid).and_then(|m| m.provides.get(capability));
                if !approved || !p.is_some_and(|p| p.queries.contains(method)) {
                    return Err(ApiError::new(
                        "schedule_not_allowed",
                        "expected an explicitly declared diagnostic query",
                    ));
                }
            }
            Self::Provider { module, capability, method } => {
                let p =
                    r.module(module).filter(|m| m.valid).and_then(|m| m.provides.get(capability));
                if (capability == "service"
                    && matches!(method.as_str(), "start" | "stop" | "restart" | "reload"))
                    || !p.is_some_and(|p| p.tasks.contains(method) || p.queries.contains(method))
                {
                    return Err(ApiError::new(
                        "task_not_allowed",
                        "expected an explicitly declared task or query",
                    ));
                }
            }
            Self::Dispatch { event: Some(e) } if e.is_empty() || e.len() > 256 => {
                return Err(ApiError::new("invalid_arguments", "invalid event filter"));
            }
            _ => {}
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Queued,
    Running,
    Cancelling,
    Cancelled,
    Succeeded,
    TimedOut,
    Failed,
    Interrupted,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Task {
    id: u64,
    job: Job,
    state: Phase,
    progress: u8,
    created_ms: u64,
    updated_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}
impl Task {
    fn active(&self) -> bool {
        matches!(self.state, Phase::Queued | Phase::Running | Phase::Cancelling)
    }
    fn transition(&mut self, state: Phase) {
        self.state = state;
        self.updated_ms = state::now_ms();
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Table {
    next: u64,
    tasks: Vec<Task>,
}
fn path() -> PathBuf {
    state::dir().join("tasks.json")
}
fn load_table() -> Result<Table, ApiError> {
    let table: Table = state::load(&path())?;
    state::validate_sequence(table.tasks.iter().map(|t| t.id), table.next)?;
    Ok(table)
}
fn lease(id: u64) -> PathBuf {
    state::dir().join(format!("worker-{id}.lock"))
}
fn find(table: &mut Table, id: u64) -> Result<&mut Task, ApiError> {
    table
        .tasks
        .iter_mut()
        .find(|t| t.id == id)
        .ok_or_else(|| ApiError::new("task_not_found", id.to_string()))
}

fn edit<T>(f: impl FnOnce(&mut Table) -> Result<T, ApiError>) -> Result<T, ApiError> {
    let _guard = state::lock(&state::dir().join("tasks.lock"), None)?;
    let mut table = load_table()?;
    let result = f(&mut table)?;
    state::save(&path(), &table)?;
    Ok(result)
}

// A running worker owns its lease until its terminal record is durable.
// Orphaned work is never replayed implicitly.
fn recover(table: &mut Table) -> Result<bool, ApiError> {
    let mut changed = false;
    for task in table.tasks.iter_mut().filter(|t| t.active()) {
        if task.state == Phase::Queued && state::now_ms().abs_diff(task.created_ms) < 30_000 {
            continue;
        }
        match state::lock(&lease(task.id), Some("worker_live")) {
            Ok(_) => {
                task.transition(Phase::Interrupted);
                changed = true;
            }
            Err(e) if e.code == "worker_live" => {}
            Err(e) => return Err(e),
        }
    }
    Ok(changed)
}

/// A report is read-only. Recovery is reserved for explicit task management.
pub fn summary() -> Result<Value, ApiError> {
    let table = load_table()?;
    Ok(counts(&table))
}
fn counts(table: &Table) -> Value {
    let active = table.tasks.iter().filter(|t| t.active()).count();
    let failed = table
        .tasks
        .iter()
        .filter(|t| matches!(t.state, Phase::Failed | Phase::TimedOut | Phase::Interrupted))
        .count();
    json!({"total":table.tasks.len(),"active":active,"failed":failed})
}

fn recovered_table() -> Result<Table, ApiError> {
    let _guard = state::lock(&state::dir().join("tasks.lock"), None)?;
    let mut table = load_table()?;
    if recover(&mut table)? {
        state::save(&path(), &table)?;
    }
    Ok(table)
}

pub fn inspect(id: Option<u64>) -> Result<Value, ApiError> {
    match id {
        Some(id) => Ok(json!(find(&mut recovered_table()?, id)?)),
        None => list_with_summary().map(|(list, _)| list),
    }
}
pub fn list_with_summary() -> Result<(Value, Value), ApiError> {
    let mut table = recovered_table()?;
    let summary = counts(&table);
    table.tasks.reverse();
    for task in &mut table.tasks {
        task.result = None;
    }
    Ok((json!({"tasks":table.tasks}), summary))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PageFilter {
    #[serde(default, deserialize_with = "crate::manifest::present")]
    before: Option<u64>,
    #[serde(default, deserialize_with = "crate::manifest::present")]
    state: Option<String>,
    #[serde(default = "pagination::default_limit")]
    limit: usize,
}

/// Read a persisted snapshot. Unlike tasks.list this never performs worker recovery.
pub fn page(raw: &str) -> Result<Value, ApiError> {
    let filter: PageFilter = pagination::filter(raw)?;
    pagination::check_limit(filter.limit)?;
    let phase = filter
        .state
        .map(|s| serde_json::from_value::<Phase>(Value::String(s)))
        .transpose()
        .map_err(|_| ApiError::new("invalid_arguments", "invalid task state"))?;
    let mut table = load_table()?;
    for task in &mut table.tasks {
        task.result = None;
    }
    let p = pagination::scan(
        &table.tasks,
        table.next,
        pagination::Window::Before(filter.before),
        filter.limit,
        |t| t.id,
        |t| phase.is_none_or(|v| v == t.state),
    )?;
    Ok(json!({"tasks":p.rows,"cursor":p.cursor,"more":p.more,"gap":p.gap}))
}

fn enqueue(r: &Registry, job: Job) -> Result<Task, ApiError> {
    job.validate(r)?;
    edit(|table| {
        recover(table)?;
        if table.tasks.iter().filter(|t| t.active()).count() >= 8 {
            return Err(ApiError::new("task_limit", "eight jobs already active"));
        }
        while table.tasks.len() >= 64 {
            let idx = table
                .tasks
                .iter()
                .position(|t| !t.active())
                .ok_or_else(|| ApiError::new("task_limit", "history full"))?;
            let old = table.tasks.remove(idx);
            let _ = std::fs::remove_file(lease(old.id));
        }
        table.next = table
            .next
            .checked_add(1)
            .ok_or_else(|| ApiError::new("task_limit", "sequence exhausted"))?;
        let now = state::now_ms();
        let task = Task {
            id: table.next,
            job,
            state: Phase::Queued,
            created_ms: now,
            updated_ms: now,
            progress: 0,
            result: None,
            error: None,
        };
        table.tasks.push(task.clone());
        Ok(task)
    })
}

pub fn start(registry: &Registry, job: Job) -> Result<Value, ApiError> {
    start_reserved(registry, job, |_| Ok(()))
}

// Record the task ID durably before a scheduled worker is permitted to run.
pub(crate) fn start_reserved(
    registry: &Registry,
    job: Job,
    reserve: impl FnOnce(u64) -> Result<(), ApiError>,
) -> Result<Value, ApiError> {
    let exe =
        std::env::current_exe().map_err(|e| ApiError::new("task_spawn_failed", e.to_string()))?;
    let task = enqueue(registry, job)?;
    if let Err(e) = reserve(task.id) {
        let _ = cancel(task.id);
        return Err(e);
    }
    let mut command = Command::new(exe);
    command
        .arg("tasks.worker")
        .arg(task.id.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    match command.spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            Ok(json!(task))
        }
        Err(e) => {
            edit(|table| {
                let t = find(table, task.id)?;
                t.transition(Phase::Failed);
                t.error = Some("task_spawn_failed".into());
                Ok(())
            })?;
            Err(ApiError::new("task_spawn_failed", e.to_string()))
        }
    }
}

pub fn cancel(id: u64) -> Result<Value, ApiError> {
    edit(|table| {
        recover(table)?;
        let t = find(table, id)?;
        match t.state {
            Phase::Queued => t.transition(Phase::Cancelled),
            Phase::Running => t.transition(Phase::Cancelling),
            Phase::Cancelling | Phase::Cancelled => {}
            _ => return Err(ApiError::new("task_finished", "task already finished")),
        }
        Ok(json!(t))
    })
}

pub fn progress(id: u64, percent: u8) -> Result<Value, ApiError> {
    edit(|table| {
        let t = find(table, id)?;
        if t.state != Phase::Running || !(t.progress..=99).contains(&percent) {
            return Err(ApiError::new(
                "invalid_progress",
                "expected nondecreasing running progress below 100",
            ));
        }
        t.progress = percent;
        t.updated_ms = state::now_ms();
        Ok(json!({"id":id,"progress":percent}))
    })
}

pub(crate) struct Control {
    pub id: u64,
    pub dispatching: bool,
    started: Instant,
}
impl Control {
    pub fn check(&self) -> Result<(), ApiError> {
        if self.started.elapsed() >= Duration::from_secs(120) {
            return Err(ApiError::new("task_timeout", "job deadline exceeded"));
        }
        let mut table = load_table()?;
        if find(&mut table, self.id)?.state != Phase::Running {
            return Err(ApiError::new("task_cancelled", "cancellation requested"));
        }
        Ok(())
    }
    fn dispatch(&self, r: &Registry, event: Option<&str>) -> Result<Value, ApiError> {
        let mut totals = json!({"attempted":0,"delivered":0,"dead":0});
        let until = events::watermark()?;
        for round in 0..3 {
            self.check()?;
            let result = events::dispatch_matching(r, event, Some(self), until)?;
            let mut pending = false;
            for row in result["results"].as_array().into_iter().flatten() {
                totals["attempted"] = json!(totals["attempted"].as_u64().unwrap_or(0) + 1);
                let key = if row["delivered"] == true {
                    "delivered"
                } else if row["deadLetter"] == true {
                    "dead"
                } else {
                    pending = true;
                    continue;
                };
                totals[key] = json!(totals[key].as_u64().unwrap_or(0) + 1);
            }
            if !pending {
                break;
            }
            progress(self.id, (round + 1) * 30)?;
            std::thread::sleep(Duration::from_millis(250 << round));
        }
        Ok(totals)
    }
}

pub fn work(id: u64, load: impl FnOnce() -> Result<Registry, ApiError>) -> Result<Value, ApiError> {
    let _lease = state::lock(&lease(id), Some("worker_live"))?;
    let job = edit(|table| {
        let t = find(table, id)?;
        if t.state != Phase::Queued {
            return Err(ApiError::new("task_not_queued", "job already claimed"));
        }
        t.transition(Phase::Running);
        Ok(t.job.clone())
    })?;
    let control =
        Control { id, dispatching: matches!(job, Job::Dispatch { .. }), started: Instant::now() };
    let result = load().and_then(|r| {
        job.validate(&r)?;
        control.check()?;
        match &job {
            Job::Scheduled { module, capability, method }
            | Job::Provider { module, capability, method } => {
                provider::controlled(&r, module, capability, method, &[], Some(&control))
            }
            Job::Dispatch { event } => control.dispatch(&r, event.as_deref()),
        }
    });
    edit(|table| {
        let t = find(table, id)?;
        match result {
            Err(_) if t.state == Phase::Cancelling => t.transition(Phase::Cancelled),
            Ok(data) => {
                t.transition(Phase::Succeeded);
                t.progress = 100;
                let data = state::history_result(data);
                t.result = Some(if data.to_string().len() > 32768 {
                    json!({"omitted":true,"reason":"result_too_large"})
                } else {
                    data
                });
            }
            Err(e) => {
                t.transition(match e.code.as_str() {
                    "task_cancelled" => Phase::Cancelled,
                    "task_timeout" | "provider_timeout" => Phase::TimedOut,
                    _ => Phase::Failed,
                });
                t.error = Some(e.code);
            }
        }
        Ok(json!(t))
    })
}
