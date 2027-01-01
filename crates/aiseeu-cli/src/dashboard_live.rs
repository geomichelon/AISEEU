//! SPDX-License-Identifier: Apache-2.0
//! Opt-in, single-workspace loopback control plane. No arbitrary command execution.
use aiseeu_domain::Scope;
use aiseeu_infrastructure::team::{AuditEntry, TeamStore, valid_member_id};
use aiseeu_report::{connector_contract as contract, universal};
use axum::{
    Router,
    body::to_bytes,
    extract::{Request, State},
    http::{Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fmt::Write as _,
    path::PathBuf,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::Semaphore;

const MAX_BODY: usize = 1024 * 1024;
const MEMBER_TTL_SECONDS: i64 = 24 * 60 * 60;

fn now() -> Result<i64, String> {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "local clock unavailable")?
        .as_secs();
    i64::try_from(seconds).map_err(|_| "local clock unavailable".into())
}

fn new_token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| "session randomness unavailable")?;
    let mut token = String::with_capacity(64);
    for byte in bytes {
        write!(token, "{byte:02x}").map_err(|_| "session token failed")?;
    }
    Ok(token)
}

fn token_digest(token: &str) -> Option<String> {
    if token.len() != 64
        || !token
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return None;
    }
    Some(format!("{:x}", Sha256::digest(token.as_bytes())))
}

fn digest_equal(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |diff, (x, y)| diff | (x ^ y))
            == 0
}

fn team_enabled(root: &std::path::Path) -> Result<bool, String> {
    match std::fs::symlink_metadata(root.join("team.sqlite")) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err("team workspace state unavailable".into()),
    }
}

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
            "status" | "models" | "discover" | "lifecycle_status" | "lifecycle_history" => true,
            "template" | "validate" | "preview" | "intelligence" => !matches!(self, Self::Viewer),
            "configure"
            | "install"
            | "preflight"
            | "sync"
            | "team_list"
            | "team_audit"
            | "lifecycle_enable"
            | "lifecycle_disable"
            | "lifecycle_reconfigure" => {
                matches!(self, Self::Owner | Self::Admin)
            }
            "team_create" | "team_rotate" | "team_set_role" | "team_revoke" => {
                matches!(self, Self::Owner)
            }
            _ => false,
        }
    }

    fn permissions(self) -> Value {
        json!({
            "role": self.name(),
            "can_preview": self.allows("preview"),
            "can_intelligence": self.allows("intelligence"),
            "can_manage": self.allows("configure"),
            "identity_scope": "local_session_capability"
        })
    }
}

#[derive(Clone)]
struct Session {
    host: String,
    owner_digest: String,
    root: PathBuf,
    scope: Scope,
    role: Role,
    team: Option<Arc<TeamStore>>,
    gate: Arc<Semaphore>,
}

struct Principal {
    id: String,
    role: Role,
}

impl Session {
    fn authenticate(&self, digest: &str) -> Result<Option<Principal>, String> {
        if digest_equal(digest, &self.owner_digest) {
            return Ok(Some(Principal {
                id: "local-owner".into(),
                role: self.role,
            }));
        }
        if let Some(team) = &self.team
            && let Some(member) = team.authenticate(digest, now()?)?
        {
            return Ok(Some(Principal {
                id: member.id,
                role: Role::parse(&member.role)?,
            }));
        }
        Ok(None)
    }

