//! SPDX-License-Identifier: Apache-2.0

use super::*;
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

struct TempDb(PathBuf);
impl TempDb {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "aiseeu-sqlite-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn path(&self) -> PathBuf {
        self.0.join("test.sqlite")
    }
}
impl Drop for TempDb {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// Create old/foreign fixture files with the same private mode as production files.
fn fixture_connection(path: &Path) -> Connection {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).unwrap();
    Connection::open(path).unwrap()
}

fn scope() -> Scope {
    Scope {
        project: "pilot".into(),
        revision: "rev-1".into(),
    }
}

fn event(id: &str) -> RuntimeEvidence {
    RuntimeEvidence {
        observation: Observation {
            scope: scope(),
            source: "otlp-http".into(),
            event_id: id.into(),
            attempt_id: id.into(),
            operation_id: "operation".into(),
            retry_of: None,
            started_ms: u64::MAX - 5,
            duration_ms: 5,
            outcome: Outcome::Timeout,
            callsite: "generate".into(),
            cost: None,
        },
        provider: Some("google".into()),
        requested_model: Some("fixture".into()),
        input_tokens: Some(u64::MAX),
        output_tokens: None,
        pricing_profile: None,
        image_resolution: None,
        output_images: None,
        output_text_tokens: None,
    }
}

#[test]
fn survives_reopen_with_exact_unknown_and_full_range_values() {
    let db = TempDb::new();
    let a = event("a");
    let mut b = event("b");
    b.observation.cost = Some(EstimatedCost {
        usd_micros: 0,
        catalog_version: "fixture-v1".into(),
    });
    b.observation.retry_of = Some("a".into());
    b.observation.outcome = Outcome::Success;
    b.output_tokens = Some(0);
    let mut c = event("c");
    c.observation.cost = Some(EstimatedCost {
        usd_micros: u64::MAX,
        catalog_version: "fixture-v1".into(),
    });
    {
        let store = SqliteStore::open(&db.path(), scope(), 3).unwrap();
        assert_eq!(
            store
                .append(vec![c.clone(), b.clone(), a.clone()])
                .unwrap()
                .inserted,
            3
        );
    }
    let store = SqliteStore::open(&db.path(), scope(), 3).unwrap();
    assert_eq!(store.load_runtime(&scope()), Ok(vec![a.clone(), b, c]));
    assert_eq!(store.append(vec![a]).unwrap().duplicates, 1);
    assert_eq!(store.count(), Ok(3));
}

#[test]
fn conflicts_capacity_and_wrong_scope_roll_back_whole_batch() {
    let db = TempDb::new();
    let store = SqliteStore::open(&db.path(), scope(), 2).unwrap();
    store.append(vec![event("a")]).unwrap();
    let mut conflict = event("a");
    conflict.output_tokens = Some(1);
    assert_eq!(
        store.append(vec![event("b"), conflict]),
        Err(IngestError::Conflict)
    );
    let mut collision = event("c");
    collision.observation.attempt_id = "a".into();
    assert_eq!(
        store.append(vec![event("b"), collision]),
        Err(IngestError::Conflict)
    );
    assert_eq!(
        store.append(vec![event("b"), event("c")]),
        Err(IngestError::Capacity)
    );
    let mut foreign = event("c");
    foreign.observation.scope.revision = "rev-2".into();
    assert_eq!(
        store.append(vec![event("b"), foreign]),
        Err(IngestError::Invalid)
    );
    assert_eq!(store.count(), Ok(1));
    assert_eq!(store.append(vec![event("b")]).unwrap().inserted, 1);
    drop(store);
    let store = SqliteStore::open(&db.path(), scope(), 2).unwrap();
    assert_eq!(
        store.load_runtime(&scope()),
        Ok(vec![event("a"), event("b")])
    );
}

#[test]
fn scope_schema_and_capacity_are_enforced_on_reopen() {
    let db = TempDb::new();
    let store = SqliteStore::open(&db.path(), scope(), 2).unwrap();
    store.append(vec![event("a"), event("b")]).unwrap();
    let mut other = scope();
    other.project = "foreign".into();
    assert_eq!(store.load_runtime(&other), Err(IngestError::Invalid));
    drop(store);
    assert!(matches!(
        SqliteStore::open(&db.path(), other, 2),
        Err(IngestError::Invalid)
    ));
    assert!(matches!(
        SqliteStore::open(&db.path(), scope(), 1),
        Err(IngestError::Capacity)
    ));
    let conn = Connection::open(db.path()).unwrap();
    conn.pragma_update(None, "user_version", 99).unwrap();
    drop(conn);
    assert!(matches!(
        SqliteStore::open(&db.path(), scope(), 2),
        Err(IngestError::Invalid)
    ));
}

