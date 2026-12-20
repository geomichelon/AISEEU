//! SPDX-License-Identifier: Apache-2.0
//! Read-only, scoped OpenAI administration aggregates. No inference requests.
use super::connector::{config, field, latest_window_snapshot, load_json};
use super::overview::Section;
use aiseeu_domain::Scope;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
    time::Duration,
};

const DAY: u64 = 86400;
const SCALE: i128 = 1_000_000_000_000_000_000;
const MICRO: i128 = SCALE / 1_000_000;
const MAX_BYTES: u64 = 8 * 1024 * 1024;

pub(super) fn validate_id(id: &str) -> Result<(), String> {
    if id.strip_prefix("proj_").is_some_and(|s| {
        !s.is_empty()
            && s.len() <= 120
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    }) {
        Ok(())
    } else {
        Err("expected OpenAI project ID (proj_...)".into())
    }
}

fn integer(v: &Value) -> Result<u64, String> {
    v.as_u64()
        .filter(|n| *n <= i64::MAX as u64)
        .ok_or_else(|| "invalid counter".into())
}

fn group(v: &Value, key: &str) -> Result<Option<String>, String> {
    match v.get(key) {
        Some(Value::Null) => Ok(None),
        Some(Value::String(s))
            if !s.is_empty() && s.len() <= 256 && s.bytes().all(|b| (32..=126).contains(&b)) =>
        {
            Ok(Some(s.clone()))
        }
        _ => Err("invalid group label".into()),
    }
}

// Parse the JSON number lexeme (arbitrary_precision). Never convert to f64.
// Reject precision beyond 18 fractional digits, even rather than silently rounding.
fn fixed(v: &Value) -> Result<i128, String> {
    let raw = v.as_number().ok_or("invalid cost number")?.to_string();
    let (negative, raw) = raw
        .strip_prefix('-')
        .map_or((false, raw.as_str()), |s| (true, s));
    let (mantissa, exp) = match raw.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<i32>().map_err(|_| "invalid cost exponent")?),
        None => (raw, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        return Ok(0);
    }
    let power = 18i32
        .checked_add(exp)
        .and_then(|p| p.checked_sub(i32::try_from(fraction.len()).ok()?))
        .ok_or("invalid precision")?;
    if !(0..=38).contains(&power) {
        return Err("unsupported cost precision".into());
    }
    let n = digits
        .parse::<i128>()
        .map_err(|_| "cost overflow")?
        .checked_mul(10i128.checked_pow(power as u32).ok_or("cost overflow")?)
        .ok_or("cost overflow")?;
    if n > i128::from(i64::MAX) * MICRO {
        return Err("cost outside supported range".into());
    }
    Ok(if negative { -n } else { n })
}

fn micros(n: i128) -> Result<i64, String> {
    let q = n / MICRO;
    let r = (n % MICRO).abs();
    let round = r > MICRO / 2 || (r == MICRO / 2 && q % 2 != 0);
    i64::try_from(q + if round { n.signum() } else { 0 }).map_err(|_| "cost total overflow".into())
}

#[derive(Clone, Copy)]
enum Endpoint {
    Costs,
    Usage,
}
impl Endpoint {
    fn path(self) -> &'static str {
        match self {
            Self::Costs => "costs",
            Self::Usage => "usage/completions",
        }
    }
    fn group(self) -> &'static str {
        match self {
            Self::Costs => "line_item",
            Self::Usage => "model",
        }
    }
    fn object(self) -> &'static str {
        match self {
            Self::Costs => "organization.costs.result",
            Self::Usage => "organization.usage.completions.result",
        }
    }
}

