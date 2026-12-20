//! SPDX-License-Identifier: Apache-2.0
//! Shared bounded read-only transport and presentation helpers for provider billing.
use serde_json::Value;
use std::{io::Read, time::Duration};

pub(super) fn get_json(
    url: &'static str,
    query: &[(&str, String)],
    auth: &[(&str, String)],
    limit: u64,
) -> Result<(Value, u64), String> {
    let tls = native_tls::TlsConnector::new().map_err(|_| "system TLS unavailable")?;
    let agent = ureq::AgentBuilder::new()
        .tls_connector(std::sync::Arc::new(tls))
        .redirects(0)
        .timeout(Duration::from_secs(30))
        .build();
    let mut req = agent.get(url).set("Accept", "application/json");
    for (key, value) in auth {
        req = req.set(key, value);
    }
    for (key, value) in query {
        req = req.query(key, value);
    }
    let response = req
        .call()
        .map_err(|_| "Provider GET failed; verify authorization and scope")?;
    if response.status() != 200 {
        return Err("unexpected provider status".into());
    }
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "provider response unreadable")?;
    if bytes.len() as u64 > limit {
        return Err("provider response limit".into());
    }
    let body = serde_json::from_slice(&bytes).map_err(|_| "invalid provider JSON")?;
    Ok((body, bytes.len() as u64))
}

pub(super) fn days(cfg: &Value) -> Result<u64, String> {
    cfg["days"]
        .as_u64()
        .filter(|d| (1..=31).contains(d))
        .ok_or_else(|| "choose 1–31 closed UTC days".into())
}

pub(super) fn now() -> Result<u64, String> {
    u64::try_from(time::OffsetDateTime::now_utc().unix_timestamp())
        .map_err(|_| "invalid clock".into())
}

pub(super) fn now_ms() -> Result<u64, String> {
    u64::try_from(time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000)
        .map_err(|_| "invalid clock".into())
}

pub(super) fn money(n: i64) -> String {
    let abs = n.unsigned_abs();
    format!(
        "{}{}.{:06}",
        if n < 0 { "-" } else { "" },
        abs / 1_000_000,
        abs % 1_000_000
    )
}
