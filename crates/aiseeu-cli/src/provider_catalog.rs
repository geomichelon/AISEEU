//! SPDX-License-Identifier: Apache-2.0
//! Explicitly authorized model-list GETs; never inference or credential persistence.
use aiseeu_domain::Scope;
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};

const MAX_PAGES: usize = 8;
const MAX_MODELS: usize = 4096;
const MAX_BYTES: u64 = 8 * 1024 * 1024;
const REPLICATE_URL: &str = "https://api.replicate.com/v1/models";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Provider {
    OpenAi,
    Anthropic,
    Google,
    Replicate,
}

impl Provider {
    pub(super) fn parse(name: &str) -> Result<Self, String> {
        match name {
            "openai" => Ok(Self::OpenAi),
            "anthropic" => Ok(Self::Anthropic),
            "google" => Ok(Self::Google),
            "replicate" => Ok(Self::Replicate),
            _ => Err("choose openai, anthropic, google or replicate".into()),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::Anthropic => "anthropic",
            Self::Google => "google",
            Self::Replicate => "replicate",
        }
    }

    fn url(self) -> &'static str {
        match self {
            Self::OpenAi => "https://api.openai.com/v1/models",
            Self::Anthropic => "https://api.anthropic.com/v1/models",
            Self::Google => "https://generativelanguage.googleapis.com/v1beta/models",
            Self::Replicate => REPLICATE_URL,
        }
    }

    fn credential(self) -> &'static str {
        match self {
            Self::OpenAi => "OPENAI_API_KEY",
            Self::Anthropic => "ANTHROPIC_API_KEY",
            Self::Google => "GEMINI_API_KEY",
            Self::Replicate => "REPLICATE_API_TOKEN",
        }
    }

    fn headers(self, token: String) -> Vec<(&'static str, String)> {
        match self {
            Self::Google => vec![("x-goog-api-key", token)],
            Self::Anthropic => vec![
                ("x-api-key", token),
                ("anthropic-version", "2023-06-01".into()),
            ],
            _ => vec![("Authorization", format!("Bearer {token}"))],
        }
    }

    fn visibility(self) -> &'static str {
        if self == Self::Replicate {
            "public_models_only"
        } else {
            "credential_visible_models"
        }
    }

    fn query(self, cursor: Option<&str>) -> Vec<(&'static str, String)> {
        let (limit, next) = match self {
            Self::OpenAi => ("limit", "after"),
            Self::Anthropic => ("limit", "after_id"),
            Self::Google => ("pageSize", "pageToken"),
            Self::Replicate => return vec![],
        };
        let mut query = vec![(limit, "100".into())];
        if let Some(cursor) = cursor {
            query.push((next, cursor.into()));
        }
        query
    }
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'/' | b':'))
}

fn cursor(value: &Value) -> Result<String, String> {
    value
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 2048 && s.bytes().all(|b| (33..=126).contains(&b)))
        .map(str::to_owned)
        .ok_or_else(|| "invalid provider pagination cursor".into())
}

// Never follow a returned arbitrary URL, even on the same host. Accept only the
// documented cursor query on the exact fixed endpoint and reconstruct it.
fn replicate_cursor(value: &Value) -> Result<String, String> {
    let raw = cursor(value)?;
    let prefix = format!("{REPLICATE_URL}?cursor=");
    let token = raw
        .strip_prefix(&prefix)
        .filter(|s| {
            !s.is_empty()
                && s.bytes().all(|b| {
                    b.is_ascii_alphanumeric()
                        || matches!(b, b'-' | b'_' | b'.' | b'~' | b'%' | b'=' | b'+' | b'/')
                })
        })
        .ok_or("unexpected Replicate pagination URL")?;
    Ok(token.to_owned())
}

fn next_cursor(provider: Provider, page: &Value) -> Result<Option<String>, String> {
    match provider {
        Provider::OpenAi | Provider::Anthropic => match page.get("has_more") {
            Some(Value::Bool(true)) => cursor(&page["last_id"]).map(Some),
            Some(Value::Bool(false)) => Ok(None),
            None if provider == Provider::OpenAi => Ok(None),
            _ => Err("invalid provider pagination flag".into()),
        },
        Provider::Google => match page.get("nextPageToken") {
            None => Ok(None),
            Some(value) => cursor(value).map(Some),
        },
        Provider::Replicate => match page.get("next") {
            Some(Value::Null) => Ok(None),
            Some(value) => replicate_cursor(value).map(Some),
            None => Err("missing Replicate pagination field".into()),
        },
    }
}

