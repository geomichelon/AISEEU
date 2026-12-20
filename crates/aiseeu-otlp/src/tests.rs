//! SPDX-License-Identifier: Apache-2.0

use super::*;
use aiseeu_domain::Outcome;
use aiseeu_infrastructure::memory::MemorySink;
use axum::body::{Body, to_bytes};
use opentelemetry_proto::tonic::{
    common::v1::{AnyValue, KeyValue, any_value::Value},
    trace::v1::{ResourceSpans, ScopeSpans, Span, Status},
};
use tower::ServiceExt;

fn scope() -> Scope {
    Scope {
        project: "pilot".into(),
        revision: "rev-1".into(),
    }
}

fn attr(key: &str, value: Value) -> KeyValue {
    KeyValue {
        key: key.into(),
        value: Some(AnyValue { value: Some(value) }),
        ..Default::default()
    }
}

fn string(key: &str, s: &str) -> KeyValue {
    attr(key, Value::StringValue(s.into()))
}

fn span(n: u8) -> Span {
    Span {
        trace_id: vec![1; 16],
        span_id: vec![n; 8],
        start_time_unix_nano: u64::from(n) * 100_000_000,
        end_time_unix_nano: u64::from(n) * 100_000_000 + 20_000_000,
        attributes: vec![
            string("aiseeu.project_id", "pilot"),
            string("aiseeu.revision", "rev-1"),
            string("aiseeu.operation_id", "op-1"),
            string("aiseeu.attempt_id", &format!("attempt-{n}")),
            string("aiseeu.callsite", "generate"),
            string("gen_ai.provider.name", "google"),
            string("gen_ai.request.model", "gemini-fixture"),
            attr("gen_ai.usage.input_tokens", Value::IntValue(11)),
            string("gen_ai.input.messages", "DO_NOT_RETAIN_PROMPT"),
        ],
        name: "DO_NOT_RETAIN_NAME".into(),
        status: Some(Status {
            code: 0,
            message: "DO_NOT_RETAIN_STATUS".into(),
        }),
        ..Default::default()
    }
}

fn export(spans: Vec<Span>) -> ExportTraceServiceRequest {
    ExportTraceServiceRequest {
        resource_spans: vec![ResourceSpans {
            scope_spans: vec![ScopeSpans {
                spans,
                ..Default::default()
            }],
            ..Default::default()
        }],
    }
}

fn setup(capacity: usize) -> (Router, Arc<MemorySink>) {
    let sink = Arc::new(MemorySink::new(scope(), capacity).unwrap());
    (router(scope(), sink.clone()).unwrap(), sink)
}

async fn send(app: &Router, body: Vec<u8>, content_type: &str) -> Response {
    app.clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/v1/traces")
                .header(header::CONTENT_TYPE, content_type)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap()
}

#[test]
fn mapper_retains_only_explicit_attempt_metadata_and_unknown_cost() {
    let batch = normalize::map_export(export(vec![span(1)]), &scope()).unwrap();
    let event = &batch.events[0];
    assert_eq!(batch.rejected, 0);
    assert_eq!(event.observation.outcome, Outcome::Unknown);
    assert_eq!(event.observation.duration_ms, 20);
    assert_eq!(event.observation.cost, None);
    assert_eq!(event.input_tokens, Some(11));
    assert_eq!(event.output_tokens, None);
    assert!(!format!("{event:?}").contains("DO_NOT_RETAIN"));
}

#[test]
fn timeout_retry_is_explicit_not_inferred_from_text() {
    let mut first = span(1);
    first.attributes.push(string("aiseeu.outcome", "timeout"));
    first.status.as_mut().unwrap().code = 2;
    let mut second = span(2);
    second
        .attributes
        .push(string("aiseeu.retry_of_attempt_id", "attempt-1"));
    second.status.as_mut().unwrap().code = 1;
    let batch = normalize::map_export(export(vec![first, second]), &scope()).unwrap();
    assert_eq!(batch.events[0].observation.outcome, Outcome::Timeout);
    assert_eq!(batch.events[1].observation.outcome, Outcome::Success);
    assert_eq!(
        batch.events[1].observation.retry_of.as_deref(),
        Some("attempt-1")
    );
}

#[test]
fn ambiguous_wrong_scope_or_invalid_id_is_rejected() {
    let mut duplicate = span(1);
    duplicate
        .attributes
        .push(string("aiseeu.project_id", "pilot"));
    let mut foreign = span(2);
    foreign.attributes[0] = string("aiseeu.project_id", "foreign");
    let mut bad_id = span(3);
    bad_id.trace_id = vec![0; 16];
    let batch = normalize::map_export(export(vec![duplicate, foreign, bad_id]), &scope()).unwrap();
    assert_eq!(batch.rejected, 3);
    assert!(batch.events.is_empty());
}

#[tokio::test]
async fn protobuf_ingest_is_idempotent_and_partial_rejections_are_explicit() {
    let (app, sink) = setup(10);
    let mut foreign = span(2);
    foreign.attributes[1] = string("aiseeu.revision", "other");
    let bytes = export(vec![span(1), foreign]).encode_to_vec();
    for _ in 0..2 {
        let response = send(&app, bytes.clone(), "application/x-protobuf").await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "application/x-protobuf"
        );
        let bytes = to_bytes(response.into_body(), MAX_BODY_BYTES)
            .await
            .unwrap();
        let result = ExportTraceServiceResponse::decode(bytes).unwrap();
        assert_eq!(result.partial_success.unwrap().rejected_spans, 1);
    }
    assert_eq!(sink.count(), Ok(1));
}

#[tokio::test]
async fn invalid_oversized_unsupported_and_full_store_are_not_acknowledged() {
    let (app, sink) = setup(1);
    for (body, content_type, expected) in [
        (
            vec![0xff],
            "application/x-protobuf",
            StatusCode::BAD_REQUEST,
        ),
        (
            vec![0; MAX_BODY_BYTES + 1],
            "application/x-protobuf",
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
        (
            vec![],
            "application/json",
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
        ),
    ] {
        assert_eq!(send(&app, body, content_type).await.status(), expected);
    }
    let first = export(vec![span(1)]).encode_to_vec();
    assert_eq!(
        send(&app, first, "application/x-protobuf").await.status(),
        StatusCode::OK
    );
    let second = export(vec![span(2)]).encode_to_vec();
    assert_eq!(
        send(&app, second, "application/x-protobuf").await.status(),
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(sink.count(), Ok(1));
}

#[tokio::test]
async fn span_batch_limit_rejects_whole_request() {
    let (app, sink) = setup(10);
    let bytes = export(vec![span(1); MAX_SPANS + 1]).encode_to_vec();
    assert!(bytes.len() < MAX_BODY_BYTES);
    assert_eq!(
        send(&app, bytes, "application/x-protobuf").await.status(),
        StatusCode::BAD_REQUEST
    );
    assert_eq!(sink.count(), Ok(0));
}

#[test]
fn public_bind_is_rejected_before_starting_runtime() {
    let sink = Arc::new(MemorySink::new(scope(), 1).unwrap());
    assert!(serve("0.0.0.0:4318".parse().unwrap(), scope(), sink).is_err());
}
