//! SPDX-License-Identifier: Apache-2.0
//! Opt-in, single-workspace loopback control plane. No arbitrary command execution.
use aiseeu_domain::Scope;
use aiseeu_report::{connector_contract as contract, universal};
use axum::{
    Router,
    body::to_bytes,
    extract::{Request, State},
    http::{Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use std::{fmt::Write as _, path::PathBuf, sync::Arc};
use tokio::sync::Semaphore;

const MAX_BODY: usize = 1024 * 1024;

/// Local, process-selected capability, not an authenticated human identity.
#[derive(Clone, Copy)]
pub(super) enum Role {
    Owner,
    Admin,
    Developer,
    Viewer,
}

impl Role {
    pub(super) fn parse(value: &str) -> Result<Self, String> {
        match value {
            "owner" => Ok(Self::Owner),
            "admin" => Ok(Self::Admin),
            "developer" => Ok(Self::Developer),
            "viewer" => Ok(Self::Viewer),
            _ => Err("role must be owner, admin, developer or viewer".into()),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Admin => "admin",
            Self::Developer => "developer",
            Self::Viewer => "viewer",
        }
    }

    fn allows(self, op: &str) -> bool {
        match op {
            "status" | "models" | "discover" => true,
            "template" | "validate" | "preview" => !matches!(self, Self::Viewer),
            "configure" | "install" | "preflight" | "sync" => {
                matches!(self, Self::Owner | Self::Admin)
            }
            _ => false,
        }
    }

    fn permissions(self) -> Value {
        json!({
            "role": self.name(),
            "can_preview": self.allows("preview"),
            "can_manage": self.allows("configure"),
            "identity_scope": "local_session_capability"
        })
    }
}

#[derive(Clone)]
struct Session {
    host: String,
    token: String,
    root: PathBuf,
    scope: Scope,
    role: Role,
    gate: Arc<Semaphore>,
}

fn reply(status: StatusCode, kind: &str, content: String) -> Response {
    (
        status,
        [
            ("Content-Type", kind),
            ("Cache-Control", "no-store"),
            ("Referrer-Policy", "no-referrer"),
            ("X-Content-Type-Options", "nosniff"),
            ("X-Frame-Options", "DENY"),
            ("Content-Security-Policy", "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; connect-src 'self'; form-action 'none'; base-uri 'none'; frame-ancestors 'none'"),
        ],
        content,
    ).into_response()
}
fn result(status: StatusCode, value: Value) -> Response {
    reply(status, "application/json; charset=utf-8", value.to_string())
}
fn exact(value: &Value, keys: &[&str]) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.len() == keys.len() && keys.iter().all(|k| o.contains_key(*k)))
}

