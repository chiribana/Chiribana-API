//! Explicit ticks only. Persist a reservation before spawning a diagnostic job.
use crate::{
    contract::ApiError,
    registry::Registry,
    state,
    tasks::{self, Job},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Spec {
    module: String,
    capability: String,
    method: String,
    #[serde(default)]
    delay_sec: u64,
    every_sec: Option<u64>,
    after_task: Option<u64>,
    #[serde(default)]
    retries: u8,
}
impl Spec {
    fn job(&self) -> Job {
        Job::Scheduled {
            module: self.module.clone(),
            capability: self.capability.clone(),
            method: self.method.clone(),
        }
    }
    fn check(&self) -> Result<(), ApiError> {
        if self.delay_sec > 2592000
            || self.every_sec.is_some_and(|v| !(10..=2592000).contains(&v))
            || self.retries > 3
            || self.after_task == Some(0)
        {
            return Err(ApiError::new(
                "invalid_arguments",
                "delay 0..2592000, interval 10..2592000 seconds, retries 0..3, positive task id",
            ));
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Plan {
    id: u64,
    spec: Spec,
    paused: bool,
    next_ms: Option<u64>,
    task_id: Option<u64>,
    waiting: bool,
    retries_used: u8,
    last: String,
}
impl Plan {
    fn finish(&mut self, now: u64, outcome: &str) {
        self.last = outcome.into();
        self.task_id = None;
        if matches!(outcome, "failed" | "timed_out" | "task_spawn_failed")
            && self.retries_used < self.spec.retries
        {
            self.next_ms = Some(now.saturating_add(5000 << self.retries_used));
            self.retries_used += 1;
        } else {
            self.retries_used = 0;
            self.next_ms = self.spec.every_sec.map(|v| now.saturating_add(1000 * v));
        }
    }
    fn reconcile(&mut self, now: u64, rows: &[Value]) {
        let phase = |id: u64| {
            rows.iter()
                .find(|row| row["id"] == id)
                .and_then(|row| row["state"].as_str())
                .unwrap_or("expired")
        };
        if let Some(id) = self.task_id {
            match phase(id) {
                "queued" | "running" | "cancelling" => {}
                outcome => self.finish(now, outcome),
            }
        }
        if self.waiting {
            match self.spec.after_task.map(phase) {
                Some("succeeded") => self.waiting = false,
                Some("queued" | "running" | "cancelling") => {}
                _ => {
                    self.waiting = false;
                    self.last = "dependency_failed".into();
                    self.next_ms = None;
                }
            }
        }
    }
    fn due(&self, now: u64) -> bool {
        !self.paused
            && !self.waiting
            && self.task_id.is_none()
            && self.next_ms.is_some_and(|v| v <= now)
    }
}
#[derive(Default, Serialize, Deserialize)]
struct Table {
    next: u64,
    plans: Vec<Plan>,
}
fn path() -> PathBuf {
    state::dir().join("scheduler.json")
}
fn lock() -> Result<std::fs::File, ApiError> {
    state::lock(&state::dir().join("scheduler.lock"), Some("scheduler_busy"))
}
fn read() -> Result<Table, ApiError> {
    let table: Table = state::load(&path())?;
    for p in &table.plans {
        p.spec.check()?;
        if p.retries_used > p.spec.retries {
            return Err(ApiError::new("state_invalid", "bad retry count"));
        }
    }
    Ok(table)
}
pub fn list() -> Result<Value, ApiError> {
    Ok(json!({"plans":read()?.plans}))
}
pub fn create(r: &Registry, input: Value) -> Result<Value, ApiError> {
    let spec: Spec = serde_json::from_value(input)
        .map_err(|e| ApiError::new("invalid_arguments", e.to_string()))?;
    spec.check()?;
    spec.job().validate(r)?;
    let _guard = lock()?;
    let mut t = read()?;
    if t.plans.len() >= 32 {
        return Err(ApiError::new("schedule_limit", "remove completed plans first"));
    }
    if let Some(id) = spec.after_task {
        tasks::inspect(Some(id))?;
    }
    t.next =
        t.next.checked_add(1).ok_or_else(|| ApiError::new("schedule_limit", "id exhausted"))?;
    let plan = Plan {
        id: t.next,
        next_ms: Some(state::now_ms() + 1000 * spec.delay_sec),
        waiting: spec.after_task.is_some(),
        spec,
        paused: false,
        retries_used: 0,
        task_id: None,
        last: "created".into(),
    };
    let result = json!(plan);
    t.plans.push(plan);
    state::save(&path(), &t)?;
    Ok(result)
}
pub fn manage(id: u64, action: &str) -> Result<Value, ApiError> {
    let _guard = lock()?;
    let mut t = read()?;
    let i = t
        .plans
        .iter()
        .position(|p| p.id == id)
        .ok_or_else(|| ApiError::new("schedule_not_found", id.to_string()))?;
    match action {
        "pause" | "resume" => t.plans[i].paused = action == "pause",
        "remove" => {
            t.plans.remove(i);
        }
        _ => return Err(ApiError::new("invalid_arguments", "unknown schedule action")),
    }
    state::save(&path(), &t)?;
    Ok(json!({"schedule":id,"action":action}))
}

pub fn tick(load: impl FnOnce() -> Result<Registry, ApiError>) -> Result<Value, ApiError> {
    let _guard = lock()?;
    let mut t = read()?;
    let now = state::now_ms();
    if t.plans.iter().any(|p| p.waiting || p.task_id.is_some()) {
        let tasks = tasks::inspect(None)?;
        let rows = tasks["tasks"].as_array().expect("internal task list");
        let before = t.plans.clone();
        for p in &mut t.plans {
            p.reconcile(now, rows);
        }
        if before != t.plans {
            state::save(&path(), &t)?;
        }
    }
    let mut started = Vec::new();
    if t.plans.iter().any(|p| p.due(now)) {
        let r = load()?;
        for i in 0..t.plans.len() {
            if !t.plans[i].due(now) {
                continue;
            }
            let job = t.plans[i].spec.job();
            let result = tasks::start_reserved(&r, job, |id| {
                t.plans[i].task_id = Some(id);
                t.plans[i].last = "submitted".into();
                t.plans[i].next_ms = None;
                state::save(&path(), &t)
            });
            match result {
                Ok(task) => started.push(json!({"schedule":t.plans[i].id,"task":task["id"]})),
                Err(e) if e.code == "task_limit" => break,
                Err(e) if e.code == "schedule_not_allowed" => {
                    t.plans[i].last = e.code;
                    t.plans[i].paused = true;
                    state::save(&path(), &t)?;
                }
                Err(e) if e.code == "task_spawn_failed" => {
                    t.plans[i].finish(now, &e.code);
                    state::save(&path(), &t)?;
                }
                Err(e) => return Err(e),
            }
        }
    }
    Ok(json!({"started":started,"plans":t.plans}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> Plan {
        let spec = serde_json::from_value(
            json!({"module":"demo","capability":"status","method":"get","retries":2,"everySec":10}),
        )
        .unwrap();
        Plan {
            id: 1,
            spec,
            paused: false,
            next_ms: None,
            task_id: Some(1),
            waiting: false,
            retries_used: 0,
            last: String::new(),
        }
    }
    #[test]
    fn bounded_retry_and_missed_intervals() {
        let mut p = plan();
        p.finish(0, "failed");
        assert!(!p.due(4999) && p.due(5000));
        p.finish(5000, "timed_out");
        assert!(!p.due(14999) && p.due(15000));
        p.finish(50000, "failed");
        assert_eq!(p.retries_used, 0);
        assert_eq!(p.next_ms, Some(60000));
    }
    #[test]
    fn no_replay_for_unobserved_or_cancelled_once() {
        for outcome in ["expired", "interrupted", "cancelled"] {
            let mut p = plan();
            p.spec.every_sec = None;
            p.reconcile(0, &[json!({"id":1,"state":outcome})]);
            assert!(!p.due(u64::MAX));
            assert_eq!(p.last, outcome);
        }
    }
}
