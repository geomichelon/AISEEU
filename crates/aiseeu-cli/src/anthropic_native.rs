//! SPDX-License-Identifier: Apache-2.0
//! Native, read-only Anthropic workspace Analytics beta adapter.
use super::billing_projection::{array, field_str, integer, label};
use super::connector::{config, field, latest_window_snapshot, load_json};
use super::native_billing::{days, get_json, money, now, now_ms};
use super::overview::Section;
use aiseeu_domain::Scope;
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};

const DAY: u64 = 86400;
const MIN_START: u64 = 1767225600;
const MAX_BYTES: u64 = 8 * 1024 * 1024;
pub(super) const VERSION: &str = "2026-10-21";
pub(super) const BETA: &str = "analytics-usage-cost-2026-08-24";

pub(super) fn validate_id(id: &str) -> Result<(), String> {
    if id.strip_prefix("wrkspc_").is_some_and(|s| {
        !s.is_empty()
            && s.len() <= 115
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    }) {
        Ok(())
    } else {
        Err("expected named Anthropic workspace ID (wrkspc_...)".into())
    }
}

#[derive(Clone, Copy)]
enum Endpoint {
    Cost,
    Usage,
}
impl Endpoint {
    fn url(self) -> &'static str {
        match self {
            Self::Cost => "https://api.anthropic.com/v1/organizations/analytics/cost",
            Self::Usage => "https://api.anthropic.com/v1/organizations/analytics/usage",
        }
    }
    fn groups(self) -> &'static [&'static str] {
        match self {
            Self::Cost => &["model", "cost_type", "token_type"],
            Self::Usage => &["model"],
        }
    }
}

// Exact decimal US cents -> USD millionths, half-even rounded per group.
fn cents(raw: &str) -> Result<i64, String> {
    let (negative, raw) = raw.strip_prefix('-').map_or((false, raw), |s| (true, s));
    let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
    if whole.is_empty()
        || whole.len() > 18
        || fraction.len() > 18
        || raw.ends_with('.')
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err("invalid decimal cents".into());
    }
    let n = format!("{whole}{fraction}")
        .parse::<i128>()
        .map_err(|_| "invalid decimal cents")?;
    let scaled = n * 10i128.pow((18 - fraction.len()) as u32);
    let divisor = 100_000_000_000_000i128;
    let q = scaled / divisor;
    let r = scaled % divisor;
    let rounded = q + i128::from(r > divisor / 2 || (r == divisor / 2 && q % 2 == 1));
    i64::try_from(if negative { -rounded } else { rounded })
        .map_err(|_| "cost outside supported range".into())
}

fn timestamp(v: &Value, key: &str, whole: bool) -> Result<u64, String> {
    let t = super::connector::ms(field(v, key)?)?;
    // Reject nonzero fractional timestamp on whole-range boundaries, including sub-ms.
    if whole {
        let parsed = time::OffsetDateTime::parse(
            field(v, key)?,
            &time::format_description::well_known::Rfc3339,
        )
        .map_err(|_| "invalid timestamp")?;
        if parsed.nanosecond() != 0 {
            return Err("expected whole-second UTC boundary".into());
        }
    }
    Ok(t)
}

fn project_row(
    endpoint: Endpoint,
    row: &Value,
    workspace: &str,
    start: u64,
    end: u64,
) -> Result<(Vec<Option<String>>, Value), String> {
    if timestamp(row, "starting_at", true)? != start * 1000
        || timestamp(row, "ending_at", true)? != end * 1000
    {
        return Err("foreign interval".into());
    }
    let group = &row["group"];
    if group["workspace_id"] != workspace
        || group.as_object().is_none_or(|g| {
            g.iter().any(|(k, v)| {
                k != "workspace_id" && !endpoint.groups().contains(&k.as_str()) && !v.is_null()
            })
        })
    {
        return Err("foreign workspace or unexpected group".into());
    }
    let key = endpoint
        .groups()
        .iter()
        .map(|k| label(group, k).map(|s| s.map(str::to_string)))
        .collect::<Result<Vec<_>, _>>()?;
    let result = match endpoint {
        Endpoint::Cost => {
            if row["cost"]["currency"] != "USD" {
                return Err("unsupported Analytics currency".into());
            }
            json!({"model":key[0],"cost_type":key[1],"token_type":key[2],"reported_micros":cents(field(&row["cost"],"amount")?)?.to_string()})
        }
        Endpoint::Usage => {
            let usage = row["usage"].as_object().ok_or("missing usage")?;
            let mut data = json!({"model":key[0]});
            for name in [
                "uncached_input_tokens",
                "cache_read_input_tokens",
                "output_tokens",
                "total_tokens",
                "requests",
            ] {
                let value = usage.get(name).unwrap_or(&Value::Null);
                if !value.is_null() {
                    integer(&row["usage"], name)?;
                }
                data[name] = value.clone();
            }
            let cache = &row["usage"]["cache_creation"];
            if !cache.is_null() && !cache.is_object() {
                return Err("invalid cache creation".into());
            }
            for name in ["ephemeral_1h_input_tokens", "ephemeral_5m_input_tokens"] {
                if !cache[name].is_null() {
                    integer(cache, name)?;
                }
                data[name] = cache[name].clone();
            }
            data
        }
    };
    Ok((key, result))
}

