//! Validated management requests. Each call performs at most one CLI invocation.
use crate::{typed, ProviderError};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Reply<T> = Result<T, ProviderError>;

fn invalid(message: &str) -> ProviderError {
    ProviderError::new("invalid_arguments", message)
}
fn bad_page() -> ProviderError {
    ProviderError::new("invalid_api_response", "Invalid page or cursor")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogLevel {
    #[default]
    Debug,
    Info,
    Warn,
    Error,
    Fatal,
}
impl LogLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
            Self::Fatal => "fatal",
        }
    }
}

/// A final checkpoint can resume an ascending stream. Reverse history ends at zero.
#[derive(Debug)]
pub struct Page<T, Q> {
    pub data: T,
    pub gaps: Vec<String>,
    pub checkpoint: Q,
    pub more: bool,
}
impl<T, Q> Page<T, Q> {
    pub fn next_request(&self) -> Option<&Q> {
        self.more.then_some(&self.checkpoint)
    }
}

fn check_limit(limit: usize) -> Reply<()> {
    if !(1..=256).contains(&limit) {
        return Err(invalid("Expected limit 1..256"));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct LogQuery {
    pub module: String,
    pub minimum: LogLevel,
    pub since: u64,
    pub limit: usize,
}
impl LogQuery {
    pub fn new(module: impl Into<String>) -> Self {
        Self { module: module.into(), minimum: LogLevel::Debug, since: 0, limit: 100 }
    }
    fn validate(&self) -> Reply<()> {
        if self.module.is_empty() {
            return Err(invalid("Expected a module"));
        }
        check_limit(self.limit)
    }
    fn page<T>(
        &self,
        module: &str,
        cursor: u64,
        more: bool,
        gap: bool,
        data: T,
    ) -> Reply<Page<T, Self>> {
        if module != self.module || cursor < self.since || (more && cursor == self.since) {
            return Err(bad_page());
        }
        let gaps = if gap { vec![self.module.clone()] } else { Vec::new() };
        Ok(Page { data, more, gaps, checkpoint: Self { since: cursor, ..self.clone() } })
    }
    pub fn query(&self) -> Reply<Page<Vec<typed::LogRecord>, Self>> {
        self.validate()?;
        let p = typed::log_query(&self.module, self.minimum.as_str(), self.since, self.limit)?;
        let mut seq = self.since;
        for entry in &p.entries {
            if entry.seq <= seq || entry.seq > p.cursor {
                return Err(bad_page());
            }
            seq = entry.seq;
        }
        if p.entries.len() > self.limit || (p.more && seq != p.cursor) {
            return Err(bad_page());
        }
        self.page(&p.module, p.cursor, p.more, p.gap, p.entries)
    }
    pub fn export(&self) -> Reply<Page<String, Self>> {
        self.validate()?;
        let p = typed::log_export(&self.module, self.minimum.as_str(), self.since, self.limit)?;
        if p.more && p.jsonl.is_empty() {
            return Err(bad_page());
        }
        self.page(&p.module, p.cursor, p.more, p.gap, p.jsonl)
    }
}

#[derive(Debug, Clone)]
pub struct LogFilter {
    pub modules: Vec<String>,
    pub minimum: LogLevel,
    pub contains: String,
    pub cursors: BTreeMap<String, u64>,
    pub limit: usize,
}
impl LogFilter {
    pub fn new(modules: Vec<String>) -> Self {
        Self {
            modules,
            minimum: LogLevel::Debug,
            contains: String::new(),
            cursors: BTreeMap::new(),
            limit: 100,
        }
    }
    pub fn to_json(&self) -> Reply<Value> {
        check_limit(self.limit)?;
        let ids = self.modules.iter().collect::<BTreeSet<_>>();
        if !(1..=16).contains(&ids.len())
            || ids.len() != self.modules.len()
            || self.modules.iter().any(String::is_empty)
            || self.contains.len() > 256
            || self.cursors.keys().any(|key| !ids.contains(key))
        {
            return Err(invalid("Invalid modules, message filter or cursors"));
        }
        let doc = json!({"modules":self.modules,"minimum":self.minimum.as_str(),"contains":self.contains,
                       "limit":self.limit,"cursors":self.cursors});
        if doc.to_string().len() > 16384 {
            return Err(invalid("Log filter exceeds 16 KiB"));
        }
        Ok(doc)
    }
    fn page(&self, p: typed::LogSearch) -> Reply<Page<Vec<typed::LogRecord>, Self>> {
        if p.cursors.len() != self.modules.len()
            || p.entries.len() > self.limit
            || (p.more && p.entries.is_empty())
            || p.gaps.iter().any(|id| !self.modules.contains(id))
        {
            return Err(bad_page());
        }
        let mut cursors = BTreeMap::new();
        for id in &self.modules {
            let cursor = p.cursors.get(id).and_then(Value::as_u64).ok_or_else(bad_page)?;
            if cursor < self.cursors.get(id).copied().unwrap_or_default() {
                return Err(bad_page());
            }
            cursors.insert(id.clone(), cursor);
        }
        let mut last = self.cursors.clone();
        for record in &p.entries {
            let id = record.module.as_ref().ok_or_else(bad_page)?;
            let previous = last.entry(id.clone()).or_default();
            if record.seq <= *previous || record.seq > *cursors.get(id).ok_or_else(bad_page)? {
                return Err(bad_page());
            }
            *previous = record.seq;
        }
        Ok(Page {
            data: p.entries,
            more: p.more,
            gaps: p.gaps,
            checkpoint: Self { cursors, ..self.clone() },
        })
    }
    pub fn search(&self) -> Reply<Page<Vec<typed::LogRecord>, Self>> {
        self.page(typed::log_search(&self.to_json()?)?)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventStatus {
    Pending,
    Delivered,
    Confirmed,
    Dead,
}
impl EventStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Delivered => "delivered",
            Self::Confirmed => "confirmed",
            Self::Dead => "dead",
        }
    }

    fn of(record: &typed::EventRecord) -> Self {
        if record.dead_letter {
            Self::Dead
        } else if record.confirmed {
            Self::Confirmed
        } else if record.delivered {
            Self::Delivered
        } else {
            Self::Pending
        }
    }
}

#[derive(Clone, Debug)]
pub struct EventQuery {
    pub since: u64,
    pub event: Option<String>,
    pub status: Option<EventStatus>,
    pub limit: usize,
}
impl Default for EventQuery {
    fn default() -> Self {
        Self { since: 0, event: None, status: None, limit: 32 }
    }
}
impl EventQuery {
    pub fn to_json(&self) -> Reply<Value> {
        if !(1..=64).contains(&self.limit) {
            return Err(invalid("Expected limit 1..64"));
        }
        let mut doc = json!({"since":self.since, "limit":self.limit});
        if let Some(name) = &self.event {
            if name.is_empty() || name.len() > 256 || name.contains('\0') {
                return Err(invalid("Invalid event filter"));
            }
            doc["event"] = json!(name);
        }
        if let Some(status) = self.status {
            doc["status"] = json!(status.as_str());
        }
        Ok(doc)
    }

    fn page(&self, p: typed::EventPage) -> Reply<Page<Vec<typed::EventRecord>, Self>> {
        let mut seq = self.since;
        if p.cursor < seq || p.events.len() > self.limit || (p.more && p.events.len() != self.limit)
        {
            return Err(bad_page());
        }
        for record in &p.events {
            if record.seq <= seq
                || record.seq > p.cursor
                || self.event.as_deref().is_some_and(|s| s != "*" && s != record.event)
                || self.status.is_some_and(|status| status != EventStatus::of(record))
            {
                return Err(bad_page());
            }
            seq = record.seq;
        }
        if p.more && seq != p.cursor {
            return Err(bad_page());
        }
        Ok(Page {
            data: p.events,
            gaps: if p.gap { vec!["events".into()] } else { Vec::new() },
            more: p.more,
            checkpoint: Self { since: p.cursor, ..self.clone() },
        })
    }
    pub fn query(&self) -> Reply<Page<Vec<typed::EventRecord>, Self>> {
        self.page(typed::event_page(&self.to_json()?)?)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskState {
    Queued,
    Running,
    Cancelling,
    Cancelled,
    Succeeded,
    TimedOut,
    Failed,
    Interrupted,
}
impl TaskState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Cancelling => "cancelling",
            Self::Cancelled => "cancelled",
            Self::Succeeded => "succeeded",
            Self::TimedOut => "timed_out",
            Self::Failed => "failed",
            Self::Interrupted => "interrupted",
        }
    }
}