fn collect<F>(
    endpoint: Endpoint,
    project: &str,
    start: u64,
    end: u64,
    mut fetch: F,
) -> Result<Vec<Value>, String>
where
    F: FnMut(Endpoint, &[(&str, String)], u64) -> Result<(Value, u64), String>,
{
    let mut query = vec![
        ("start_time", start.to_string()),
        ("end_time", end.to_string()),
        ("bucket_width", "1d".into()),
        ("limit", "7".into()),
        ("project_ids[]", project.into()),
        ("group_by", "project_id".into()),
        ("group_by", endpoint.group().into()),
    ];
    let mut cursors = BTreeSet::new();
    let mut bytes = 0u64;
    let mut expected = start;
    let mut rows = Vec::new();
    for _ in 0..32 {
        let (page, size) = fetch(endpoint, &query, MAX_BYTES - bytes)?;
        bytes = bytes
            .checked_add(size)
            .filter(|n| *n <= MAX_BYTES)
            .ok_or("response limit")?;
        if page["object"] != "page" {
            return Err("invalid OpenAI page".into());
        }
        for bucket in page["data"].as_array().ok_or("missing buckets")? {
            if bucket["object"] != "bucket"
                || integer(&bucket["start_time"])? != expected
                || integer(&bucket["end_time"])? != expected + DAY
                || expected + DAY > end
            {
                return Err("incomplete or invalid daily bucket coverage".into());
            }
            expected += DAY;
            let mut seen = BTreeSet::new();
            for row in bucket["results"].as_array().ok_or("missing results")? {
                if row["object"] != endpoint.object()
                    || row["project_id"] != project
                    || !seen.insert(group(row, endpoint.group())?)
                    || rows.len() >= 10000
                {
                    return Err("foreign, duplicate, invalid or excessive OpenAI rows".into());
                }
                rows.push(row.clone());
            }
        }
        match page["has_more"].as_bool() {
            Some(false) if page["next_page"].is_null() && expected == end => return Ok(rows),
            Some(true) => {
                let cursor = page["next_page"]
                    .as_str()
                    .filter(|s| !s.is_empty() && s.len() <= 2048 && cursors.insert(s.to_string()))
                    .ok_or("invalid OpenAI cursor")?;
                query.retain(|(k, _)| *k != "page");
                query.push(("page", cursor.into()));
            }
            _ => return Err("incomplete OpenAI pages".into()),
        }
    }
    Err("OpenAI pagination limit exceeded".into())
}

fn projection(
    project: &str,
    start: u64,
    end: u64,
    snapshot: u64,
    costs: &[Value],
    usage: &[Value],
) -> Result<Value, String> {
    let mut currency = None::<String>;
    let mut cost_groups = BTreeMap::<Option<String>, i128>::new();
    for row in costs {
        let c = field(&row["amount"], "currency")?;
        if c.len() != 3
            || !c.bytes().all(|b| b.is_ascii_lowercase())
            || currency.as_deref().is_some_and(|old| old != c)
        {
            return Err("invalid or mixed currency".into());
        }
        currency = Some(c.to_string());
        let total = cost_groups.entry(group(row, "line_item")?).or_default();
        *total = total
            .checked_add(fixed(&row["amount"]["value"])?)
            .ok_or("cost overflow")?;
    }
    let costs = cost_groups
        .into_iter()
        .map(|(label, n)| Ok(json!({"line_item":label,"reported_micros":micros(n)?.to_string()})))
        .collect::<Result<Vec<_>, String>>()?;
    let mut usage_groups = BTreeMap::<Option<String>, [Option<u64>; 4]>::new();
    for row in usage {
        let g = usage_groups
            .entry(group(row, "model")?)
            .or_insert([Some(0); 4]);
        for (i, field) in [
            "num_model_requests",
            "input_tokens",
            "output_tokens",
            "input_cached_tokens",
        ]
        .iter()
        .enumerate()
        {
            if i == 3 && row[*field].is_null() {
                g[i] = None;
                continue;
            }
            let count = integer(&row[*field])?;
            if let Some(n) = g[i] {
                g[i] = Some(
                    n.checked_add(count)
                        .filter(|n| *n <= i64::MAX as u64)
                        .ok_or("counter overflow")?,
                );
            }
        }
    }
    let usage: Vec<_> = usage_groups.into_iter().map(|(model,g)| json!({"model":model,"num_model_requests":g[0],"input_tokens":g[1],"output_tokens":g[2],"input_cached_tokens":g[3]})).collect();
    let result = json!({"schema":"aiseeu-openai-billing-v1","openai_project":project,"currency":currency.ok_or("no reported costs; not proof of zero")?.to_uppercase(),"start_ms":start*1000,"end_ms":end*1000,"snapshot_ms":snapshot*1000,"costs":costs,"completions_usage":usage});
    super::openai_billing::validate_projection(&result, project)?;
    Ok(result)
}