fn model_id(provider: Provider, row: &Value) -> Result<String, String> {
    let invalid = || "invalid provider model identity".to_owned();
    let id = match provider {
        Provider::OpenAi | Provider::Anthropic => {
            row["id"].as_str().ok_or_else(invalid)?.to_owned()
        }
        Provider::Google => row["name"]
            .as_str()
            .and_then(|s| s.strip_prefix("models/"))
            .filter(|s| !s.contains('/'))
            .ok_or_else(invalid)?
            .to_owned(),
        Provider::Replicate => {
            let part = |key: &str| {
                row[key]
                    .as_str()
                    .filter(|s| valid_id(s) && !s.contains(['/', ':']))
                    .ok_or_else(invalid)
            };
            format!("{}/{}", part("owner")?, part("name")?)
        }
    };
    if !valid_id(&id) {
        return Err(invalid());
    }
    Ok(id)
}

pub(super) struct LiveCatalog {
    provider: Provider,
    models: BTreeSet<String>,
    pages: usize,
    complete: bool,
    captured_at: String,
}

impl LiveCatalog {
    pub(super) fn metadata(&self) -> Value {
        json!({
            "kind": "provider_list_response",
            "provider": self.provider.name(),
            "visibility": self.provider.visibility(),
            "captured_at": self.captured_at,
            "pages": self.pages,
            "entries": self.models.len(),
            "pagination_complete": self.complete,
            "limits": "Eight pages, 4096 model IDs, 8 MiB of response bodies. A complete pagination sequence is not proof of entitlement or inference availability."
        })
    }

    pub(super) fn status(&self, provider: &str, model: &str) -> &'static str {
        if provider != self.provider.name() {
            "provider_not_queried"
        } else if self.models.contains(model) {
            "listed_by_provider"
        } else {
            "not_listed_in_provider_response"
        }
    }

    pub(super) fn report(&self, scope: &Scope) -> Value {
        json!({
            "schema": "aiseeu.live-model-catalog.v1",
            "scope": {"project": scope.project, "revision": scope.revision},
            "catalog": self.metadata(),
            "models": self.models,
            "limitations": "Local explicit listing: model IDs can include private names. Do not share without review. No inference, usage, account identity or availability guarantee."
        })
    }
}

fn collect<F>(provider: Provider, mut fetch: F) -> Result<LiveCatalog, String>
where
    F: FnMut(&str, &[(&str, String)], u64) -> Result<(Value, u64), String>,
{
    let mut models = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut continuation: Option<String> = None;
    let mut bytes = 0;
    let mut pages = 0;
    let mut complete = false;
    for _ in 0..MAX_PAGES {
        let url = if provider == Provider::Replicate {
            continuation.as_ref().map_or_else(
                || provider.url().to_owned(),
                |c| format!("{REPLICATE_URL}?cursor={c}"),
            )
        } else {
            provider.url().to_owned()
        };
        let query = provider.query(continuation.as_deref());
        let (page, size) = fetch(&url, &query, MAX_BYTES - bytes)?;
        pages += 1;
        bytes = bytes
            .checked_add(size)
            .filter(|n| *n <= MAX_BYTES)
            .ok_or("provider catalog response limit")?;
        let field = match provider {
            Provider::Google => "models",
            Provider::Replicate => "results",
            _ => "data",
        };
        for row in page[field]
            .as_array()
            .ok_or("invalid provider model list")?
        {
            if !models.insert(model_id(provider, row)?) {
                return Err("duplicate provider model identity; retry listing".into());
            }
            if models.len() > MAX_MODELS {
                return Err("provider model count limit".into());
            }
        }
        continuation = next_cursor(provider, &page)?;
        let Some(next) = &continuation else {
            complete = true;
            break;
        };
        if !seen.insert(next.clone()) {
            return Err("repeated provider pagination cursor".into());
        }
        if bytes == MAX_BYTES {
            break;
        }
    }
    let captured_at = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .map_err(|_| "invalid catalog capture time")?;
    Ok(LiveCatalog {
        provider,
        models,
        pages,
        complete,
        captured_at,
    })
}

