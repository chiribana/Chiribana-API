use chiribana_core::contract::ApiError;
use chiribana_core::provider::call_module_capability;
use chiribana_core::registry::Registry;
use chiribana_core::state;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};

pub fn read(registry: &Registry, module_id: &str, args: &[String]) -> Result<Value, ApiError> {
    call_module_capability(registry, module_id, "logs", "read", args)
}

pub fn clear(registry: &Registry, module_id: &str) -> Result<Value, ApiError> {
    call_module_capability(registry, module_id, "logs", "clear", &[])
}

const CAPACITY: usize = 256;
const MAX_BYTES: usize = 256 * 1024;
const LEVELS: [&str; 5] = ["debug", "info", "warn", "error", "fatal"];

#[derive(Default, Serialize, Deserialize)]
struct Journal {
    next: u64,
    entries: VecDeque<Record>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    seq: u64,
    time_ms: u64,
    level: String,
    message: String,
    fields: Value,
}

fn rank(level: &str) -> Result<usize, ApiError> {
    LEVELS
        .iter()
        .position(|v| *v == level)
        .ok_or_else(|| ApiError::new("invalid_log_level", "expected debug/info/warn/error/fatal"))
}

pub fn append(
    r: &Registry,
    id: &str,
    level: &str,
    message: &str,
    fields: Value,
) -> Result<Value, ApiError> {
    rank(level)?;
    state::check_depth(&fields)?;
    if message.trim().is_empty()
        || message.len() > 2048
        || !fields.is_object()
        || fields.to_string().len() > 4096
    {
        return Err(ApiError::new(
            "invalid_log",
            "expected a 1..2048 byte message and an object up to 4096 bytes",
        ));
    }
    let path = state::module_file(r, id, state::Area::Logs)?;
    let _lock = state::lock(&path.with_extension("lock"), None)?;
    let mut journal = Journal::load(&path)?;
    journal.next = journal
        .next
        .checked_add(1)
        .ok_or_else(|| ApiError::new("log_limit", "sequence exhausted"))?;
    let seq = journal.next;
    journal.entries.push_back(Record {
        seq,
        time_ms: state::now_ms(),
        level: level.into(),
        message: message.into(),
        fields,
    });
    let mut removed = 0;
    while journal.entries.len() > CAPACITY || json!(&journal.entries).to_string().len() > MAX_BYTES
    {
        journal.entries.pop_front();
        removed += 1;
    }
    state::save(&path, &journal)?;
    Ok(json!({"seq":seq,"rotated":removed}))
}

fn check_limit(limit: usize) -> Result<(), ApiError> {
    if (1..=256).contains(&limit) {
        Ok(())
    } else {
        Err(ApiError::new("invalid_arguments", "limit must be 1..256"))
    }
}

struct Page<'a> {
    records: VecDeque<&'a Record>,
    oldest: Option<u64>,
    cursor: u64,
    end: u64,
    gap: bool,
}

impl Journal {
    fn load(path: &std::path::Path) -> Result<Self, ApiError> {
        let journal: Self = state::load(path)?;
        state::validate_sequence(journal.entries.iter().map(|row| row.seq), journal.next)?;
        if journal.entries.iter().any(|row| !LEVELS.contains(&row.level.as_str())) {
            return Err(ApiError::new("state_invalid", "invalid stored log level"));
        }
        Ok(journal)
    }

    fn filter(&self, threshold: usize, since: u64, contains: &str) -> Result<Page<'_>, ApiError> {
        let mut records = VecDeque::new();
        for row in &self.entries {
            if row.seq > since && rank(&row.level)? >= threshold && row.message.contains(contains) {
                records.push_back(row);
            }
        }
        let oldest = self.entries.front().map(|r| r.seq);
        Ok(Page {
            records,
            oldest,
            cursor: since,
            end: since.max(self.next),
            gap: oldest.is_some_and(|n| n > since.saturating_add(1)),
        })
    }
}

impl Page<'_> {
    fn next_cursor(&self) -> u64 {
        if self.records.is_empty() {
            self.end
        } else {
            self.cursor
        }
    }
}