fn request(
    endpoint: Endpoint,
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
    let mut req = agent
        .get(&format!(
            "https://api.openai.com/v1/organization/{}",
            endpoint.path()
        ))
        .set("Accept", "application/json");
    for (key, value) in auth {
        req = req.set(key, value);
    }
    for (key, value) in query {
        req = req.query(key, value);
    }
    let response = req
        .call()
        .map_err(|_| "OpenAI Admin API GET failed; verify authorization and selected project")?;
    if response.status() != 200 {
        return Err("unexpected OpenAI status".into());
    }
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "OpenAI response unreadable")?;
    if bytes.len() as u64 > limit {
        return Err("OpenAI response limit".into());
    }
    let body = serde_json::from_slice(&bytes).map_err(|_| "invalid OpenAI JSON")?;
    Ok((body, bytes.len() as u64))
}

pub(super) fn days(cfg: &Value) -> Result<u64, String> {
    cfg["days"]
        .as_u64()
        .filter(|d| (1..=31).contains(d))
        .ok_or_else(|| "choose 1–31 closed UTC days".into())
}

fn now() -> Result<u64, String> {
    u64::try_from(time::OffsetDateTime::now_utc().unix_timestamp())
        .map_err(|_| "invalid clock".into())
}

pub(super) fn sync(
    root: &Path,
    scope: &Scope,
    cfg: &Value,
    auth: &[(&str, String)],
) -> Result<(), String> {
    let project = field(cfg, "remote_project")?;
    let end = now()? / DAY * DAY;
    let start = end
        .checked_sub(days(cfg)? * DAY)
        .ok_or("invalid date window")?;
    let costs = collect(Endpoint::Costs, project, start, end, |e, q, l| {
        request(e, q, auth, l)
    })?;
    let usage = collect(Endpoint::Usage, project, start, end, |e, q, l| {
        request(e, q, auth, l)
    })?;
    let result = projection(project, start, end, now()?, &costs, &usage)?;
    let saved = json!({"schema":"aiseeu.native-openai.v1","project":scope.project,"revision":scope.revision,"export":result});
    let text = saved.to_string();
    if text.len() as u64 > MAX_BYTES {
        return Err("OpenAI snapshot exceeds limit".into());
    }
    let timestamp = now()?;
    let path = root.join(format!(
        "openai-{:020}-{:020}.json",
        end * 1000,
        timestamp * 1000
    ));
    super::onboarding::write_new(&path, &text)?;
    println!(
        "Saved OpenAI reported billing and completion counters ({} closed UTC days). Run aiseeu analyze.",
        days(cfg)?
    );
    Ok(())
}

fn money(n: i64) -> String {
    let nabs = n.unsigned_abs();
    format!(
        "{}{}.{:06}",
        if n < 0 { "-" } else { "" },
        nabs / 1_000_000,
        nabs % 1_000_000
    )
}