pub(super) fn fetch(workspace: &Path, provider: Provider) -> Result<LiveCatalog, String> {
    if super::examples::is_offline(workspace) {
        return Err("live provider catalog disabled in offline examples".into());
    }
    let token = super::credentials::read(provider.credential())?;
    let headers = provider.headers(token);
    collect(provider, |url, query, limit| {
        super::native_billing::get_json(url, query, &headers, limit)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openai_supports_legacy_and_cursor_paginated_responses() {
        let legacy = collect(Provider::OpenAi, |url, query, _| {
            assert_eq!(url, "https://api.openai.com/v1/models");
            assert_eq!(query, &[("limit", String::from("100"))]);
            Ok((json!({"data":[{"id":"gpt-4o","owned_by":"private"}]}), 10))
        })
        .unwrap();
        assert!(legacy.complete);
        assert_eq!(legacy.status("openai", "gpt-4o"), "listed_by_provider");
        assert_eq!(legacy.status("google", "gpt-4o"), "provider_not_queried");
        assert!(!legacy.metadata().to_string().contains("private"));
        let mut calls = 0;
        let listed = collect(Provider::OpenAi, |_, query, _| {
            calls += 1;
            if calls == 1 {
                Ok((
                    json!({"data":[{"id":"a"}],"has_more":true,"last_id":"a"}),
                    10,
                ))
            } else {
                assert_eq!(query[1], ("after", String::from("a")));
                Ok((json!({"data":[{"id":"b"}],"has_more":false}), 10))
            }
        })
        .unwrap();
        assert!(listed.complete);
        assert_eq!(listed.models.len(), 2);
    }

    #[test]
    fn google_and_anthropic_use_provider_specific_cursor_and_identity() {
        let mut calls = 0;
        let google = collect(Provider::Google, |url, query, _| {
            assert_eq!(
                url,
                "https://generativelanguage.googleapis.com/v1beta/models"
            );
            calls += 1;
            if calls == 1 {
                Ok((
                    json!({"models":[{"name":"models/gemini-2.5-flash"}],"nextPageToken":"token"}),
                    10,
                ))
            } else {
                assert_eq!(query[1], ("pageToken", String::from("token")));
                Ok((json!({"models":[{"name":"models/gemini-2.5-pro"}]}), 10))
            }
        })
        .unwrap();
        assert_eq!(
            google.status("google", "gemini-2.5-flash"),
            "listed_by_provider"
        );
        assert_eq!(
            google.status("google", "models/gemini-2.5-flash"),
            "not_listed_in_provider_response"
        );
        let mut calls = 0;
        let claude = collect(Provider::Anthropic, |_, query, _| {
            calls += 1;
            if calls == 1 {
                Ok((
                    json!({"data":[{"id":"claude-a"}],"has_more":true,"last_id":"claude-a"}),
                    10,
                ))
            } else {
                assert_eq!(query[1], ("after_id", String::from("claude-a")));
                Ok((json!({"data":[{"id":"claude-b"}],"has_more":false}), 10))
            }
        })
        .unwrap();
        assert!(claude.complete);
    }

    #[test]
    fn replicate_is_public_and_only_accepts_fixed_cursor_endpoint() {
        let mut calls = 0;
        let catalog = collect(Provider::Replicate, |url, _, _| {
            calls += 1;
            if calls == 1 {
                Ok((json!({"results":[{"owner":"owner","name":"model"}],"next":format!("{REPLICATE_URL}?cursor=abc%3D")}), 10))
            } else {
                assert_eq!(url, format!("{REPLICATE_URL}?cursor=abc%3D"));
                Ok((json!({"results":[],"next":null}), 10))
            }
        })
        .unwrap();
        assert_eq!(
            catalog.status("replicate", "owner/model"),
            "listed_by_provider"
        );
        assert_eq!(catalog.metadata()["visibility"], "public_models_only");
        for url in [
            "https://evil.invalid/v1/models?cursor=a",
            "https://api.replicate.com/v1/predictions?cursor=a",
            "https://api.replicate.com/v1/models?cursor=a&other=b",
        ] {
            assert!(replicate_cursor(&json!(url)).is_err());
        }
    }

    #[test]
    fn page_limit_marks_partial_and_invalid_responses_fail_closed() {
        let mut page = 0;
        let catalog = collect(Provider::Google, |_, _, _| {
            page += 1;
            Ok((json!({"models":[{"name":format!("models/m{page}")}],"nextPageToken":format!("p{page}")}), 10))
        })
        .unwrap();
        assert_eq!(page, MAX_PAGES);
        assert!(!catalog.complete);
        assert!(collect(Provider::Anthropic, |_, _, _| Ok((json!({"data":[]}), 1))).is_err());
        assert!(
            collect(Provider::Google, |_, _, _| Ok((
                json!({"models":[],"nextPageToken":"repeat"}),
                1
            )))
            .is_err()
        );
        assert!(
            collect(Provider::OpenAi, |_, _, _| Ok((
                json!({"data":[{"id":"invalid secret"}]}),
                1
            )))
            .is_err()
        );
        assert!(
            collect(Provider::OpenAi, |_, _, _| Ok((
                json!({"data":[]}),
                MAX_BYTES + 1
            )))
            .is_err()
        );
    }

    #[test]
    fn credentials_use_provider_headers_not_query_parameters() {
        assert_eq!(
            Provider::Google.headers("fake".into()),
            vec![("x-goog-api-key", "fake".into())]
        );
        assert_eq!(
            Provider::Anthropic.headers("fake".into())[0],
            ("x-api-key", "fake".into())
        );
        assert_eq!(
            Provider::OpenAi.headers("fake".into()),
            vec![("Authorization", "Bearer fake".into())]
        );
        assert_eq!(
            Provider::Replicate.headers("fake".into()),
            vec![("Authorization", "Bearer fake".into())]
        );
    }
}