    fn permissions(&self, principal: &Principal) -> Value {
        let mut permissions = principal.role.permissions();
        if self.team.is_some() {
            permissions["identity_scope"] = json!("local_project_member");
            permissions["member_id"] = json!(principal.id);
            permissions["can_list_members"] = json!(principal.role.allows("team_list"));
            permissions["can_manage_members"] = json!(principal.role.allows("team_create"));
            permissions["can_view_audit"] = json!(principal.role.allows("team_audit"));
        }
        permissions
    }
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

fn operation(session: &Session, principal: &Principal, v: &Value) -> Result<Value, String> {
    // Reject stale revision, different project or workspace on every operation.
    let (root, scope) = super::onboarding::connector_workspace()?;
    if root != session.root
        || scope.project != session.scope.project
        || scope.revision != session.scope.revision
    {
        return Err("workspace changed; restart dashboard".into());
    }
    if session.team.is_none() && team_enabled(&root)? {
        return Err("team workspace requires dashboard --live --team".into());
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
    if !principal.role.allows(op) {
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
                        let lifecycle = configured.then(|| {
                            super::connector::lifecycle(
                                &root,
                                &scope,
                                id,
                                "status",
                                &principal.id,
                                principal.role.name(),
                                false,
                                None,
                            )
                            .unwrap_or_else(|_| json!({"enabled":false,"unavailable":true}))
                        });

                        if let Some(name) =
                            manifest.as_ref().and_then(|m| m["credential_env"].as_str())
                        {
                            item["credential"] = json!(name);
                        }
                        item["settings_schema"] = fields.unwrap_or(Value::Null);
                        item["configured"] = json!(configured);
                        if let Some(lifecycle) = lifecycle {
                            item["lifecycle"] = lifecycle;
                        }

                        item["maximum_bytes_billed"] = json!(limit);
                    }
                }
            }
            Ok(
                json!({"hub":hub,"models":overview.model_registry_page(0,50),"offline":super::examples::is_offline(&root),"permissions":session.permissions(principal)}),
            )
        }
        "team_list" if exact(v, &["op"]) => {
            let team = session.team.as_ref().ok_or("team mode required")?;
            let timestamp = now()?;
            let members: Vec<_> = team
                .list()?
                .into_iter()
                .map(|member| {
                    json!({
                        "id":member.id, "role":member.role, "active":member.active,
                        "expires_at":member.expires_at, "expired":member.expires_at <= timestamp
                    })
                })
                .collect();
            Ok(json!({"members":members}))
        }
        "team_create" | "team_rotate"
            if exact(
                v,
                if op == "team_create" {
                    &["op", "id", "role", "approved"][..]
                } else {
                    &["op", "id", "approved"][..]
                },
            ) =>
        {
            approved()?;
            let team = session.team.as_ref().ok_or("team mode required")?;
            let member_id = id()?;
            if !valid_member_id(member_id) {
                return Err("invalid member ID".into());
            }
            let token = new_token()?;
            let digest = token_digest(&token).ok_or("token generation failed")?;
            let expires = now()?
                .checked_add(MEMBER_TTL_SECONDS)
                .ok_or("clock unavailable")?;
            if op == "team_create" {
                let role = v["role"].as_str().ok_or("member role required")?;
                team.create(member_id, role, &digest, expires)?;
            } else {
                team.rotate(member_id, &digest, expires)?;
            }
            // Returned only once to the authorized owner, never persisted plaintext.
            Ok(json!({"member_id":member_id, "expires_at":expires,
                "session_url":format!("http://{}/#{token}",session.host)}))
        }
        "team_set_role" if exact(v, &["op", "id", "role", "approved"]) => {
            approved()?;
            let team = session.team.as_ref().ok_or("team mode required")?;
            team.set_role(id()?, v["role"].as_str().ok_or("member role required")?)?;
            Ok(json!({"message":"Member role updated."}))
        }
        "team_revoke" if exact(v, &["op", "id", "approved"]) => {
            approved()?;
            let team = session.team.as_ref().ok_or("team mode required")?;
            team.revoke(id()?)?;
            Ok(json!({"message":"Member credential revoked."}))
        }
        "team_audit" if exact(v, &["op", "before"]) => {
            let team = session.team.as_ref().ok_or("team mode required")?;
            let before = if v["before"].is_null() {
                i64::MAX
            } else {
                v["before"]
                    .as_i64()
                    .filter(|n| *n > 0)
                    .ok_or("invalid audit cursor")?
            };
            let rows: Vec<_> = team.audit_page(before)?.into_iter().map(|entry| json!({
                "seq":entry.seq, "timestamp":entry.timestamp, "revision":entry.revision,
                "actor":entry.actor, "role":entry.role, "action":entry.action,
                "target":entry.target,"correlation":entry.correlation,"outcome":entry.outcome
            })).collect();
            let next = if rows.len() == 100 {
                rows.last().and_then(|r| r["seq"].as_i64())
            } else {
                None
            };
            Ok(json!({"entries":rows,"next_before":next}))
        }
        "discover" if exact(v, &["op"]) => {
            let repo = root.parent().ok_or("repository unavailable")?;
            let discovery = super::discovery::inspect(repo)?;
            if discovery.root.as_path() != repo || discovery.revision != scope.revision {
                return Err("workspace changed during discovery; restart dashboard".into());
            }
            let mut hints = discovery.connector_hints();
            if !principal.role.allows("intelligence")
                && let Some(models) = hints["model_discovery"].as_object_mut()
            {
                models.remove("configuration");
            }
            Ok(hints)
        }
        "intelligence" if exact(v, &["op", "view", "offset"]) => {
            let view = v["view"].as_str().ok_or("invalid intelligence view")?;
            let offset = v["offset"]
                .as_u64()
                .filter(|n| *n <= 2048)
                .ok_or("invalid offset")? as usize;
            let snapshot = super::intelligence::load(&root, &scope);
            aiseeu_report::intelligence::Snapshot::page(snapshot.as_ref(), &scope, view, offset, 20)
                .map_err(str::to_string)
        }
        "models" if exact(v, &["op", "offset"]) => {
            let offset = v["offset"]
                .as_u64()
                .filter(|n| *n <= 100000)
                .ok_or("invalid offset")? as usize;
            Ok(super::overview::collect(&root, &scope).model_registry_page(offset, 50))
        }
        "lifecycle_status" | "lifecycle_history" if exact(v, &["op", "id"]) => {
            let action = if op == "lifecycle_status" {
                "status"
            } else {
                "history"
            };
            super::connector::lifecycle(
                &root,
                &scope,
                id()?,
                action,
                &principal.id,
                principal.role.name(),
                false,
                None,
            )
        }
        "lifecycle_enable" | "lifecycle_disable" if exact(v, &["op", "id", "approved"]) => {
            approved()?;
            let action = if op == "lifecycle_enable" {
                "enable"
            } else {
                "disable"
            };
            super::connector::lifecycle(
                &root,
                &scope,
                id()?,
                action,
                &principal.id,
                principal.role.name(),
                true,
                None,
            )
        }
        "lifecycle_reconfigure" if exact(v, &["op", "id", "replacement", "approved"]) => {
            approved()?;
            super::connector::lifecycle(
                &root,
                &scope,
                id()?,
                "reconfigure",
                &principal.id,
                principal.role.name(),
                true,
                Some(&v["replacement"]),
            )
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

fn audit_action(op: &str) -> &'static str {
    match op {
        "status" => "status",
        "models" => "models",
        "intelligence" => "intelligence",
        "discover" => "discover",
        "configure" => "configure",
        "template" => "template",
        "validate" => "validate",
        "preview" => "preview",
        "install" => "install",
        "preflight" => "preflight",
        "sync" => "sync",
        "lifecycle_status" => "lifecycle_status",
        "lifecycle_history" => "lifecycle_history",
        "lifecycle_enable" => "lifecycle_enable",
        "lifecycle_disable" => "lifecycle_disable",
        "lifecycle_reconfigure" => "lifecycle_reconfigure",
        "team_list" => "team_list",
        "team_audit" => "team_audit",
        "team_create" => "team_create",
        "team_rotate" => "team_rotate",
        "team_set_role" => "team_set_role",
        "team_revoke" => "team_revoke",
        _ => "unknown",
    }
}

