//! SPDX-License-Identifier: Apache-2.0
//! Private, project-bound local membership and operation audit storage.
//! Authentication secrets are generated and digested by the CLI; this adapter
//! never accepts a plaintext bearer credential.
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::{
    fs::{File, OpenOptions},
    path::Path,
    sync::{Mutex, MutexGuard},
    time::Duration,
};

const MAX_MEMBERS: i64 = 64;
const MAX_AUDIT_ROWS: i64 = 100_000;
const SCHEMA: &str = "
CREATE TABLE team_scope (
    singleton INTEGER PRIMARY KEY CHECK(singleton = 1), project TEXT NOT NULL
) STRICT;
CREATE TABLE members (
    id TEXT PRIMARY KEY NOT NULL,
    role TEXT NOT NULL CHECK(role IN ('admin','developer','viewer')),
    token_hash TEXT UNIQUE, expires_at INTEGER NOT NULL,
    active INTEGER NOT NULL CHECK(active IN (0,1)),
    CHECK ((active = 1 AND token_hash IS NOT NULL) OR
           (active = 0 AND token_hash IS NULL))
) STRICT;
CREATE TABLE audit (
    seq INTEGER PRIMARY KEY, timestamp INTEGER NOT NULL, revision TEXT NOT NULL,
    actor TEXT NOT NULL, role TEXT NOT NULL, action TEXT NOT NULL,
    target TEXT, correlation INTEGER,
    outcome TEXT NOT NULL CHECK(outcome IN ('started','succeeded','denied','failed'))
) STRICT;
PRAGMA user_version = 1;
";

pub struct Member {
    pub id: String,
    pub role: String,
    pub active: bool,
    pub expires_at: i64,
}

pub struct AuditEntry {
    pub seq: i64,
    pub timestamp: i64,
    pub revision: String,
    pub actor: String,
    pub role: String,
    pub action: String,
    pub target: Option<String>,
    pub correlation: Option<i64>,
    pub outcome: String,
}

pub struct TeamStore {
    conn: Mutex<Connection>,
    // Kernel file lock is released if this process terminates.
    _lock: File,
}

fn error(_: rusqlite::Error) -> String {
    "local team storage unavailable".into()
}

fn private_file(path: &Path) -> Result<File, String> {
    let mut create = OpenOptions::new();
    create.read(true).write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        create.mode(0o600);
    }
    let created = match create.open(path) {
        Ok(file) => Some(file),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
        Err(_) => return Err("private team file unavailable".into()),
    };
    let meta = std::fs::symlink_metadata(path).map_err(|_| "team file unavailable")?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        return Err("team file must be a regular file".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.mode() & 0o077 != 0 || meta.nlink() != 1 {
            return Err("team file permissions must be private".into());
        }
    }
    if let Some(file) = created {
        Ok(file)
    } else {
        OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|_| "team file unavailable".into())
    }
}

fn member(row: &rusqlite::Row<'_>) -> rusqlite::Result<Member> {
    Ok(Member {
        id: row.get(0)?,
        role: row.get(1)?,
        active: row.get(2)?,
        expires_at: row.get(3)?,
    })
}

pub fn valid_member_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id != "local-owner"
        && id.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn valid_role(role: &str) -> bool {
    matches!(role, "admin" | "developer" | "viewer")
}