fn collect<F>(
    endpoint: Endpoint,
    workspace: &str,
    start: u64,
    end: u64,
    mut fetch: F,
) -> Result<(Vec<Value>, u64), String>
where
    F: FnMut(Endpoint, &[(&str, String)], u64) -> Result<(Value, u64), String>,
{
    let mut query = vec![
        ("starting_at", super::connector::iso(start * 1000)?),
        ("ending_at", super::connector::iso(end * 1000)?),
        ("limit", "500".into()),
        ("workspace_ids[]", workspace.into()),
        ("group_by[]", "workspace_id".into()),
    ];
    query.extend(
        endpoint
            .groups()
            .iter()
            .map(|g| ("group_by[]", g.to_string())),
    );
    let mut rows = Vec::new();
    let mut groups = BTreeSet::new();
    let mut cursors = BTreeSet::new();
    let mut bytes = 0u64;
    let mut freshness = u64::MAX;
    for _ in 0..32 {
        let (page, size) = fetch(endpoint, &query, MAX_BYTES - bytes)?;
        bytes = bytes
            .checked_add(size)
            .filter(|n| *n <= MAX_BYTES)
            .ok_or("response limit")?;
        let refreshed = timestamp(&page, "data_refreshed_at", false)?;
        if refreshed < end * 1000 {
            return Err("stale Analytics refresh watermark".into());
        }
        freshness = freshness.min(refreshed);
        // Check each page, not just the minimum watermark.
        if refreshed > now_ms()? {
            return Err("future Analytics refresh watermark".into());
        }
        for row in page["data"].as_array().ok_or("missing Analytics rows")? {
            let (key, item) = project_row(endpoint, row, workspace, start, end)?;
            if !groups.insert(key) || rows.len() >= 10000 {
                return Err("duplicate or excessive Analytics groups".into());
            }
            rows.push(item);
        }
        match page["has_more"].as_bool() {
            Some(false) if page["next_page"].is_null() => return Ok((rows, freshness)),
            Some(true) => {
                let cursor = page["next_page"]
                    .as_str()
                    .filter(|s| !s.is_empty() && s.len() <= 2048 && cursors.insert(s.to_string()))
                    .ok_or("invalid Analytics cursor")?;
                query.retain(|(k, _)| *k != "page");
                query.push(("page", cursor.into()));
            }
            _ => return Err("incomplete Analytics pages".into()),
        }
    }
    Err("Analytics pagination limit exceeded".into())
}

pub(super) fn sync(
    root: &Path,
    scope: &Scope,
    cfg: &Value,
    auth: &[(&str, String)],
) -> Result<(), String> {
    let workspace = field(cfg, "workspace")?;
    // Leave one full day for the beta API's reporting watermark.
    let end = (now()? / DAY * DAY)
        .checked_sub(DAY)
        .ok_or("invalid date window")?;
    let start = end
        .checked_sub(days(cfg)? * DAY)
        .filter(|n| *n >= MIN_START)
        .ok_or("unsupported date window")?;
    let (costs, cost_fresh) = collect(Endpoint::Cost, workspace, start, end, |e, q, l| {
        get_json(e.url(), q, auth, l)
    })?;
    let (usage, usage_fresh) = collect(Endpoint::Usage, workspace, start, end, |e, q, l| {
        get_json(e.url(), q, auth, l)
    })?;
    let snapshot = now_ms()?;
    let export = json!({"schema":"aiseeu-anthropic-billing-v1","workspace":workspace,"currency":"USD","start_ms":start*1000,"end_ms":end*1000,"snapshot_ms":snapshot,"cost_refreshed_ms":cost_fresh,"usage_refreshed_ms":usage_fresh,"costs":costs,"usage":usage});
    super::anthropic_billing::validate_projection(&export, workspace)?;
    let saved = json!({"schema":"aiseeu.native-anthropic.v1","project":scope.project,"revision":scope.revision,"export":export});
    let text = saved.to_string();
    if text.len() as u64 > MAX_BYTES {
        return Err("Anthropic snapshot exceeds limit".into());
    }
    super::onboarding::write_new(
        &root.join(format!("anthropic-{:020}-{snapshot:020}.json", end * 1000)),
        &text,
    )?;
    println!("Saved Anthropic workspace billing and usage. Run aiseeu analyze.");
    Ok(())
}

fn name(v: &Value, k: &str) -> Result<String, String> {
    Ok(label(v, k)?.unwrap_or("unknown").into())
}
fn counter(v: &Value, k: &str) -> String {
    v[k].as_u64()
        .map_or_else(|| "unknown".into(), |n| n.to_string())
}