fn dispatch(session: &Session, digest: &str, value: &Value) -> (StatusCode, Value) {
    let principal = match session.authenticate(digest) {
        Ok(Some(principal)) => principal,
        Ok(None) => {
            return (
                StatusCode::FORBIDDEN,
                json!({"error":"authorization required"}),
            );
        }
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({"error":"authorization unavailable"}),
            );
        }
    };
    let op = value["op"].as_str().unwrap_or("");
    // Store only recognized action labels and validated membership identifiers.
    let target = if matches!(
        op,
        "team_create" | "team_rotate" | "team_set_role" | "team_revoke"
    ) {
        value["id"]
            .as_str()
            .filter(|id| valid_member_id(id))
            .map(str::to_owned)
    } else {
        None
    };
    let target = if matches!(
        op,
        "lifecycle_status"
            | "lifecycle_history"
            | "lifecycle_enable"
            | "lifecycle_disable"
            | "lifecycle_reconfigure"
    ) {
        value["id"]
            .as_str()
            .filter(|id| super::connector::dashboard_schema(id).is_some() || contract::valid_id(id))
            .map(str::to_owned)
    } else {
        target
    };
    let mut audit = AuditEntry {
        seq: 0,
        timestamp: 0,
        revision: session.scope.revision.clone(),
        actor: principal.id.clone(),
        role: principal.role.name().into(),
        action: audit_action(op).into(),
        target,
        correlation: None,
        outcome: "started".into(),
    };
    if let Some(team) = &session.team {
        let start = now().and_then(|timestamp| {
            audit.timestamp = timestamp;
            team.audit(&audit)
        });
        match start {
            Ok(seq) => audit.correlation = Some(seq),
            Err(_) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    json!({"error":"audit unavailable; action not dispatched"}),
                );
            }
        }
    }
    let (status, response, outcome) = if !principal.role.allows(op) {
        (
            StatusCode::FORBIDDEN,
            json!({"error":"action not permitted for this local session role"}),
            "denied",
        )
    } else {
        match operation(session, &principal, value) {
            Ok(response) => (StatusCode::OK, response, "succeeded"),
            Err(error) => (StatusCode::BAD_REQUEST, json!({"error":error}), "failed"),
        }
    };
    if let Some(team) = &session.team {
        audit.outcome = outcome.into();
        if now()
            .and_then(|timestamp| {
                audit.timestamp = timestamp;
                team.audit(&audit)
            })
            .is_err()
        {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                json!({"error":"audit outcome unavailable; review saved state before retrying"}),
            );
        }
    }
    (status, response)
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
            .get(header::CONTENT_TYPE)
            .and_then(|h| h.to_str().ok())
            != Some("application/json")
    {
        return result(
            StatusCode::FORBIDDEN,
            json!({"error":"authorization required"}),
        );
    }
    let Some(digest) = request
        .headers()
        .get("x-aiseeu-session")
        .and_then(|header| header.to_str().ok())
        .and_then(token_digest)
    else {
        return result(
            StatusCode::FORBIDDEN,
            json!({"error":"authorization required"}),
        );
    };
    // Preserve the old single-session rejection before allocating a body.
    if session.team.is_none() && !digest_equal(&digest, &session.owner_digest) {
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
    match tokio::task::spawn_blocking(move || {
        let _permit = permit;
        dispatch(&session, &digest, &value)
    })
    .await
    {
        Ok((status, value)) => result(status, value),
        Err(_) => result(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({"error":"operation failed"}),
        ),
    }
}

pub(super) fn serve(role: Role, team_mode: bool) -> Result<(), String> {
    let (root, scope) = super::onboarding::connector_workspace()?;
    if !team_mode && team_enabled(&root)? {
        return Err("team workspace requires dashboard --live --team".into());
    }
    let team = if team_mode {
        Some(Arc::new(TeamStore::open(&root, &scope.project)?))
    } else {
        None
    };
    let token = new_token()?;
    let owner_digest = token_digest(&token).ok_or("session token failed")?;
    tokio::runtime::Runtime::new().map_err(|_| "local runtime unavailable")?.block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.map_err(|_| "loopback bind failed")?;
        let host = listener.local_addr().map_err(|_| "local address unavailable")?.to_string();
        let session = Session {host:host.clone(),owner_digest,root,scope,role,team,gate:Arc::new(Semaphore::new(1))};
        println!("Open private dashboard: http://{host}/#{token}");
        println!("Keep this terminal open. Ctrl+C stops the dashboard. Treat the URL as a local session secret.");
        axum::serve(listener,Router::new().fallback(handle).with_state(session))
            .with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; })
            .await.map_err(|_| "local server failed".into())
    })
}