#[derive(Clone, Debug)]
pub struct TaskQuery {
    pub before: Option<u64>,
    pub state: Option<TaskState>,
    pub limit: usize,
}
impl Default for TaskQuery {
    fn default() -> Self {
        Self { before: None, state: None, limit: 32 }
    }
}
impl TaskQuery {
    pub fn to_json(&self) -> Reply<Value> {
        if !(1..=64).contains(&self.limit) {
            return Err(invalid("Expected limit 1..64"));
        }
        let mut doc = json!({"limit":self.limit});
        if let Some(before) = self.before {
            doc["before"] = json!(before);
        }
        if let Some(state) = self.state {
            doc["state"] = json!(state.as_str());
        }
        Ok(doc)
    }

    fn page(&self, p: typed::TaskPage) -> Reply<Page<Vec<typed::TaskInfo>, Self>> {
        let mut before = self.before;
        if p.tasks.len() > self.limit || (p.more && p.tasks.len() != self.limit) {
            return Err(bad_page());
        }
        for task in &p.tasks {
            if task.id == 0
                || before.is_some_and(|id| task.id >= id)
                || task.result.is_some()
                || self.state.is_some_and(|state| state.as_str() != task.state)
            {
                return Err(bad_page());
            }
            before = Some(task.id);
        }
        if (p.more && (p.cursor <= 1 || Some(p.cursor) != before)) || (!p.more && p.cursor != 0) {
            return Err(bad_page());
        }
        Ok(Page {
            data: p.tasks,
            gaps: if p.gap { vec!["tasks".into()] } else { Vec::new() },
            more: p.more,
            checkpoint: Self { before: Some(p.cursor), ..self.clone() },
        })
    }
    pub fn query(&self) -> Reply<Page<Vec<typed::TaskInfo>, Self>> {
        self.page(typed::task_page(&self.to_json()?)?)
    }
}

