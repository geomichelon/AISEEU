//! SPDX-License-Identifier: Apache-2.0
//! Single-scope durable evidence adapter; never stores transport payloads.

use aiseeu_application::{AppendSummary, IngestError, RuntimeSink, RuntimeSource};
use aiseeu_domain::{EstimatedCost, Observation, Outcome, RuntimeEvidence, Scope};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};
use std::{fs::OpenOptions, path::Path, sync::Mutex, time::Duration};

const SCHEMA: &str = "
CREATE TABLE scope (
    singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
    project TEXT NOT NULL, revision TEXT NOT NULL
) STRICT;
CREATE TABLE attempts (
    event_id TEXT PRIMARY KEY NOT NULL,
    attempt_id TEXT UNIQUE NOT NULL,
    source TEXT NOT NULL, operation_id TEXT NOT NULL,
    retry_of TEXT, started_ms TEXT NOT NULL, duration_ms TEXT NOT NULL,
    outcome TEXT NOT NULL CHECK(outcome IN ('success','timeout','error','unknown')),
    callsite TEXT NOT NULL, cost_micros TEXT, catalog_version TEXT,
    provider TEXT, requested_model TEXT, input_tokens TEXT, output_tokens TEXT,
    pricing_profile TEXT, image_resolution TEXT, output_images TEXT, output_text_tokens TEXT,
    CHECK ((cost_micros IS NULL) = (catalog_version IS NULL))
) STRICT;
PRAGMA user_version = 2;
";

const MIGRATE_V1: &str = "
ALTER TABLE attempts ADD COLUMN pricing_profile TEXT;
ALTER TABLE attempts ADD COLUMN image_resolution TEXT;
ALTER TABLE attempts ADD COLUMN output_images TEXT;
ALTER TABLE attempts ADD COLUMN output_text_tokens TEXT;
PRAGMA user_version = 2;
";

const SELECT: &str = "SELECT event_id, attempt_id, source, operation_id, retry_of,
    started_ms, duration_ms, outcome, callsite, cost_micros, catalog_version,
    provider, requested_model, input_tokens, output_tokens, pricing_profile, image_resolution, output_images, output_text_tokens FROM attempts";

pub struct SqliteStore {
    scope: Scope,
    capacity: usize,
    conn: Mutex<Connection>,
}

fn unavailable(_: rusqlite::Error) -> IngestError {
    IngestError::Unavailable
}

// The caller must still use a private trusted directory. This check does not
// prevent races from another process with write access to that directory.
fn validate_file(path: &Path) -> Result<(), IngestError> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| IngestError::Unavailable)?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err(IngestError::Invalid);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.mode() & 0o077 != 0 || meta.nlink() != 1 {
            return Err(IngestError::Invalid);
        }
    }
    Ok(())
}