pub fn query(
    r: &Registry,
    id: &str,
    minimum: &str,
    since: u64,
    limit: usize,
    export: bool,
) -> Result<Value, ApiError> {
    check_limit(limit)?;
    let threshold = rank(minimum)?;
    let journal = Journal::load(&state::module_file(r, id, state::Area::Logs)?)?;
    let mut page = journal.filter(threshold, since, "")?;
    let records: Vec<_> = page.records.drain(..limit.min(page.records.len())).collect();
    if let Some(last) = records.last() {
        page.cursor = last.seq;
    }
    let mut reply = json!({"module":id,"oldest":page.oldest,"cursor":page.next_cursor(),
        "more":!page.records.is_empty(),"gap":page.gap});
    if export {
        let mut lines = String::new();
        for row in records {
            lines.push_str(&json!(row).to_string());
            lines.push('\n');
        }
        reply["jsonl"] = json!(lines);
    } else {
        reply["entries"] = json!(records);
    }
    Ok(reply)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    modules: Vec<String>,
    minimum: Option<String>,
    #[serde(default)]
    contains: String,
    #[serde(default)]
    cursors: BTreeMap<String, u64>,
    limit: Option<usize>,
}

/// Only local journals. Preserve sequence order within each source even after a clock rollback.
pub fn search(r: &Registry, raw: &str) -> Result<Value, ApiError> {
    let invalid = || {
        ApiError::new("invalid_arguments", "expected 1..16 distinct modules, matching cursors and a message filter up to 256 bytes")
    };
    if raw.len() > 16384 {
        return Err(invalid());
    }
    let opts: Search = serde_json::from_str(raw).map_err(|_| invalid())?;
    if !(1..=16).contains(&opts.modules.len())
        || opts.contains.len() > 256
        || opts.cursors.keys().any(|id| !opts.modules.contains(id))
    {
        return Err(invalid());
    }
    let limit = opts.limit.unwrap_or(100);
    check_limit(limit)?;
    let threshold = rank(opts.minimum.as_deref().unwrap_or("debug"))?;
    let mut journals = BTreeMap::new();
    for id in &opts.modules {
        if journals.contains_key(id) {
            return Err(invalid());
        }
        let journal = Journal::load(&state::module_file(r, id, state::Area::Logs)?)?;
        journals.insert(id, journal);
    }
    let mut pages = BTreeMap::new();
    for (id, journal) in &journals {
        let since = opts.cursors.get(*id).copied().unwrap_or_default();
        pages.insert(*id, journal.filter(threshold, since, &opts.contains)?);
    }
    let mut entries = Vec::new();
    let mut bytes = 2;
    while entries.len() < limit {
        let Some((id, page)) = pages
            .iter_mut()
            .filter(|(_, p)| !p.records.is_empty())
            .min_by_key(|(id, p)| (p.records[0].time_ms, **id))
        else {
            break;
        };
        let row = page.records[0];
        let mut entry = json!(row);
        entry["module"] = json!(id);
        bytes += entry.to_string().len() + usize::from(!entries.is_empty());
        if bytes > MAX_BYTES {
            if entries.is_empty() {
                return Err(ApiError::new("invalid_log", "record exceeds page size"));
            }
            break;
        }
        entries.push(entry);
        page.cursor = row.seq;
        page.records.pop_front();
    }
    let cursors: BTreeMap<_, _> = pages.iter().map(|(id, p)| (id, p.next_cursor())).collect();
    let gaps: Vec<_> = pages.iter().filter(|(_, p)| p.gap).map(|(id, _)| id).collect();
    let more = pages.values().any(|p| !p.records.is_empty());
    Ok(json!({"entries":entries,"cursors":cursors,"gaps":gaps,"more":more}))
}

/// Normalize the existing provider text contract without retaining any lines.
pub fn tail(r: &Registry, id: &str, limit: usize) -> Result<Value, ApiError> {
    check_limit(limit)?;
    let response = read(r, id, &[])?;
    let data = &response["data"];
    let text = data["value"]
        .as_str()
        .or_else(|| data.as_str())
        .ok_or_else(|| ApiError::new("invalid_log", "expected text or data.value"))?;
    let mut lines: Vec<_> = text.lines().rev().take(limit).collect();
    lines.reverse();
    Ok(
        json!({"module":id,"lines":lines,"truncated":data["truncated"]==true || text.lines().count()>limit}),
    )
}
