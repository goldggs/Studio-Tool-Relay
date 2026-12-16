//! Registration readiness is separate from MCP initialize/tools discovery.
use serde_json::Value;
use std::{
    collections::BTreeSet,
    thread,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Studio {
    pub id: String,
    pub name: String,
}
pub struct Discovery {
    pub response: Value,
    pub studios: Vec<Studio>,
    pub attempts: usize,
    pub elapsed_ms: u128,
}
fn entries(value: &Value) -> Result<Option<Vec<Studio>>> {
    let Some(value) = value.get("studios") else {
        return Ok(None);
    };
    let list = value
        .as_array()
        .ok_or("Studio result's studios field is not an array")?;
    if list.len() > 256 {
        return Err("Studio list exceeds 256 entries".into());
    }
    let mut seen = BTreeSet::new();
    let mut studios = Vec::new();
    for entry in list {
        // Explicit known output forms, never a guessed/coerced or fabricated ID.
        let id = match (entry.get("id"), entry.get("studio_id")) {
            (Some(Value::String(id)), None) | (None, Some(Value::String(id))) => id,
            (Some(Value::String(a)), Some(Value::String(b))) if a == b => a,
            _ => {
                return Err(
                    "Studio entry needs a string id or studio_id; conflicting IDs are rejected"
                        .into(),
                );
            }
        };
        if id.is_empty()
            || id.len() > 512
            || id.chars().any(char::is_control)
            || !seen.insert(id.clone())
        {
            return Err("Studio list contains an invalid or duplicate ID".into());
        }
        studios.push(Studio {
            id: id.clone(),
            name: entry
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("(unnamed)")
                .to_owned(),
        });
    }
    Ok(Some(studios))
}
pub fn parse_studios(result: &Value) -> Result<Vec<Studio>> {
    if result
        .get("isError")
        .is_some_and(|v| v != &Value::Bool(false))
    {
        return Err("Studio enumeration returned an upstream error, not an empty list".into());
    }
    let mut candidates = Vec::new();
    if let Some(structured) = result.get("structuredContent")
        && let Some(list) = entries(structured)?
    {
        candidates.push(list);
    }
    if let Some(blocks) = result.get("content").and_then(Value::as_array) {
        for block in blocks {
            if block.get("type").and_then(Value::as_str) != Some("text") {
                continue;
            }
            if let Some(text) = block.get("text").and_then(Value::as_str)
                && let Ok(value) = serde_json::from_str::<Value>(text)
                && let Some(list) = entries(&value)?
            {
                candidates.push(list);
            }
        }
    }
    let first = candidates
        .first()
        .ok_or("Studio enumeration has no recognized studios array; not treated as empty")?;
    if candidates.iter().any(|list| list != first) {
        return Err("Conflicting Studio lists in content and structuredContent".into());
    }
    Ok(first.clone())
}

/// Repeat only list_roblox_studios while its successful result is empty. The
/// callback receives the shared deadline and must not allow a call to outlive it.
/// Errors, malformed lists and catalog changes propagate, never trigger retries.
pub fn wait_for_studios<F>(mut query: F, timeout: Duration, interval: Duration) -> Result<Discovery>
where
    F: FnMut(Instant) -> Result<Value>,
{
    if timeout.is_zero() || interval.is_zero() {
        return Err("Readiness bounds must be positive".into());
    }
    let started = Instant::now();
    let end = started + timeout;
    let mut last = None;
    for attempts in 1..=64 {
        if Instant::now() >= end {
            break;
        }
        let response = query(end)?;
        let studios = parse_studios(&response)?;
        let ready = !studios.is_empty();
        last = Some(Discovery {
            response,
            studios,
            attempts,
            elapsed_ms: started.elapsed().as_millis(),
        });
        if ready {
            break;
        }
        thread::sleep(interval.min(end.saturating_duration_since(Instant::now())));
    }
    let mut result = last.ok_or("Registration window ended before the first query")?;
    result.elapsed_ms = started.elapsed().as_millis();
    Ok(result)
}

pub fn select_studio(studios: &[Studio], selection: &str) -> Result<Option<String>> {
    if selection.is_empty() {
        return Ok(None);
    }
    if !selection.bytes().all(|b| b.is_ascii_digit()) {
        return Err("Choose a listed number, not a free-form Studio ID".into());
    }
    let index: usize = selection.parse()?;
    let selected = index
        .checked_sub(1)
        .and_then(|i| studios.get(i))
        .ok_or("Studio number is not in the displayed list")?;
    Ok(Some(selected.id.clone()))
}