fn valid_hash(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

impl TeamStore {
    /// The caller must own a private local workspace. Lock and scope are checked
    /// before accepting any credential, and only one team server may use it.
    pub fn open(root: &Path, project: &str) -> Result<Self, String> {
        let lock = private_file(&root.join("team.lock"))?;
        lock.try_lock()
            .map_err(|_| "team workspace is already in use")?;
        let path = root.join("team.sqlite");
        private_file(&path)?;
        let mut conn =
            Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)
                .map_err(error)?;
        conn.busy_timeout(Duration::from_secs(2)).map_err(error)?;
        conn.pragma_update(None, "trusted_schema", "OFF")
            .map_err(error)?;
        conn.pragma_update(None, "synchronous", "FULL")
            .map_err(error)?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(error)?;
        let version: i64 = tx
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(error)?;
        match version {
            0 => {
                let objects: i64 = tx
                    .query_row(
                        "SELECT COUNT(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
                        [],
                        |r| r.get(0),
                    )
                    .map_err(error)?;
                if objects != 0 {
                    return Err("unknown team database".into());
                }
                tx.execute_batch(SCHEMA).map_err(error)?;
                tx.execute("INSERT INTO team_scope VALUES (1,?1)", [project])
                    .map_err(error)?;
            }
            1 => {
                let stored: String = tx
                    .query_row(
                        "SELECT project FROM team_scope WHERE singleton=1",
                        [],
                        |r| r.get(0),
                    )
                    .map_err(error)?;
                if stored != project {
                    return Err("team database belongs to a different project".into());
                }
            }
            _ => return Err("unsupported team schema".into()),
        }
        tx.commit().map_err(error)?;
        Ok(Self {
            conn: Mutex::new(conn),
            _lock: lock,
        })
    }

    fn conn(&self) -> Result<MutexGuard<'_, Connection>, String> {
        self.conn
            .lock()
            .map_err(|_| "team storage unavailable".into())
    }

    pub fn authenticate(&self, digest: &str, now: i64) -> Result<Option<Member>, String> {
        if !valid_hash(digest) {
            return Ok(None);
        }
        self.conn()?.query_row(
            "SELECT id,role,active,expires_at FROM members WHERE token_hash=?1 AND active=1 AND expires_at>?2",
            params![digest, now], member,
        ).optional().map_err(error)
    }

    pub fn list(&self) -> Result<Vec<Member>, String> {
        let conn = self.conn()?;
        let mut stmt = conn
            .prepare("SELECT id,role,active,expires_at FROM members ORDER BY id LIMIT 65")
            .map_err(error)?;
        let rows = stmt.query_map([], member).map_err(error)?;
        let result = rows.collect::<Result<Vec<_>, _>>().map_err(error)?;
        if result.len() > MAX_MEMBERS as usize {
            return Err("team membership capacity exceeded".into());
        }
        Ok(result)
    }

    pub fn create(&self, id: &str, role: &str, digest: &str, expires: i64) -> Result<(), String> {
        if !valid_member_id(id) || !valid_role(role) || !valid_hash(digest) || expires <= 0 {
            return Err("invalid member, role or credential".into());
        }
        let mut conn = self.conn()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(error)?;
        let count: i64 = tx
            .query_row("SELECT COUNT(*) FROM members", [], |r| r.get(0))
            .map_err(error)?;
        if count >= MAX_MEMBERS {
            return Err("team membership capacity reached".into());
        }
        tx.execute(
            "INSERT INTO members(id,role,token_hash,expires_at,active) VALUES(?1,?2,?3,?4,1)",
            params![id, role, digest, expires],
        )
        .map_err(|_| "member already exists or storage unavailable")?;
        tx.commit().map_err(error)
    }

    pub fn rotate(&self, id: &str, digest: &str, expires: i64) -> Result<(), String> {
        if !valid_member_id(id) || !valid_hash(digest) || expires <= 0 {
            return Err("invalid member or credential".into());
        }
        let n = self
            .conn()?
            .execute(
                "UPDATE members SET token_hash=?2,expires_at=?3 WHERE id=?1 AND active=1",
                params![id, digest, expires],
            )
            .map_err(error)?;
        if n != 1 {
            return Err("active member not found".into());
        }
        Ok(())
    }

    pub fn set_role(&self, id: &str, role: &str) -> Result<(), String> {
        if !valid_member_id(id) || !valid_role(role) {
            return Err("invalid member or role".into());
        }
        let n = self
            .conn()?
            .execute(
                "UPDATE members SET role=?2 WHERE id=?1 AND active=1",
                params![id, role],
            )
            .map_err(error)?;
        if n != 1 {
            return Err("active member not found".into());
        }
        Ok(())
    }

    pub fn revoke(&self, id: &str) -> Result<(), String> {
        if !valid_member_id(id) {
            return Err("invalid member".into());
        }
        let n = self
            .conn()?
            .execute(
                "UPDATE members SET active=0,token_hash=NULL,expires_at=0 WHERE id=?1 AND active=1",
                [id],
            )
            .map_err(error)?;
        if n != 1 {
            return Err("active member not found".into());
        }
        Ok(())
    }

    pub fn audit(&self, entry: &AuditEntry) -> Result<i64, String> {
        let conn = self.conn()?;
        let sequence: i64 = conn
            .query_row("SELECT COALESCE(MAX(seq),0) FROM audit", [], |r| r.get(0))
            .map_err(error)?;
        // Reserve space for both start and terminal outcome before dispatch.
        if sequence >= MAX_AUDIT_ROWS
            || (entry.outcome == "started" && sequence >= MAX_AUDIT_ROWS - 1)
        {
            return Err("team audit capacity reached; no operation dispatched".into());
        }
        conn.execute(
            "INSERT INTO audit(timestamp,revision,actor,role,action,target,correlation,outcome) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![entry.timestamp,entry.revision,entry.actor,entry.role,entry.action,entry.target,entry.correlation,entry.outcome],
        ).map_err(error)?;
        Ok(conn.last_insert_rowid())
    }

    pub fn audit_page(&self, before: i64) -> Result<Vec<AuditEntry>, String> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare(
            "SELECT seq,timestamp,revision,actor,role,action,target,correlation,outcome FROM audit WHERE seq<?1 ORDER BY seq DESC LIMIT 100",
        ).map_err(error)?;
        let rows = stmt
            .query_map([before], |r| {
                Ok(AuditEntry {
                    seq: r.get(0)?,
                    timestamp: r.get(1)?,
                    revision: r.get(2)?,
                    actor: r.get(3)?,
                    role: r.get(4)?,
                    action: r.get(5)?,
                    target: r.get(6)?,
                    correlation: r.get(7)?,
                    outcome: r.get(8)?,
                })
            })
            .map_err(error)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(error)
    }
}
