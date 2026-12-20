//! SPDX-License-Identifier: Apache-2.0
//! Shared projected billing input validation.

use serde_json::Value;

pub(crate) fn field_str<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| "missing or invalid string field".into())
}

pub(crate) fn integer(value: &Value, key: &str) -> Result<u64, String> {
    value
        .get(key)
        .and_then(Value::as_u64)
        .filter(|n| *n <= i64::MAX as u64)
        .ok_or_else(|| "missing or invalid integer field".into())
}

pub(crate) fn fields(value: &Value, keys: &[&str]) -> Result<(), String> {
    let object = value.as_object().ok_or("expected object")?;
    if object.len() != keys.len() || !keys.iter().all(|key| object.contains_key(*key)) {
        return Err("unexpected project export fields".into());
    }
    Ok(())
}

pub(crate) fn label<'a>(value: &'a Value, key: &str) -> Result<Option<&'a str>, String> {
    let item = value.get(key).ok_or("missing group label")?;
    if item.is_null() {
        return Ok(None);
    }
    let text = item.as_str().ok_or("invalid group label")?;
    if text.is_empty() || text.len() > 256 || !text.bytes().all(|b| (32..=126).contains(&b)) {
        return Err("invalid group label".into());
    }
    Ok(Some(text))
}

pub(crate) fn array<'a>(value: &'a Value, key: &str) -> Result<&'a [Value], String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .filter(|a| a.len() <= 10_000)
        .map(Vec::as_slice)
        .ok_or_else(|| "invalid group array".into())
}