fn numeric(value: String) -> rusqlite::Result<u64> {
    let number = value
        .parse::<u64>()
        .map_err(|_| rusqlite::Error::InvalidQuery)?;
    if number.to_string() != value {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(number)
}

fn optional_number(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<u64>> {
    row.get::<_, Option<String>>(index)?
        .map(numeric)
        .transpose()
}

fn decode(row: &Row<'_>, scope: &Scope) -> rusqlite::Result<RuntimeEvidence> {
    let outcome = match row.get::<_, String>(7)?.as_str() {
        "success" => Outcome::Success,
        "timeout" => Outcome::Timeout,
        "error" => Outcome::Error,
        "unknown" => Outcome::Unknown,
        _ => return Err(rusqlite::Error::InvalidQuery),
    };
    let cost = match (optional_number(row, 9)?, row.get::<_, Option<String>>(10)?) {
        (Some(usd_micros), Some(catalog_version)) => Some(EstimatedCost {
            usd_micros,
            catalog_version,
        }),
        (None, None) => None,
        _ => return Err(rusqlite::Error::InvalidQuery),
    };
    let event = RuntimeEvidence {
        observation: Observation {
            scope: scope.clone(),
            event_id: row.get(0)?,
            attempt_id: row.get(1)?,
            source: row.get(2)?,
            operation_id: row.get(3)?,
            retry_of: row.get(4)?,
            started_ms: numeric(row.get(5)?)?,
            duration_ms: numeric(row.get(6)?)?,
            outcome,
            callsite: row.get(8)?,
            cost,
        },
        provider: row.get(11)?,
        requested_model: row.get(12)?,
        input_tokens: optional_number(row, 13)?,
        output_tokens: optional_number(row, 14)?,
        pricing_profile: row.get(15)?,
        image_resolution: row.get(16)?,
        output_images: optional_number(row, 17)?,
        output_text_tokens: optional_number(row, 18)?,
    };
    super::validate_runtime(&event, scope).map_err(|_| rusqlite::Error::InvalidQuery)?;
    Ok(event)
}

fn count(conn: &Connection) -> Result<usize, IngestError> {
    let total: i64 = conn
        .query_row("SELECT COUNT(*) FROM attempts", [], |row| row.get(0))
        .map_err(unavailable)?;
    usize::try_from(total).map_err(|_| IngestError::Invalid)
}

impl SqliteStore {
    /// Opens a dedicated database in a trusted, private local directory.
    /// Only the same-scope v1 schema is migrated to v2.
    pub fn open(path: &Path, scope: Scope, capacity: usize) -> Result<Self, IngestError> {
        if scope.validate().is_err()
            || capacity == 0
            || capacity > 100_000
            || path.as_os_str().is_empty()
            || path == Path::new(":memory:")
        {
            return Err(IngestError::Invalid);
        }
        // Create a private file on Unix; do not truncate an existing database.
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(path) {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(_) => return Err(IngestError::Unavailable),
        }
        validate_file(path)?;
        let mut conn =
            Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
                .map_err(unavailable)?;
        conn.busy_timeout(Duration::from_secs(2))
            .map_err(unavailable)?;
        conn.pragma_update(None, "trusted_schema", "OFF")
            .map_err(unavailable)?;
        let journal: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .map_err(unavailable)?;
        if journal != "delete" && journal != "wal" {
            return Err(IngestError::Invalid);
        }
        conn.pragma_update(None, "synchronous", "FULL")
            .map_err(unavailable)?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let version: i64 = tx
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(unavailable)?;
        match version {
            0 => {
                let objects: i64 = tx
                    .query_row(
                        "SELECT COUNT(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
                        [],
                        |r| r.get(0),
                    )
                    .map_err(unavailable)?;
                if objects != 0 {
                    return Err(IngestError::Invalid);
                }
                tx.execute_batch(SCHEMA).map_err(unavailable)?;
                tx.execute(
                    "INSERT INTO scope VALUES (1, ?1, ?2)",
                    params![scope.project, scope.revision],
                )
                .map_err(unavailable)?;
            }
            1 | 2 => {
                let stored: (String, String) = tx
                    .query_row(
                        "SELECT project, revision FROM scope WHERE singleton = 1",
                        [],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .map_err(unavailable)?;
                if stored.0 != scope.project || stored.1 != scope.revision {
                    return Err(IngestError::Invalid);
                }
                if version == 1 {
                    tx.execute_batch(MIGRATE_V1).map_err(unavailable)?;
                }
            }
            _ => return Err(IngestError::Invalid),
        }
        if count(&tx)? > capacity {
            return Err(IngestError::Capacity);
        }
        tx.commit().map_err(unavailable)?;
        Ok(Self {
            scope,
            capacity,
            conn: Mutex::new(conn),
        })
    }
}

impl SqliteStore {
    /// Read-only reporting never creates a database, migrates it or writes estimates.
    pub fn open_read_only(path: &Path, scope: Scope, capacity: usize) -> Result<Self, IngestError> {
        if scope.validate().is_err() || capacity == 0 || capacity > 100_000 {
            return Err(IngestError::Invalid);
        }
        validate_file(path)?;
        let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(unavailable)?;
        conn.busy_timeout(Duration::from_secs(2))
            .map_err(unavailable)?;
        conn.pragma_update(None, "trusted_schema", "OFF")
            .map_err(unavailable)?;
        conn.pragma_update(None, "query_only", "ON")
            .map_err(unavailable)?;
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(unavailable)?;
        if version != 2 {
            return Err(IngestError::Invalid);
        }
        let stored: (String, String) = conn
            .query_row(
                "SELECT project, revision FROM scope WHERE singleton = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(unavailable)?;
        if stored != (scope.project.clone(), scope.revision.clone()) {
            return Err(IngestError::Invalid);
        }
        if count(&conn)? > capacity {
            return Err(IngestError::Capacity);
        }
        Ok(Self {
            scope,
            capacity,
            conn: Mutex::new(conn),
        })
    }
}

impl RuntimeSink for SqliteStore {
    fn append(&self, events: Vec<RuntimeEvidence>) -> Result<AppendSummary, IngestError> {
        let mut conn = self.conn.lock().map_err(|_| IngestError::Unavailable)?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let mut total = count(&tx)?;
        let mut source: Option<String> = tx
            .query_row("SELECT source FROM attempts LIMIT 1", [], |row| row.get(0))
            .optional()
            .map_err(unavailable)?;
        if let Some(ref existing) = source {
            let mixed: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM attempts WHERE source != ?1)",
                    [existing],
                    |row| row.get(0),
                )
                .map_err(unavailable)?;
            if mixed {
                return Err(IngestError::Conflict);
            }
        }
        let mut summary = AppendSummary::default();
        for event in events {
            super::validate_runtime(&event, &self.scope)?;
            let o = &event.observation;
            if source.as_ref().is_some_and(|s| s != &o.source) {
                return Err(IngestError::Conflict);
            }
            source.get_or_insert_with(|| o.source.clone());
            let previous = tx
                .query_row(
                    &format!("{SELECT} WHERE event_id = ?1"),
                    [&o.event_id],
                    |row| decode(row, &self.scope),
                )
                .optional()
                .map_err(unavailable)?;
            if let Some(previous) = previous {
                if previous != event {
                    return Err(IngestError::Conflict);
                }
                summary.duplicates += 1;
                continue;
            }
            let collision: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM attempts WHERE attempt_id = ?1)",
                    [&o.attempt_id],
                    |r| r.get(0),
                )
                .map_err(unavailable)?;
            if collision {
                return Err(IngestError::Conflict);
            }
            if total >= self.capacity {
                return Err(IngestError::Capacity);
            }
            let outcome = match o.outcome {
                Outcome::Success => "success",
                Outcome::Timeout => "timeout",
                Outcome::Error => "error",
                Outcome::Unknown => "unknown",
            };
            tx.execute(
                "INSERT INTO attempts VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)",
                params![
                    o.event_id,
                    o.attempt_id,
                    o.source,
                    o.operation_id,
                    o.retry_of,
                    o.started_ms.to_string(),
                    o.duration_ms.to_string(),
                    outcome,
                    o.callsite,
                    o.cost.as_ref().map(|c| c.usd_micros.to_string()),
                    o.cost.as_ref().map(|c| &c.catalog_version),
                    event.provider,
                    event.requested_model,
                    event.input_tokens.map(|n| n.to_string()),
                    event.output_tokens.map(|n| n.to_string()),
                    event.pricing_profile, event.image_resolution,
                    event.output_images.map(|n| n.to_string()), event.output_text_tokens.map(|n| n.to_string())
                ],
            )
            .map_err(unavailable)?;
            total += 1;
            summary.inserted += 1;
        }
        tx.commit().map_err(unavailable)?;
        Ok(summary)
    }

    fn count(&self) -> Result<usize, IngestError> {
        let conn = self.conn.lock().map_err(|_| IngestError::Unavailable)?;
        count(&conn)
    }

    fn storage_mode(&self) -> &'static str {
        "sqlite"
    }
}

impl RuntimeSource for SqliteStore {
    fn load_runtime(&self, scope: &Scope) -> Result<Vec<RuntimeEvidence>, IngestError> {
        if scope != &self.scope {
            return Err(IngestError::Invalid);
        }
        let conn = self.conn.lock().map_err(|_| IngestError::Unavailable)?;
        let mut stmt = conn
            .prepare(&format!("{SELECT} ORDER BY event_id LIMIT ?1"))
            .map_err(unavailable)?;
        let limit = i64::try_from(self.capacity + 1).map_err(|_| IngestError::Capacity)?;
        let rows = stmt
            .query_map([limit], |row| decode(row, scope))
            .map_err(unavailable)?;
        let events = rows.collect::<Result<Vec<_>, _>>().map_err(unavailable)?;
        if events.len() > self.capacity {
            return Err(IngestError::Capacity);
        }
        Ok(events)
    }
}

#[cfg(test)]
mod tests;