#[test]
fn foreign_database_is_not_overwritten() {
    let db = TempDb::new();
    let conn = fixture_connection(&db.path());
    conn.execute_batch(
        "CREATE TABLE unrelated (x TEXT); INSERT INTO unrelated VALUES ('preserved');",
    )
    .unwrap();
    drop(conn);
    assert!(matches!(
        SqliteStore::open(&db.path(), scope(), 2),
        Err(IngestError::Invalid)
    ));
    let conn = Connection::open(db.path()).unwrap();
    let value: String = conn
        .query_row("SELECT x FROM unrelated", [], |r| r.get(0))
        .unwrap();
    assert_eq!(value, "preserved");
}

#[test]
fn separate_connections_serialize_and_deduplicate() {
    let db = TempDb::new();
    let a = SqliteStore::open(&db.path(), scope(), 2).unwrap();
    let b = SqliteStore::open(&db.path(), scope(), 2).unwrap();
    let worker = std::thread::spawn(move || a.append(vec![event("a")]).unwrap());
    let second = b.append(vec![event("a")]).unwrap();
    let first = worker.join().unwrap();
    assert_eq!(first.inserted + second.inserted, 1);
    assert_eq!(first.duplicates + second.duplicates, 1);
    assert_eq!(b.count(), Ok(1));
}

#[test]
fn migrate_v1_preserves_old_evidence_and_new_pricing_fields_roundtrip() {
    let db = TempDb::new();
    let conn = fixture_connection(&db.path());
    let old = SCHEMA.replace("    pricing_profile TEXT, image_resolution TEXT, output_images TEXT, output_text_tokens TEXT,\n", "").replace("user_version = 2", "user_version = 1");
    conn.execute_batch(&old).unwrap();
    conn.execute("INSERT INTO scope VALUES (1,'pilot','rev-1')", [])
        .unwrap();
    conn.execute("INSERT INTO attempts VALUES ('legacy','legacy','otlp-http','op',NULL,'10','5','success','generate',NULL,NULL,'google','fixture','20','30')", []).unwrap();
    drop(conn);
    assert!(SqliteStore::open_read_only(&db.path(), scope(), 10).is_err());
    let store = SqliteStore::open(&db.path(), scope(), 10).unwrap();
    let old_row = store.load_runtime(&scope()).unwrap().remove(0);
    assert_eq!(old_row.observation.event_id, "legacy");
    assert_eq!(old_row.input_tokens, Some(20));
    assert_eq!(old_row.pricing_profile, None);
    let mut new = event("new");
    new.pricing_profile = Some("image".into());
    new.image_resolution = Some("2K".into());
    new.output_images = Some(2);
    new.output_text_tokens = Some(0);
    store.append(vec![new.clone()]).unwrap();
    drop(store);
    let reader = SqliteStore::open_read_only(&db.path(), scope(), 10).unwrap();
    assert_eq!(reader.load_runtime(&scope()).unwrap(), vec![old_row, new]);
    assert_eq!(
        reader.append(vec![event("not-written")]),
        Err(IngestError::Unavailable)
    );
}

#[cfg(unix)]
#[test]
fn database_rejects_public_permissions_symlinks_and_hardlinks() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    let db = TempDb::new();
    let path = db.path();
    let store = SqliteStore::open(&path, scope(), 2).unwrap();
    store.append(vec![event("a")]).unwrap();
    drop(store);
    assert_eq!(std::fs::metadata(&path).unwrap().mode() & 0o077, 0);

    let reject = |path: &Path| {
        assert!(matches!(
            SqliteStore::open(path, scope(), 2),
            Err(IngestError::Invalid)
        ));
        assert!(matches!(
            SqliteStore::open_read_only(path, scope(), 2),
            Err(IngestError::Invalid)
        ));
    };
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    reject(&path);
    assert_eq!(std::fs::metadata(&path).unwrap().mode() & 0o777, 0o644);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let alias = db.0.join("alias.sqlite");
    symlink(&path, &alias).unwrap();
    reject(&alias);
    std::fs::remove_file(&alias).unwrap();
    std::fs::hard_link(&path, &alias).unwrap();
    reject(&path);
    reject(&alias);
    std::fs::remove_file(&alias).unwrap();
    let reader = SqliteStore::open_read_only(&path, scope(), 2).unwrap();
    assert_eq!(reader.count(), Ok(1));
}
