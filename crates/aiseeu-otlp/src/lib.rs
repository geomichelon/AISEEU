//! SPDX-License-Identifier: Apache-2.0
//! Experimental OTLP/HTTP binary trace decoder and bounded loopback receiver.

mod normalize;

use aiseeu_application::{IngestError, RuntimeSink};
use aiseeu_domain::Scope;
use axum::{
    Router,
    body::to_bytes,
    extract::{Request, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use opentelemetry_proto::tonic::collector::trace::v1::{
    ExportTracePartialSuccess, ExportTraceServiceRequest, ExportTraceServiceResponse,
};
use prost::Message;
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::sync::Semaphore;

pub const MAX_BODY_BYTES: usize = 1024 * 1024;
pub const MAX_SPANS: usize = 1024;
const MAX_IN_FLIGHT: usize = 4;

#[derive(Clone)]
struct ReceiverState {
    scope: Scope,
    sink: Arc<dyn RuntimeSink>,
    permits: Arc<Semaphore>,
}

#[derive(Clone, PartialEq, Message)]
struct RpcStatus {
    #[prost(int32, tag = "1")]
    code: i32,
    #[prost(string, tag = "2")]
    message: String,
}

fn proto(status: StatusCode, message: impl Message) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "application/x-protobuf")],
        message.encode_to_vec(),
    )
        .into_response()
}

fn failure(status: StatusCode, code: i32, message: &str) -> Response {
    proto(
        status,
        RpcStatus {
            code,
            message: message.into(),
        },
    )
}

async fn traces(State(state): State<ReceiverState>, request: Request) -> Response {
    let Ok(_permit) = state.permits.try_acquire() else {
        return failure(StatusCode::TOO_MANY_REQUESTS, 8, "receiver busy");
    };
    let headers = request.headers();
    let binary = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("application/x-protobuf"));
    let identity_encoding = headers
        .get(header::CONTENT_ENCODING)
        .is_none_or(|v| v.as_bytes().eq_ignore_ascii_case(b"identity"));
    if !binary || !identity_encoding {
        return failure(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            3,
            "only uncompressed OTLP protobuf is supported in this alpha",
        );
    }
    let bytes = match tokio::time::timeout(
        Duration::from_secs(5),
        to_bytes(request.into_body(), MAX_BODY_BYTES),
    )
    .await
    {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(_)) => {
            return failure(
                StatusCode::PAYLOAD_TOO_LARGE,
                8,
                "body rejected or oversized",
            );
        }
        Err(_) => {
            return failure(StatusCode::SERVICE_UNAVAILABLE, 14, "body read timeout");
        }
    };
    let Ok(export) = ExportTraceServiceRequest::decode(bytes) else {
        return failure(StatusCode::BAD_REQUEST, 3, "invalid trace protobuf");
    };
    let Ok(batch) = normalize::map_export(export, &state.scope) else {
        return failure(
            StatusCode::BAD_REQUEST,
            3,
            "span batch exceeds receiver limit",
        );
    };
    let rejected = batch.rejected;
    match state.sink.append(batch.events) {
        Ok(_) => proto(
            StatusCode::OK,
            ExportTraceServiceResponse {
                partial_success: (rejected > 0).then(|| ExportTracePartialSuccess {
                    rejected_spans: rejected as i64,
                    error_message: "spans missing supported attempt metadata or invalid scope"
                        .into(),
                }),
            },
        ),
        Err(IngestError::Capacity) => {
            failure(StatusCode::SERVICE_UNAVAILABLE, 14, "volatile store full")
        }
        Err(IngestError::Unavailable) => {
            failure(StatusCode::SERVICE_UNAVAILABLE, 14, "store unavailable")
        }
        Err(IngestError::Invalid | IngestError::Conflict) => failure(
            StatusCode::BAD_REQUEST,
            3,
            "invalid or conflicting attempt identity",
        ),
    }
}

async fn health(State(state): State<ReceiverState>) -> Response {
    match state.sink.count() {
        Ok(n) => format!("mode=volatile\nunique_attempts={n}\n").into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

pub fn router(scope: Scope, sink: Arc<dyn RuntimeSink>) -> Result<Router, &'static str> {
    scope.validate().map_err(|_| "invalid scope")?;
    Ok(Router::new()
        .route("/v1/traces", post(traces))
        .route("/health", get(health))
        .with_state(ReceiverState {
            scope,
            sink,
            permits: Arc::new(Semaphore::new(MAX_IN_FLIGHT)),
        }))
}

/// Run until Ctrl-C. The alpha deliberately has no authentication/TLS and must
/// never bind to a non-loopback interface. Accepted data remains in RAM only.
pub fn serve(addr: SocketAddr, scope: Scope, sink: Arc<dyn RuntimeSink>) -> Result<(), String> {
    if !addr.ip().is_loopback() {
        return Err("receiver must bind to loopback".into());
    }
    let app = router(scope, sink).map_err(str::to_owned)?;
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?
        .block_on(async {
            let listener = tokio::net::TcpListener::bind(addr)
                .await
                .map_err(|e| e.to_string())?;
            let bound = listener.local_addr().map_err(|e| e.to_string())?;
            println!(
                "Experimental OTLP receiver on http://{bound}/v1/traces (volatile; loopback only)"
            );
            axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    let _ = tokio::signal::ctrl_c().await;
                })
                .await
                .map_err(|e| e.to_string())
        })
}

#[cfg(test)]
mod tests;
