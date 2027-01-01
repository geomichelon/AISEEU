//! SPDX-License-Identifier: Apache-2.0
//! Bounded private lifecycle sidecar. The original registration is never rewritten.
use aiseeu_domain::{Scope, valid_identifier};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::Path,
};
const MAX_BYTES: u64 = 1024 * 1024;
const MAX_EVENTS: usize = 256;
pub(super) struct Guard {
    _file: File,
}
fn private(path: &Path) -> Result<(), String> {
    let m = std::fs::symlink_metadata(path).map_err(|_| "lifecycle file unavailable")?;
    if !m.is_file() || m.file_type().is_symlink() {
        return Err("lifecycle file must be regular".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if m.mode() & 0o077 != 0 || m.nlink() != 1 {
            return Err("lifecycle file must be private and unlinked".into());
        }
    }
    Ok(())
}
fn options() -> OpenOptions {
    let mut o = OpenOptions::new();
    o.read(true).write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o
}
fn acquire(root: &Path, wait: bool) -> Result<Guard, String> {
    let path = root.join("connector-lifecycle.lock");
    let f = match options().open(&path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            private(&path)?;
            OpenOptions::new()
                .read(true)
                .write(true)
                .open(&path)
                .map_err(|_| "lifecycle lock unavailable")?
        }
        Err(_) => return Err("lifecycle lock unavailable".into()),
    };
    private(&path)?;
    if wait {
        f.lock().map_err(|_| "connector lock unavailable")?;
    } else {
        f.try_lock()
            .map_err(|_| "connector operation busy; retry explicitly")?;
    }
    Ok(Guard { _file: f })
}
pub(super) fn lock(root: &Path) -> Result<Guard, String> {
    acquire(root, false)
}
fn path(root: &Path, id: &str) -> Result<std::path::PathBuf, String> {
    if !valid_identifier(id) || id.len() > 96 {
        return Err("invalid lifecycle connector ID".into());
    }
    Ok(root.join(format!("lifecycle-{id}.json")))
}
pub(super) fn digest(v: &Value) -> String {
    format!("{:x}", Sha256::digest(v.to_string()))
}
fn initial(scope: &Scope, id: &str, current: &Value) -> Value {
    json!({"schema":"aiseeu.connector-lifecycle.v1","project":scope.project,"revision":scope.revision,"id":id,"generation":0,"enabled":true,"base_digest":digest(current),"configurations":[current],"events":[]})
}
fn load(root: &Path, scope: &Scope, id: &str, current: &Value) -> Result<Value, String> {
    let p = path(root, id)?;
    match std::fs::symlink_metadata(&p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(initial(scope, id, current));
        }
        Err(_) => return Err("lifecycle state unavailable".into()),
        Ok(_) => {}
    }
    private(&p)?;
    let mut b = Vec::new();
    File::open(&p)
        .map_err(|_| "lifecycle state unavailable")?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut b)
        .map_err(|_| "lifecycle read failed")?;
    if b.len() as u64 > MAX_BYTES {
        return Err("lifecycle capacity reached".into());
    }
    let v: Value = serde_json::from_slice(&b).map_err(|_| "invalid lifecycle state")?;
    if v["schema"] != "aiseeu.connector-lifecycle.v1"
        || v["project"] != scope.project
        || v["revision"] != scope.revision
        || v["id"] != id
        || v["base_digest"] != digest(current)
        || v["generation"].as_u64().is_none()
        || v["enabled"].as_bool().is_none()
        || v["configurations"]
            .as_array()
            .is_none_or(|a| a.is_empty() || a.len() > 32)
        || v["events"].as_array().is_none_or(|a| a.len() > MAX_EVENTS)
    {
        return Err("lifecycle scope/configuration mismatch".into());
    }
    if v.as_object().is_none_or(|o| o.len() != 9) {
        return Err("unexpected lifecycle fields".into());
    }
    for cfg in v["configurations"]
        .as_array()
        .ok_or("invalid configurations")?
    {
        super::connector::lifecycle_validate(scope, id, cfg)?;
    }
    for event in v["events"].as_array().ok_or("invalid audit")? {
        if event.as_object().is_none_or(|o| o.len() != 7)
            || !matches!(
                event["action"].as_str(),
                Some("enable" | "disable" | "reconfigure")
            )
            || !matches!(event["role"].as_str(), Some("owner" | "admin"))
            || !matches!(event["outcome"].as_str(), Some("succeeded" | "failed"))
            || !event["actor"]
                .as_str()
                .is_some_and(|a| valid_identifier(a) && a.len() <= 96)
            || event["generation"]
                .as_u64()
                .is_none_or(|g| g > v["generation"].as_u64().unwrap_or(0))
            || event["timestamp"].as_u64().is_none()
            || !event["configuration_digest"]
                .as_str()
                .is_some_and(|d| d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err("invalid lifecycle audit".into());
        }
    }
    Ok(v)
}
fn save(root: &Path, id: &str, v: &Value) -> Result<(), String> {
    let p = path(root, id)?;
    if p.exists() {
        private(&p)?;
    }
    let tmp = root.join(format!(".lifecycle-{id}-pending"));
    let mut f = options()
        .open(&tmp)
        .map_err(|_| "lifecycle staging unavailable; prior state retained")?;
    let result = (|| {
        let b = serde_json::to_vec(v).map_err(|_| "lifecycle encoding failed")?;
        if b.len() as u64 > MAX_BYTES {
            return Err("lifecycle capacity reached".into());
        }
        f.write_all(&b)
            .and_then(|_| f.sync_all())
            .map_err(|_| "lifecycle write failed; prior state retained")?;
        std::fs::rename(&tmp, &p).map_err(|_| "lifecycle commit failed; prior state retained")?;
        File::open(root).and_then(|d| d.sync_all()).map_err(
            |_| "lifecycle committed but directory sync failed; inspect saved state before retry",
        )?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}
pub(super) fn effective(
    root: &Path,
    scope: &Scope,
    id: &str,
    current: &Value,
) -> Result<Value, String> {
    let v = load(root, scope, id, current)?;
    Ok(v["configurations"]
        .as_array()
        .ok_or("invalid configurations")?
        .last()
        .ok_or("missing configuration")?
        .clone())
}
pub(super) fn configured_history(
    root: &Path,
    scope: &Scope,
    id: &str,
    current: &Value,
) -> Result<Vec<Value>, String> {
    let v = load(root, scope, id, current)?;
    Ok(v["configurations"]
        .as_array()
        .ok_or("invalid configurations")?
        .clone())
}
pub(super) fn check(root: &Path, scope: &Scope, id: &str, current: &Value) -> Result<(), String> {
    let v = load(root, scope, id, current)?;
    if v["enabled"] != true {
        return Err("connector disabled; explicit validated enable required".into());
    }
    Ok(())
}
pub(super) fn status(
    root: &Path,
    scope: &Scope,
    id: &str,
    current: &Value,
) -> Result<Value, String> {
    let v = load(root, scope, id, current)?;
    Ok(
        json!({"schema":"aiseeu.connector-lifecycle-status.v1","id":id,"project":scope.project,"revision":scope.revision,"generation":v["generation"],"enabled":v["enabled"],"configuration_revision":v["configurations"].as_array().ok_or("invalid configurations")?.len(),"note":"Local saved state; enabling never starts sync"}),
    )
}
/// Validation callback must validate the exact native configuration/custom manifest without credentials.
#[allow(clippy::too_many_arguments)]
pub(super) fn mutate<F>(
    root: &Path,
    scope: &Scope,
    id: &str,
    current: &Value,
    action: &str,
    actor: &str,
    role: &str,
    apply: bool,
    replacement: Option<&Value>,
    validate: F,
) -> Result<Value, String>
where
    F: Fn(&Value) -> Result<(), String>,
{
    if !matches!(role, "owner" | "admin") {
        return Err("lifecycle permission denied".into());
    }
    if !valid_identifier(actor) || actor.len() > 96 {
        return Err("invalid lifecycle actor".into());
    }
    if !matches!(action, "enable" | "disable" | "reconfigure") {
        return Err("invalid lifecycle action".into());
    }
    let _guard = acquire(root, true)?;
    let mut v = load(root, scope, id, current)?;
    let prior = v["configurations"]
        .as_array()
        .ok_or("invalid configurations")?
        .last()
        .ok_or("missing configuration")?
        .clone();
    let next = if action == "reconfigure" {
        replacement.ok_or("replacement configuration required")?
    } else {
        &prior
    };
    let result = validate(next);
    if !apply {
        result?;
        return Ok(
            json!({"applied":false,"action":action,"note":"Validated dry run; use explicit apply. No sync started."}),
        );
    }
    if v["events"].as_array().ok_or("invalid audit")?.len() >= MAX_EVENTS {
        return Err("lifecycle audit capacity reached; no mutation".into());
    }
    let generation = v["generation"]
        .as_u64()
        .ok_or("invalid generation")?
        .checked_add(1)
        .ok_or("generation exhausted")?;
    let outcome = if result.is_ok() {
        "succeeded"
    } else {
        "failed"
    };
    if result.is_ok() {
        if action == "reconfigure" {
            let configs = v["configurations"]
                .as_array_mut()
                .ok_or("invalid configurations")?;
            if configs.len() >= 32 {
                return Err("configuration history capacity reached".into());
            }
            configs.push(next.clone());
        }
        if action != "reconfigure" {
            v["enabled"] = json!(action != "disable");
        }
        v["generation"] = json!(generation);
    }
    let audit_generation = v["generation"].clone();
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "local clock unavailable")?
        .as_secs();
    v["events"].as_array_mut().ok_or("invalid audit")?.push(json!({"action":action,"actor":actor,"role":role,"outcome":outcome,"timestamp":timestamp,"generation":audit_generation,"configuration_digest":digest(next)}));
    save(root, id, &v)?;
    result?;
    status(root, scope, id, current)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fixture(std::path::PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    fn fixture() -> (Fixture, Scope, Value) {
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!(
            "aiseeu-lifecycle-{}-{n}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&p).unwrap();
        (
            Fixture(p),
            Scope {
                project: "synthetic".into(),
                revision: "fixture1".into(),
            },
            json!({"schema":"aiseeu-connector-v1","source":"datadog","project":"synthetic","revision":"fixture1","region":"us","environment":"old"}),
        )
    }
    fn validate(v: &Value) -> Result<(), String> {
        super::super::connector::lifecycle_validate(
            &Scope {
                project: "synthetic".into(),
                revision: "fixture1".into(),
            },
            "datadog",
            v,
        )
    }
    fn change(
        f: &Fixture,
        s: &Scope,
        c: &Value,
        a: &str,
        r: &str,
        n: Option<&Value>,
    ) -> Result<Value, String> {
        mutate(
            &f.0,
            s,
            "datadog",
            c,
            a,
            "fixture_actor",
            r,
            true,
            n,
            validate,
        )
    }
    #[test]
    fn disable_survives_restart_and_retains_history_and_secret_free_audit() {
        let (f, s, c) = fixture();
        let evidence = f.0.join("saved-evidence");
        std::fs::write(&evidence, b"immutable synthetic history").unwrap();
        assert!(check(&f.0, &s, "datadog", &c).is_ok());
        change(&f, &s, &c, "disable", "admin", None).unwrap();
        assert!(
            check(&f.0, &s, "datadog", &c)
                .unwrap_err()
                .contains("disabled")
        );
        assert_eq!(
            std::fs::read(&evidence).unwrap(),
            b"immutable synthetic history"
        );
        let state = status(&f.0, &s, "datadog", &c).unwrap();
        assert_eq!(
            load(&f.0, &s, "datadog", &c).unwrap()["events"][0]["action"],
            "disable"
        );
        assert_eq!(state["enabled"], false);
        assert!(!state.to_string().contains("scope"));
    }
    #[test]
    fn enable_validates_without_starting_work() {
        let (f, s, c) = fixture();
        change(&f, &s, &c, "disable", "owner", None).unwrap();
        change(&f, &s, &c, "enable", "admin", None).unwrap();
        assert!(check(&f.0, &s, "datadog", &c).is_ok());
        assert_eq!(std::fs::read_dir(&f.0).unwrap().count(), 2);
    }
    #[test]
    fn unauthorized_all_mutations_leave_state_unchanged() {
        let (f, s, c) = fixture();
        for role in ["viewer", "developer", "unknown", ""] {
            for action in ["enable", "disable", "reconfigure"] {
                assert!(change(&f, &s, &c, action, role, Some(&json!({"scope":"new"}))).is_err());
            }
        }
        assert_eq!(std::fs::read_dir(&f.0).unwrap().count(), 0);
    }
    #[test]
    fn invalid_configuration_preserves_state_and_audits_failure_without_payload() {
        let (f, s, c) = fixture();
        change(&f, &s, &c, "disable", "admin", None).unwrap();
        let before = effective(&f.0, &s, "datadog", &c).unwrap();
        assert!(
            change(
                &f,
                &s,
                &c,
                "reconfigure",
                "admin",
                Some(&json!({"token":"never-store-me"}))
            )
            .is_err()
        );
        assert_eq!(effective(&f.0, &s, "datadog", &c).unwrap(), before);
        let st = status(&f.0, &s, "datadog", &c).unwrap();
        assert_eq!(st["enabled"], false);
        assert_eq!(
            load(&f.0, &s, "datadog", &c).unwrap()["events"][1]["outcome"],
            "failed"
        );
        assert!(
            !std::fs::read_to_string(path(&f.0, "datadog").unwrap())
                .unwrap()
                .contains("never-store-me")
        );
    }
    #[test]
    fn scope_changes_keep_old_configuration_and_never_relabel_saved_evidence() {
        let (f, s, c) = fixture();
        let mut next = c.clone();
        next["environment"] = json!("new");
        change(&f, &s, &c, "reconfigure", "admin", Some(&next)).unwrap();
        assert_eq!(
            configured_history(&f.0, &s, "datadog", &c).unwrap(),
            vec![c.clone(), next.clone()]
        );
        assert_eq!(effective(&f.0, &s, "datadog", &c).unwrap(), next);
        assert!(
            effective(
                &f.0,
                &Scope {
                    project: "other".into(),
                    revision: s.revision.clone()
                },
                "datadog",
                &c
            )
            .is_err()
        );
    }
    #[test]
    fn in_flight_sync_is_serialized_and_disable_audited() {
        let (f, s, c) = fixture();
        let g = lock(&f.0).unwrap();
        let root = f.0.clone();
        let scope = s.clone();
        let cfg = c.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let r = mutate(
                &root,
                &scope,
                "datadog",
                &cfg,
                "disable",
                "fixture_actor",
                "admin",
                true,
                None,
                validate,
            );
            tx.send(r).unwrap();
        });
        assert!(
            rx.recv_timeout(std::time::Duration::from_millis(50))
                .is_err()
        );
        assert!(check(&f.0, &s, "datadog", &c).is_ok());
        drop(g);
        rx.recv_timeout(std::time::Duration::from_secs(3))
            .unwrap()
            .unwrap();
        worker.join().unwrap();
        assert_eq!(
            load(&f.0, &s, "datadog", &c).unwrap()["events"][0]["outcome"],
            "succeeded"
        );
    }
    #[test]
    fn write_failure_and_dry_run_leave_state_intact() {
        let (f, s, c) = fixture();
        mutate(
            &f.0,
            &s,
            "datadog",
            &c,
            "disable",
            "fixture_actor",
            "admin",
            false,
            None,
            validate,
        )
        .unwrap();
        assert!(check(&f.0, &s, "datadog", &c).is_ok());
        std::fs::create_dir(f.0.join(".lifecycle-datadog-pending")).unwrap();
        assert!(change(&f, &s, &c, "disable", "admin", None).is_err());
        assert!(check(&f.0, &s, "datadog", &c).is_ok());
    }
    #[test]
    fn reconfigure_keeps_disabled_and_corrupt_audit_never_reaches_public_status() {
        let (f, s, c) = fixture();
        change(&f, &s, &c, "disable", "admin", None).unwrap();
        let mut next = c.clone();
        next["environment"] = json!("another");
        change(&f, &s, &c, "reconfigure", "admin", Some(&next)).unwrap();
        assert_eq!(status(&f.0, &s, "datadog", &c).unwrap()["enabled"], false);
        let p = path(&f.0, "datadog").unwrap();
        let mut v = load(&f.0, &s, "datadog", &c).unwrap();
        v["events"][0]["payload"] = json!("private-fixture-never-export");
        std::fs::write(&p, v.to_string()).unwrap();
        assert!(status(&f.0, &s, "datadog", &c).is_err());
        assert!(check(&f.0, &s, "datadog", &c).is_err());
    }
}