#[derive(Clone, Debug)]
pub struct ContractSample {
    pub args: Option<Vec<String>>,
    /// None omits the result, Some(Value::Null) checks explicit JSON null.
    pub data: Option<Value>,
}
impl ContractSample {
    pub fn to_json(&self) -> Reply<Value> {
        if self.args.is_none() && self.data.is_none() {
            return Err(invalid("Expected args or data"));
        }
        let mut doc = json!({});
        if let Some(args) = &self.args {
            doc["args"] = json!(args);
        }
        if let Some(data) = &self.data {
            doc["data"] = data.clone();
        }
        Ok(doc)
    }
    pub fn check(
        &self,
        module: &str,
        capability: &str,
        method: &str,
    ) -> Reply<typed::ContractCheck> {
        typed::contracts_check(module, capability, method, &self.to_json()?)
    }
}

impl typed::ScheduleSpec {
    pub fn to_json(&self) -> Reply<Value> {
        if self.delay_sec > 2592000
            || self.every_sec.is_some_and(|s| !(10..=2592000).contains(&s))
            || self.after_task == Some(0)
            || self.retries > 3
        {
            return Err(invalid("Invalid schedule timing, dependency or retry count"));
        }
        let mut doc = json!({"module":self.module,"capability":self.capability,"method":self.method,
                           "delaySec":self.delay_sec,"retries":self.retries});
        if let Some(seconds) = self.every_sec {
            doc["everySec"] = json!(seconds);
        }
        if let Some(id) = self.after_task {
            doc["afterTask"] = json!(id);
        }
        Ok(doc)
    }
    pub fn create(&self) -> Reply<typed::Schedule> {
        typed::create_schedule(&self.to_json()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_filters_preserve_omission_and_validate_boundaries() {
        let mut events = EventQuery::default();
        assert_eq!(events.to_json().unwrap(), json!({"limit":32,"since":0}));
        events.event = Some("界".repeat(86));
        assert!(events.to_json().is_err());
        events.event = Some("*".into());
        events.status = Some(EventStatus::Confirmed);
        assert_eq!(events.to_json().unwrap()["status"], "confirmed");
        let mut tasks = TaskQuery::default();
        assert_eq!(tasks.to_json().unwrap(), json!({"limit":32}));
        tasks.state = Some(TaskState::TimedOut);
        tasks.before = Some(0);
        assert_eq!(tasks.to_json().unwrap(), json!({"limit":32,"before":0,"state":"timed_out"}));
        for n in [0, 65] {
            tasks.limit = n;
            events.limit = n;
            assert!(tasks.to_json().is_err() && events.to_json().is_err());
        }
    }

    #[test]
    fn event_pages_reject_skips_repeats_and_wrong_filters() {
        let q = EventQuery {
            since: 2,
            limit: 1,
            status: Some(EventStatus::Dead),
            ..Default::default()
        };
        let event = json!({"seq":4,"event":"demo:ping","source":"demo","payload":null,
            "attempts":2,"delivered":true,"confirmed":false,"deadLetter":true,"deliveries":[]});
        let mut p =
            typed::EventPage::try_from(json!({"events":[event],"cursor":4,"more":true,"gap":true}))
                .unwrap();
        let page = q.page(p.clone()).unwrap();
        assert_eq!(page.next_request().unwrap().since, 4);
        assert_eq!(page.gaps, ["events"]);
        assert!(page.checkpoint.page(p.clone()).is_err());
        p.cursor = 5;
        assert!(q.page(p.clone()).is_err());
        p.more = false;
        p.events[0].dead_letter = false;
        assert!(q.page(p.clone()).is_err());
        p.events.clear();
        assert_eq!(q.page(p).unwrap().checkpoint.since, 5);
    }

    #[test]
    fn task_pages_require_descending_ids_and_omit_results() {
        let q = TaskQuery { limit: 1, ..Default::default() };
        let mut p = typed::TaskPage::try_from(json!({"tasks":[{"id":7,"job":{"kind":"dispatch"},
            "state":"queued","progress":0,"createdMs":1,"updatedMs":2}],"cursor":7,"more":true,"gap":false})).unwrap();
        let page = q.page(p.clone()).unwrap();
        assert_eq!(page.next_request().unwrap().before, Some(7));
        assert!(page.checkpoint.page(p.clone()).is_err());
        p.more = false;
        assert!(q.page(p.clone()).is_err());
        p.cursor = 0;
        assert!(q.page(p.clone()).unwrap().next_request().is_none());
        p.tasks[0].result = Some(json!({}));
        assert!(q.page(p).is_err());
    }

    #[test]
    fn contract_sample_preserves_explicit_null() {
        let mut sample = ContractSample { args: None, data: None };
        assert_eq!(sample.to_json().unwrap_err().code, "invalid_arguments");
        sample.data = Some(Value::Null);
        assert_eq!(sample.to_json().unwrap(), json!({"data":null}));
        sample.args = Some(vec![]);
        sample.data = None;
        assert_eq!(sample.to_json().unwrap(), json!({"args":[]}));
    }
    #[test]
    fn filter_validates_sources_bytes_and_limits() {
        let mut filter = LogFilter::new(vec!["one".into(), "two".into()]);
        filter.contains = "三".repeat(85);
        filter.cursors.insert("two".into(), 9);
        assert_eq!(filter.to_json().unwrap()["cursors"], json!({"two":9}));
        filter.contains.push('三');
        assert!(filter.to_json().is_err());
        filter.contains.clear();
        filter.modules.push("one".into());
        assert!(filter.to_json().is_err());
        filter.modules = vec!["one".into()];
        assert!(filter.to_json().is_err());
        for limit in [0, 257] {
            assert!(check_limit(limit).is_err());
        }
        for limit in [1, 256] {
            check_limit(limit).unwrap();
        }
    }
    #[test]
    fn independent_cursors_and_rotation_survive_paging() {
        let mut q = LogFilter::new(vec!["one".into(), "two".into()]);
        q.cursors.insert("one".into(), 4);
        q.limit = 1;
        let result = |cursors: Value| {
            typed::LogSearch::try_from(json!({
            "cursors":cursors,"gaps":["two"],"more":true,
            "entries":[{"module":"two","seq":7,"timeMs":0,"level":"info","message":"m","fields":{}}]
        })).unwrap()
        };
        let p = q.page(result(json!({"one":4,"two":7}))).unwrap();
        assert_eq!(p.gaps, ["two"]);
        let next = p.next_request().unwrap();
        assert_eq!(next.limit, 1);
        assert_eq!(next.cursors["two"], 7);
        assert_eq!(next.cursors["one"], 4);
        for bad in [
            json!({"one":4}),
            json!({"one":3,"two":7}),
            json!({"one":4,"two":6}),
            json!({"one":4,"two":"7"}),
            json!({"one":4,"other":7}),
        ] {
            assert_eq!(q.page(result(bad)).unwrap_err().code, "invalid_api_response");
        }
        let mut end = result(json!({"one":8,"two":7}));
        end.entries.clear();
        assert!(q.page(end.clone()).is_err());
        end.more = false;
        let p = next.page(end).unwrap();
        assert!(p.next_request().is_none());
        assert_eq!(p.checkpoint.cursors["one"], 8);
    }
    #[test]
    fn single_source_checkpoint_requires_progress_while_more() {
        let q = LogQuery { since: 9, ..LogQuery::new("one") };
        assert!(q.page("one", 9, true, false, ()).is_err());
        assert!(q.page("one", 8, false, false, ()).is_err());
        assert!(q.page("two", 10, true, false, ()).is_err());
        let p = q.page("one", 12, false, true, ()).unwrap();
        assert_eq!(p.checkpoint.since, 12);
        assert_eq!(p.gaps, ["one"]);
        assert!(p.next_request().is_none());
    }
    #[test]
    fn schedule_bounds_and_omissions() {
        let mut spec = typed::ScheduleSpec {
            module: "demo".into(),
            capability: "status".into(),
            method: "get".into(),
            delay_sec: 0,
            every_sec: None,
            after_task: None,
            retries: 3,
        };
        let doc = spec.to_json().unwrap();
        assert!(doc.get("afterTask").is_none() && doc.get("everySec").is_none());
        spec.every_sec = Some(9);
        assert!(spec.to_json().is_err());
        spec.every_sec = Some(10);
        spec.after_task = Some(0);
        assert!(spec.to_json().is_err());
        spec.after_task = Some(1);
        assert_eq!(spec.to_json().unwrap()["everySec"], 10);
        spec.retries = 4;
        assert!(spec.to_json().is_err());
    }
}