pub(super) fn sections(root: &Path, scope: &Scope) -> Result<(Section, Section), String> {
    let cfg = config(root, scope, "openai")?;
    let saved = load_json(&latest_window_snapshot(root, "openai-")?)?;
    if saved["schema"] != "aiseeu.native-openai.v1"
        || saved["project"] != scope.project
        || saved["revision"] != scope.revision
        || saved.as_object().is_none_or(|o| o.len() != 4)
    {
        return Err("OpenAI snapshot scope mismatch".into());
    }
    let export = &saved["export"];
    let (total, requests) =
        super::openai_billing::validate_projection(export, field(&cfg, "remote_project")?)?;
    let start = integer(&export["start_ms"])?;
    let end = integer(&export["end_ms"])?;
    if end - start != days(&cfg)? * DAY * 1000 {
        return Err("OpenAI configured window mismatch".into());
    }
    let window = format!(
        "Closed UTC window {} to {} (exclusive); extracted {}.",
        super::connector::iso(start)?,
        super::connector::iso(end)?,
        super::connector::iso(integer(&export["snapshot_ms"])?)?
    );
    let currency = field(export, "currency")?;
    let costs = export["costs"].as_array().ok_or("missing costs")?;
    let usage = export["completions_usage"]
        .as_array()
        .ok_or("missing usage")?;
    let cost = Section {
        title: "OpenAI reported billing".into(),
        detail: format!(
            "{window} Reported subtotal: {currency} {}. Not final invoice; no attribution to models or source revisions.",
            money(total)
        ),
        headers: vec!["Line item", "Currency", "Reported cost"],
        rows: costs
            .iter()
            .map(|r| {
                Ok(vec![
                    group(r, "line_item")?.unwrap_or_else(|| "unknown".into()),
                    currency.into(),
                    money(
                        field(r, "reported_micros")?
                            .parse()
                            .map_err(|_| "invalid cost")?,
                    ),
                ])
            })
            .collect::<Result<Vec<_>, String>>()?,
    };
    let usage = Section {
        title: "OpenAI completions usage".into(),
        detail: format!(
            "{window} {requests} reported model requests; completions only. Not local attempts; no failure, retry, latency, quality or per-model cost evidence."
        ),
        headers: vec![
            "Model",
            "Model requests",
            "Input tokens",
            "Output tokens",
            "Cached input tokens",
        ],
        rows: usage
            .iter()
            .map(|r| {
                Ok(vec![
                    group(r, "model")?.unwrap_or_else(|| "unknown".into()),
                    integer(&r["num_model_requests"])?.to_string(),
                    integer(&r["input_tokens"])?.to_string(),
                    integer(&r["output_tokens"])?.to_string(),
                    r["input_cached_tokens"]
                        .as_u64()
                        .map_or_else(|| "unknown".into(), |n| n.to_string()),
                ])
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
    fn exact_cost_rounding_and_bounds() {
        let parse = |s: &str| fixed(&serde_json::from_str(s).unwrap()).unwrap();
        assert_eq!(micros(parse("0.0000005")).unwrap(), 0);
        assert_eq!(micros(parse("0.0000015")).unwrap(), 2);
        assert_eq!(micros(parse("-0.0000015")).unwrap(), -2);
        assert_eq!(micros(parse("1.23456789e-2")).unwrap(), 12346);
        assert_eq!(micros(parse("0.0000004") + parse("0.0000004")).unwrap(), 1);
        assert!(fixed(&serde_json::from_str("1e-30").unwrap()).is_err());
    }
    #[test]
    fn complete_scoped_pagination_and_projection() {
        let row = json!({"object":"organization.costs.result","amount":{"value":0.125,"currency":"usd"},"project_id":"proj_test","line_item":"test","private":"secret"});
        let mut calls = 0;
        let rows=collect(Endpoint::Costs,"proj_test",DAY,3*DAY,|_,q,_|{
            calls+=1;
            assert!(q.contains(&("project_ids[]","proj_test".into())));
            let start=DAY*calls;
            Ok((json!({"object":"page","data":[{"object":"bucket","start_time":start,"end_time":start+DAY,"results":[row.clone()]}],"has_more":calls==1,"next_page":if calls==1 {json!("next")} else {Value::Null}}),10))
        }).unwrap();
        let result = projection("proj_test", DAY, 3 * DAY, 3 * DAY, &rows, &[]).unwrap();
        assert_eq!(result["costs"][0]["reported_micros"], "250000");
        assert!(!result.to_string().contains("secret"));
        let invalid = collect(Endpoint::Costs, "proj_other", DAY, 2 * DAY, |_, _, _| {
            Ok((
                json!({"object":"page","data":[{"object":"bucket","start_time":DAY,"end_time":2*DAY,"results":[row.clone()]}],"has_more":false,"next_page":null}),
                10,
            ))
        });
        assert!(invalid.is_err());
        assert!(
            collect(Endpoint::Usage, "proj_test", DAY, 2 * DAY, |_, _, _| Ok((
                json!({"object":"page","data":[],"has_more":false,"next_page":null}),
                10
            )))
            .is_err()
        );
    }
}
