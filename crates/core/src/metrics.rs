//! Best-effort telemetry. A busy recorder never queues a business request.
use crate::{contract::ApiError, state};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    time::Instant,
};

const LIMIT: usize = 256;
#[derive(Serialize, Deserialize)]
struct Sample {
    time: u64,
    us: u64,
    operation: String,
    ok: bool,
    timeout: bool,
}
fn enabled() -> Result<bool, ApiError> {
    state::load(&state::dir().join("metrics-enabled.json"))
}
fn samples() -> std::path::PathBuf {
    state::dir().join("metrics.ring")
}

// Each slot contains one space-padded JSON object. The first eight bytes
// hold the number of records written, not the number of slots in use.
// Writers touch one slot and the cursor, never rewrite the whole window.
const SLOT: usize = 192;
const HEADER: u64 = 8;
fn io(e: std::io::Error) -> ApiError {
    ApiError::new("state_io", e.to_string())
}
fn invalid() -> ApiError {
    ApiError::new("state_invalid", "damaged metrics ring, use metrics.clear")
}
fn cursor(file: &mut File) -> Result<u64, ApiError> {
    let len = file.metadata().map_err(io)?.len();
    if len == 0 {
        return Ok(0);
    }
    let mut bytes = [0; 8];
    file.read_exact(&mut bytes).map_err(|_| invalid())?;
    let count = u64::from_le_bytes(bytes);
    if len != HEADER + count.min(LIMIT as u64) * SLOT as u64 {
        return Err(invalid());
    }
    Ok(count)
}
fn push(row: Sample) -> Result<(), ApiError> {
    let mut file = state::open(&samples(), false)?;
    let count = cursor(&mut file)?;
    let next = count.checked_add(1).ok_or_else(invalid)?;
    let mut slot = [b' '; SLOT];
    serde_json::to_writer(&mut slot[..], &row).map_err(|_| invalid())?;
    file.seek(SeekFrom::Start(HEADER + count % LIMIT as u64 * SLOT as u64)).map_err(io)?;
    file.write_all(&slot).map_err(io)?;
    file.rewind().map_err(io)?;
    file.write_all(&next.to_le_bytes()).map_err(io)
}
fn load() -> Result<Vec<Sample>, ApiError> {
    let bytes = {
        let _guard = state::lock(&state::dir().join("metrics.lock"), None)?;
        if !samples().try_exists().map_err(io)? {
            return Ok(Vec::new());
        }
        let mut file = state::open(&samples(), false)?;
        let count = cursor(&mut file)?;
        let mut bytes = vec![0; count.min(LIMIT as u64) as usize * SLOT];
        file.read_exact(&mut bytes).map_err(io)?;
        bytes
    };
    bytes
        .as_chunks::<SLOT>()
        .0
        .iter()
        .map(|row| serde_json::from_slice(row).map_err(|_| invalid()))
        .collect()
}

pub fn configure(enable: Option<bool>) -> Result<Value, ApiError> {
    let _guard = state::lock(&state::dir().join("metrics.lock"), None)?;
    if let Some(value) = enable {
        state::save(&state::dir().join("metrics-enabled.json"), &value)?;
    } else {
        state::open(&samples(), true)?.sync_all().map_err(io)?;
    }
    Ok(json!({"enabled":enabled()?}))
}

/// Only pass internal operation labels. Never include arguments, payloads or error strings.
pub fn record(operation: &str, start: Instant, result: &Result<Value, ApiError>) {
    let elapsed = start.elapsed();
    let dir = state::dir();
    if !dir.join("metrics-enabled.json").is_file() || !enabled().unwrap_or(false) {
        return;
    }
    let Ok(_guard) = state::lock(&dir.join("metrics.lock"), Some("metrics_busy")) else { return };
    if !enabled().unwrap_or(false) {
        return;
    }
    let _ = push(Sample {
        time: state::now_ms(),
        us: elapsed.as_micros() as u64,
        operation: operation.into(),
        ok: result.is_ok(),
        timeout: matches!(result,Err(e) if matches!(e.code.as_str(),"provider_timeout"|"task_timeout")),
    });
}

fn stats(rows: &[&Sample]) -> Value {
    let n = rows.len();
    let mut us: Vec<_> = rows.iter().map(|r| r.us).collect();
    us.sort_unstable();
    let p = |i: usize| us[(n * i).div_ceil(100) - 1];
    let failures = rows.iter().filter(|r| !r.ok).count();
    let timeouts = rows.iter().filter(|r| r.timeout).count();
    json!({"calls":n,"failures":failures,"timeouts":timeouts,"successRate":(n-failures) as f64/n as f64,
        "meanUs":(us.iter().map(|v|*v as u128).sum::<u128>()/n as u128) as u64,
        "p50Us":p(50),"p95Us":p(95),"p99Us":p(99)})
}

pub fn report(trend: bool) -> Result<Value, ApiError> {
    let rows = load()?;
    let mut groups = BTreeMap::new();
    for row in &rows {
        let bucket = if trend { row.time / 60000 * 60000 } else { 0 };
        groups.entry((bucket, &row.operation)).or_insert_with(Vec::new).push(row);
    }
    let mut out = Vec::new();
    for ((bucket, operation), items) in groups {
        let mut v = stats(&items);
        v["operation"] = json!(operation);
        if trend {
            v["minuteMs"] = json!(bucket);
        }
        out.push(v);
    }
    Ok(json!({"enabled":enabled()?,"capacity":LIMIT,"samples":rows.len(),"groups":out}))
}
#[test]
fn nearest_rank_and_timeout_subset() {
    let rows: Vec<_> = (1..=100)
        .rev()
        .map(|us| Sample { us, time: 0, operation: String::new(), ok: us > 2, timeout: us == 1 })
        .collect();
    let v = stats(&rows.iter().collect::<Vec<_>>());
    assert_eq!(
        v,
        json!({"calls":100,"failures":2,"timeouts":1,"successRate":0.98,"meanUs":50,"p50Us":50,"p95Us":95,"p99Us":99})
    );
}