pub(super) fn sections(root: &Path, scope: &Scope) -> Result<(Section, Section), String> {
    let cfg = config(root, scope, "anthropic")?;
    let saved = load_json(&latest_window_snapshot(root, "anthropic-")?)?;
    if saved["schema"] != "aiseeu.native-anthropic.v1"
        || saved["project"] != scope.project
        || saved["revision"] != scope.revision
        || saved.as_object().is_none_or(|o| o.len() != 4)
    {
        return Err("Anthropic snapshot scope mismatch".into());
    }
    let export = &saved["export"];
    let (total, requests) =
        super::anthropic_billing::validate_projection(export, field(&cfg, "workspace")?)?;
    let start = integer(export, "start_ms")?;
    let end = integer(export, "end_ms")?;
    if end - start != days(&cfg)? * DAY * 1000 {
        return Err("Anthropic configured window mismatch".into());
    }
    let window = format!(
        "Closed UTC window {} to {} (exclusive); extracted {}.",
        super::connector::iso(start)?,
        super::connector::iso(end)?,
        super::connector::iso(integer(export, "snapshot_ms")?)?
    );
    let cost = Section {
        title: "Anthropic reported billing".into(),
        detail: format!(
            "{window} Refreshed {}. Reported subtotal: USD {} (after discounts, before credits). Some fees may be missing; not final invoice or source-revision attribution.",
            super::connector::iso(integer(export, "cost_refreshed_ms")?)?,
            money(total)
        ),
        headers: vec![
            "Model",
            "Cost type",
            "Token type",
            "Currency",
            "Reported cost",
        ],
        rows: array(export, "costs")?
            .iter()
            .map(|r| {
                Ok(vec![
                    name(r, "model")?,
                    name(r, "cost_type")?,
                    name(r, "token_type")?,
                    "USD".into(),
                    money(
                        field_str(r, "reported_micros")?
                            .parse()
                            .map_err(|_| "invalid cost")?,
                    ),
                ])
            })
            .collect::<Result<Vec<_>, String>>()?,
    };
    let usage = Section {
        title: "Anthropic workspace usage".into(),
        detail: format!(
            "{window} Refreshed {}. Provider requests: {}. Missing counters remain unknown; no latency, fail, retry or quality evidence.",
            super::connector::iso(integer(export, "usage_refreshed_ms")?)?,
            requests.map_or_else(|| "unknown".into(), |n| n.to_string())
        ),
        headers: vec![
            "Model",
            "Model requests",
            "Uncached input tokens",
            "Cache read tokens",
            "Output tokens",
            "Total tokens",
            "Cache creation 1h tokens",
            "Cache creation 5m tokens",
        ],
        rows: array(export, "usage")?
            .iter()
            .map(|r| {
                let mut row = vec![name(r, "model")?];
                row.extend(
                    [
                        "requests",
                        "uncached_input_tokens",
                        "cache_read_input_tokens",
                        "output_tokens",
                        "total_tokens",
                        "ephemeral_1h_input_tokens",
                        "ephemeral_5m_input_tokens",
                    ]
                    .iter()
                    .map(|k| counter(r, k)),
                );
                Ok(row)
            })
            .collect::<Result<Vec<_>, String>>()?,
    };
    Ok((cost, usage))
}

pub(super) fn print_report(root: &Path, scope: &Scope) -> Result<(), String> {
    let (cost, usage) = sections(root, scope)?;
    for section in [cost, usage] {
        println!("{}\n{}", section.title, section.detail);
        for row in section.rows {
            println!(
                "{}",
                section
                    .headers
                    .iter()
                    .zip(row)
                    .map(|(h, v)| format!("{h}: {v}"))
                    .collect::<Vec<_>>()
                    .join(" | ")
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cents_and_privacy() {
        assert_eq!(cents("25.00004").unwrap(), 250000);
        assert_eq!(cents("0.00005").unwrap(), 0);
        assert_eq!(cents("-0.00015").unwrap(), -2);
        assert!(cents("1e2").is_err());
        let row = json!({"starting_at":"2026-01-01T00:00:00Z","ending_at":"2026-01-02T00:00:00Z","group":{"workspace_id":"wrkspc_fixture","model":"fixture"},"usage":{"requests":2,"secret":"private"}});
        let (_, projected) = project_row(
            Endpoint::Usage,
            &row,
            "wrkspc_fixture",
            MIN_START,
            MIN_START + DAY,
        )
        .unwrap();
        assert_eq!(projected["requests"], 2);
        assert!(projected["cache_read_input_tokens"].is_null());
        assert!(!projected.to_string().contains("private"));
        assert!(
            project_row(
                Endpoint::Usage,
                &row,
                "wrkspc_other",
                MIN_START,
                MIN_START + DAY
            )
            .is_err()
        );
        assert!(collect(Endpoint::Usage,"wrkspc_fixture",MIN_START,MIN_START+DAY,|_,_,_|Ok((json!({"data":[],"has_more":false,"next_page":null,"data_refreshed_at":"2026-01-01T00:00:00Z"}),10))).is_err());
    }
}