fn operation(session: &Session, v: &Value) -> Result<Value, String> {
    // Reject stale revision, different project or workspace on every operation.
    let (root, scope) = super::onboarding::connector_workspace()?;
    if root != session.root
        || scope.project != session.scope.project
        || scope.revision != session.scope.revision
    {
        return Err("workspace changed; restart dashboard".into());
    }
    let op = v["op"].as_str().ok_or("missing action")?;
    let id = || {
        v["id"]
            .as_str()
            .filter(|s| s.len() <= 48)
            .ok_or("invalid connector ID")
    };
    let approved = || {
        if v["approved"] == true {
            Ok(())
        } else {
            Err("explicit approval required")
        }
    };
    // Check the server-selected role before dispatch; request data cannot elevate it.
    if !session.role.allows(op) {
        return Err("action not permitted for this local session role".into());
    }
    match op {
        "status" if exact(v, &["op"]) => {
            let overview = super::overview::collect(&root, &scope);
            let mut hub = overview.connector_hub();
            if let Some(items) = hub["connectors"].as_array_mut() {
                for item in items {
                    if let Some(id) = item["id"].as_str() {
                        let fields = super::connector::dashboard_schema(id);
                        let config = super::connector::config(&root, &scope, id).ok();
                        let limit = config
                            .as_ref()
                            .and_then(|c| c["maximum_bytes_billed"].as_u64());
                        let manifest = super::connector_builder::installed(&root, &scope, id).ok();
                        let configured = config.is_some() || manifest.is_some();
                        if let Some(name) =
                            manifest.as_ref().and_then(|m| m["credential_env"].as_str())
                        {
                            item["credential"] = json!(name);
                        }
                        item["settings_schema"] = fields.unwrap_or(Value::Null);
                        item["configured"] = json!(configured);
                        item["maximum_bytes_billed"] = json!(limit);
                    }
                }
            }
            Ok(
                json!({"hub":hub,"models":overview.model_registry_page(0,50),"offline":super::examples::is_offline(&root),"permissions":session.role.permissions()}),
            )
        }
        "discover" if exact(v, &["op"]) => {
            let repo = root.parent().ok_or("repository unavailable")?;
            let discovery = super::discovery::inspect(repo)?;
            if discovery.root.as_path() != repo || discovery.revision != scope.revision {
                return Err("workspace changed during discovery; restart dashboard".into());
            }
            Ok(discovery.connector_hints())
        }
        "models" if exact(v, &["op", "offset"]) => {
            let offset = v["offset"]
                .as_u64()
                .filter(|n| *n <= 100000)
                .ok_or("invalid offset")? as usize;
            Ok(super::overview::collect(&root, &scope).model_registry_page(offset, 50))
        }
        "configure" if exact(v, &["op", "id", "settings", "approved"]) => {
            approved()?;
            super::connector::dashboard_configure(&root, &scope, id()?, &v["settings"])?;
            Ok(
                json!({"message":"Configuration saved. No credentials written or provider contacted."}),
            )
        }
        "template" if exact(v, &["op", "id", "driver"]) => {
            contract::template(id()?, v["driver"].as_str().ok_or("invalid driver")?)
                .map_err(str::to_string)
        }
        "validate" if exact(v, &["op", "manifest"]) => {
            contract::validate_manifest(&v["manifest"])?;
            Ok(
                json!({"message":"Manifest structurally valid. This does not validate provider access."}),
            )
        }
        "preview" if exact(v, &["op", "manifest", "sample"]) => {
            contract::validate_manifest(&v["manifest"])?;
            if v["manifest"]["driver"] == "https-json-map" {
                universal::project(&v["manifest"], &v["sample"], &scope)
            } else {
                let source = v["manifest"]["id"].as_str().ok_or("invalid ID")?;
                contract::validate_snapshot(&v["sample"], source, &scope)?;
                Ok(v["sample"].clone())
            }
            .map_err(str::to_string)
        }
        "install" if exact(v, &["op", "manifest", "approved"]) => {
            approved()?;
            super::connector_builder::install(&root, &scope, &v["manifest"], true)?;
            Ok(json!({"message":"Connector installed locally. No provider contacted."}))
        }
        "preflight" if exact(v, &["op", "id", "approved"]) => {
            approved()?;
            super::connector::dashboard_preflight(&root, &scope, id()?)?;
            Ok(
                json!({"message":"Local configuration and credentials checked. Provider access is not verified until sync."}),
            )
        }
        "sync" if exact(v, &["op", "id", "approved"]) => {
            approved()?;
            if super::examples::is_offline(&root) {
                return Err("Synthetic example: provider sync disabled".into());
            }
            // Never run a billed Google query from the browser in this increment.
            if id()? == "google" {
                return Err(
                    "Google billing query requires terminal authorization; use aiseeu sync google"
                        .into(),
                );
            }
            super::connector::dashboard_preflight(&root, &scope, id()?)?;
            super::connector::sync(&root,&scope,id()?,1).map_err(|_| "Provider sync failed; check scopes, credential permissions and provider availability.")?;
            Ok(
                json!({"message":"Sync completed. Review saved evidence; an empty response is not proof of zero usage."}),
            )
        }
        _ => Err("unsupported action or unexpected fields".into()),
    }
}

