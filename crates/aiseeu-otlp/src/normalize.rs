//! SPDX-License-Identifier: Apache-2.0
//! Explicit mapping for one attempt per span; never retain unrestricted attributes.

use aiseeu_domain::{Observation, Outcome, RuntimeEvidence, Scope, valid_identifier};
use opentelemetry_proto::tonic::{
    collector::trace::v1::ExportTraceServiceRequest,
    common::v1::{KeyValue, any_value::Value},
    trace::v1::Span,
};
use std::fmt::Write;

pub(crate) struct Batch {
    pub events: Vec<RuntimeEvidence>,
    pub rejected: usize,
}

/// Deliberately no arbitrary names or values in error messages.
type MappingResult<T> = Result<T, ()>;

pub(crate) fn map_export(export: ExportTraceServiceRequest, scope: &Scope) -> MappingResult<Batch> {
    let mut result = Batch {
        events: Vec::new(),
        rejected: 0,
    };
    let mut count = 0;
    for resource in export.resource_spans {
        for instrumentation in resource.scope_spans {
            for span in instrumentation.spans {
                count += 1;
                if count > super::MAX_SPANS {
                    return Err(());
                }
                match map_span(span, scope) {
                    Ok(event) => result.events.push(event),
                    Err(()) => result.rejected += 1,
                }
            }
        }
    }
    Ok(result)
}

// Only allowlisted exact keys are inspected. Duplicate or wrongly typed
// allowlisted values are rejected. Arbitrary attributes, span names, resource
// fields, events, links and status messages are dropped without logging.
fn value<'a>(attrs: &'a [KeyValue], key: &str) -> MappingResult<Option<&'a Value>> {
    let mut matches = attrs.iter().filter(|a| a.key == key);
    let Some(first) = matches.next() else {
        return Ok(None);
    };
    if matches.next().is_some() {
        return Err(());
    }
    first
        .value
        .as_ref()
        .and_then(|v| v.value.as_ref())
        .map(Some)
        .ok_or(())
}

fn id(attrs: &[KeyValue], key: &str) -> MappingResult<Option<String>> {
    match value(attrs, key)? {
        None => Ok(None),
        Some(Value::StringValue(s)) if valid_identifier(s) => Ok(Some(s.clone())),
        _ => Err(()),
    }
}

fn count(attrs: &[KeyValue], key: &str) -> MappingResult<Option<u64>> {
    match value(attrs, key)? {
        None => Ok(None),
        Some(Value::IntValue(n)) => u64::try_from(*n).map(Some).map_err(|_| ()),
        _ => Err(()),
    }
}

fn hex_id(value: &[u8], length: usize) -> MappingResult<String> {
    if value.len() != length || value.iter().all(|b| *b == 0) {
        return Err(());
    }
    let mut out = String::with_capacity(length * 2);
    for byte in value {
        write!(&mut out, "{byte:02x}").map_err(|_| ())?;
    }
    Ok(out)
}

fn map_span(span: Span, scope: &Scope) -> MappingResult<RuntimeEvidence> {
    let attrs = &span.attributes;
    if id(attrs, "aiseeu.project_id")?.as_ref() != Some(&scope.project)
        || id(attrs, "aiseeu.revision")?.as_ref() != Some(&scope.revision)
    {
        return Err(());
    }
    let trace = hex_id(&span.trace_id, 16)?;
    let span_id = hex_id(&span.span_id, 8)?;
    if span.start_time_unix_nano == 0 || span.end_time_unix_nano < span.start_time_unix_nano {
        return Err(());
    }
    let started_ms = span.start_time_unix_nano / 1_000_000;
    let duration_ms = span.end_time_unix_nano / 1_000_000 - started_ms;

    let status = span.status.as_ref().map(|s| s.code).unwrap_or(0);
    let category = id(attrs, "aiseeu.outcome")?;
    let outcome = match (category.as_deref(), status) {
        (Some("timeout"), 0 | 2) => Outcome::Timeout,
        (Some("error"), 0 | 2) | (None, 2) => Outcome::Error,
        (Some("success"), 0 | 1) | (None, 1) => Outcome::Success,
        (None, 0) => Outcome::Unknown,
        _ => return Err(()),
    };

    let observation = Observation {
        scope: scope.clone(),
        source: "otlp-http".into(),
        event_id: format!("{trace}-{span_id}"),
        operation_id: id(attrs, "aiseeu.operation_id")?.ok_or(())?,
        attempt_id: id(attrs, "aiseeu.attempt_id")?.ok_or(())?,
        retry_of: id(attrs, "aiseeu.retry_of_attempt_id")?,
        started_ms,
        duration_ms,
        outcome,
        callsite: id(attrs, "aiseeu.callsite")?.ok_or(())?,
        // Cost provenance must come from a future pricing adapter, never an
        // arbitrary number in an untrusted span.
        cost: None,
    };
    observation.validate().map_err(|_| ())?;
    Ok(RuntimeEvidence {
        observation,
        provider: id(attrs, "gen_ai.provider.name")?,
        requested_model: id(attrs, "gen_ai.request.model")?,
        input_tokens: count(attrs, "gen_ai.usage.input_tokens")?,
        output_tokens: count(attrs, "gen_ai.usage.output_tokens")?,
        pricing_profile: id(attrs, "aiseeu.pricing_profile")?,
        image_resolution: id(attrs, "aiseeu.usage.image_resolution")?,
        output_images: count(attrs, "aiseeu.usage.output_images")?,
        output_text_tokens: count(attrs, "aiseeu.usage.output_text_tokens")?,
    })
}
