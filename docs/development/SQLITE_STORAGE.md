# Local SQLite runtime storage (alpha)

The experimental receiver defaults to volatile memory. Use a dedicated SQLite file for durable normalized attempt metadata without any external service or model key.

```sh
mkdir -p .aiseeu
cargo run --locked -p aiseeu-cli -- ingest serve --project pilot --revision rev-1 --listen 127.0.0.1:4318 --db .aiseeu/pilot.sqlite
curl http://127.0.0.1:4318/health
```

Run curl in a second terminal. After stopping and restarting the receiver with the same database, project and revision, health reports the retained unique-attempt count. Exact event replay does not increase the count.

## Contract

- One database file is dedicated to one project and deployed revision. A scope mismatch, unsupported schema version, unrelated nonempty database or capacity mismatch prevents opening it. Schema v2 initializes atomically using SQLite user_version. The receiver migrates same-scope v1 to v2 in one transaction, adding four nullable pricing metadata columns. Back up first and stop older binaries; no downgrade or cross-revision query. The pricing command opens v2 read-only and never migrates.
- Atomic immediate transactions with unique event and attempt IDs. A conflicting replay, duplicate attempt with another event ID, invalid scope or capacity failure rolls back the entire accepted batch. The receiver acknowledges successful commits; invalid spans still follow the documented OTLP partial-success contract.
- Bounded at 10,000 unique attempts per CLI store. No eviction; at capacity, exact replay remains accepted and new attempts are rejected. A restart does not reset a SQLite store. The adapter has a two-second SQLite busy timeout and FULL synchronous setting; database errors are reported without exposing paths or payloads. Use normal local filesystem storage, not an unverified network filesystem.
- The application runtime source port returns a bounded, deterministic, scope-checked normalized snapshot in event-ID order. The pricing CLI uses this port for read-only estimates; general evidence reporting and correlation remain later work.
- Explicit columns preserve optional fields, identity and provenance; unsigned 64-bit values use canonical decimal text to avoid SQLite signed-integer overflow. Null and known zero remain distinct. Native SQL numeric aggregation of these text fields is not the pricing contract.

## Privacy and operational limitations

Only allowlisted metadata is retained; raw spans, prompts and responses are not stored. Identifiers and model metadata must still be pseudonymous and free of private content. Use a private local directory with restrictive permissions; new files are created with mode 0600 on Unix. Existing file permissions are not changed; on Unix, an existing database with any group/other permission bits or more than one hard link is rejected by read/write and read-only opens. Review ownership and explicitly secure an authorized database before opening. SQLite trusted_schema is OFF; read-only connections also set query_only. These checks do not validate ACLs or ownership or prevent filesystem races in an untrusted directory. SQLite is not encrypted by this adapter; use OS-level encryption and access controls if required. Keep database and any journal/WAL files out of Git, backups or cloud sync unless explicitly authorized. The store does not provide authentication or tamper-evident audit. Do not expose the receiver outside trusted loopback development. Deletion, retention automation, backup/recovery tooling, quotas by bytes, general-purpose read-only inspection and further migrations are future work.

## Verification

Unit tests cover exact numeric and null round trips, restart, deduplication, rollback, scope/schema mismatch, preservation of unrelated databases, and concurrent independent connections. The socket smoke test exercises actual OTLP ingestion, restart and replay against an isolated temporary SQLite file. No real customer telemetry is required.