async fn handle(State(session): State<Session>, request: Request) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok());
    if host != Some(session.host.as_str()) {
        return result(StatusCode::FORBIDDEN, json!({"error":"invalid host"}));
    }
    let origin = format!("http://{}", session.host);
    let supplied_origin = request.headers().get(header::ORIGIN);
    if supplied_origin.is_some_and(|h| h.to_str().ok() != Some(origin.as_str())) {
        return result(StatusCode::FORBIDDEN, json!({"error":"invalid origin"}));
    }
    let path = request.uri().path();
    if request.method() == Method::GET && request.uri().query().is_none() {
        match path {
            "/" => {
                return reply(
                    StatusCode::OK,
                    "text/html; charset=utf-8",
                    include_str!("dashboard_live.html").into(),
                );
            }
            "/app.js" => {
                return reply(
                    StatusCode::OK,
                    "text/javascript; charset=utf-8",
                    include_str!("dashboard_live.js").into(),
                );
            }
            _ => {}
        }
    }
    if request.method() != Method::POST || path != "/api" || request.uri().query().is_some() {
        return result(StatusCode::NOT_FOUND, json!({"error":"unknown route"}));
    }
    if supplied_origin.and_then(|h| h.to_str().ok()) != Some(origin.as_str())
        || request
            .headers()
            .get("x-aiseeu-session")
            .and_then(|h| h.to_str().ok())
            != Some(session.token.as_str())
        || request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|h| h.to_str().ok())
            != Some("application/json")
    {
        return result(
            StatusCode::FORBIDDEN,
            json!({"error":"authorization required"}),
        );
    }
    let Ok(permit) = session.gate.clone().try_acquire_owned() else {
        return result(
            StatusCode::CONFLICT,
            json!({"error":"another operation is running"}),
        );
    };
    let body = match tokio::time::timeout(
        std::time::Duration::from_secs(5),
        to_bytes(request.into_body(), MAX_BODY),
    )
    .await
    {
        Ok(Ok(bytes)) => bytes,
        _ => {
            return result(
                StatusCode::PAYLOAD_TOO_LARGE,
                json!({"error":"request body rejected"}),
            );
        }
    };
    let Ok(value) = serde_json::from_slice::<Value>(&body) else {
        return result(StatusCode::BAD_REQUEST, json!({"error":"invalid JSON"}));
    };
    if value["op"]
        .as_str()
        .is_some_and(|op| !session.role.allows(op))
    {
        return result(
            StatusCode::FORBIDDEN,
            json!({"error":"action not permitted for this local session role"}),
        );
    }
    match tokio::task::spawn_blocking(move || {
        let _permit = permit;
        operation(&session, &value)
    })
    .await
    {
        Ok(Ok(value)) => result(StatusCode::OK, value),
        Ok(Err(error)) => result(StatusCode::BAD_REQUEST, json!({"error":error})),
        Err(_) => result(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({"error":"operation failed"}),
        ),
    }
}

pub(super) fn serve(role: Role) -> Result<(), String> {
    let (root, scope) = super::onboarding::connector_workspace()?;
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| "session randomness unavailable")?;
    let mut token = String::with_capacity(64);
    for byte in bytes {
        write!(token, "{byte:02x}").map_err(|_| "session token failed")?;
    }
    tokio::runtime::Runtime::new().map_err(|_| "local runtime unavailable")?.block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.map_err(|_| "loopback bind failed")?;
        let host = listener.local_addr().map_err(|_| "local address unavailable")?.to_string();
        let session = Session {host:host.clone(),token:token.clone(),root,scope,role,gate:Arc::new(Semaphore::new(1))};
        println!("Open private dashboard: http://{host}/#{token}");
        println!("Keep this terminal open. Ctrl+C stops the dashboard. Treat the URL as a local session secret.");
        axum::serve(listener,Router::new().fallback(handle).with_state(session))
            .with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; })
            .await.map_err(|_| "local server failed".into())
    })
}
