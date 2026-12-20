# Alpha security and supply-chain review

Scope: AISeeU Community development candidate, synthetic-only. This is an
engineering review and repeatable control suite, not an independent penetration
test, formal security certification, legal clearance, or production approval.

## Threat boundary and controls

| Surface | Implemented controls | Residual risk / release gate |
| --- | --- | --- |
| OTLP receiver | Loopback binding only, 1 MiB uncompressed protobuf body, 1,024 spans, four concurrent handlers, body read timeout, exact scope and allowlisted metadata | No authentication or TLS, local processes can spoof spans or exhaust resources (including connection/header pressure); trusted developer host only. No production or shared host ingestion. |
| SQLite | Dedicated scope/schema, parameterized statements, transaction rollback, bounded rows, new private 0600 files, existing regular non-symlink files only; on Unix reject group/other permission bits and multiple hard links; trusted_schema OFF; read-only open and query_only ON | Database is not encrypted or tamper-evident. A trusted private directory remains mandatory; pre-open checks are not a race-free filesystem sandbox, ACLs and ownership are not independently verified, sidecar/backup controls are operator responsibilities. Do not open untrusted databases. |
| Git / scanner | Exact commit, no replacement objects, no shell, no lazy fetch/network protocols, bounded blob bytes, safe relative paths, no symlink/submodule blobs | Trust local Git executable, repository and OS; no sandbox or per-Git subprocess wall-clock timeout yet. Do not scan untrusted repositories. |
| MCP | stdio only; fixed scope at startup, read-only explicit tools, no arbitrary paths, no commands, bounded request lines, paginated evidence | Authorized local clients can read selected evidence and may send it to their provider. Credentials/sensitive identifiers must never be placed in telemetry. No remote MCP or multi-tenant authorization. |
| Reports | Deterministic estimates with explicit unknown charges/savings, restricted identifiers, no source snippets or raw prompts | Paths, IDs, model names and costs can still reveal customer information. Review scope before sharing. |
| Distribution | Locked build, checksummed archives, separate CI candidate validation and no publishing permissions | Candidate binaries unsigned; complete notice/embedded C and native linkage review, toolchain provenance, signing and approved release commit still required. |

See the [SQLite security PRAGMA guidance](https://www.sqlite.org/pragma.html#pragma_trusted_schema)
and [OTLP receiver contract](OTLP_RECEIVER.md). Newly imported existing databases
with group or other permission bits must be reviewed and explicitly secured by
the owner before opening (for example, chmod 600 on an approved dedicated Unix
file). The application never silently changes an existing file's permissions.
A hard-linked database must be replaced with a reviewed independent copy inside
a private directory.

## Repeatable supply-chain checks

The Security and dependency review workflow runs a checksum-pinned cargo-deny
0.22.2 release against the locked, all-features graph. It checks RustSec
advisories (no ignores), yanked crates, unmaintained/unsound advisories, license
expressions, unapproved registries/Git sources, wildcard versions and duplicate
versions (duplicates are warnings, not automatically insecure). The permissive
SPDX allowlist is an engineering policy; do not loosen the list or ignore an
advisory to make a check green. Remediate or document and approve an explicit
exception before release. The vulnerability database is refreshed; results are
time-specific, not a guarantee of no undiscovered vulnerabilities.

CI also produces an expiring inventory/notice review bundle from locked Cargo
metadata, including source checksums, SPDX expressions and discoverable license
files for registry packages. It covers the resolved Cargo graph including
development/build/platform dependencies, not just the actual shipped binary.
The package and notice inventory does not replace a reviewed release-specific
SBOM, obligations review, embedded C code/SQLite notices, native linkage and
Rust standard library/toolchain review. Results and warnings are in GitHub
Actions; workflow presence alone does not mean the checks passed.

Reproduce locally with Python 3.11+, the pinned Rust toolchain and a verified
cargo-deny 0.22.2 installation:

```sh
cargo deny --locked check
python3 scripts/dependency_inventory.py --output /tmp/aiseeu-security
cargo test --workspace --locked
```

The workflow runs on PRs and main pushes, and is scheduled weekly after
being merged into the default branch. It has only contents:read; it does not
publish releases, use customer secrets or run paid model inference.

## December 17, 2026 remediation

The initial dependency review (run 50165235111) reported five advisory
matches in three crate families. No advisory was ignored. Remediation upgrades
Tokio 1.48.0 to 1.51.6 (RUSTSEC-2026-0386), rusqlite 0.32.1 to 0.41.0
with libsqlite3-sys 0.39.1 (RUSTSEC-2026-0459), and serde_json 1.0.145 to
1.0.157 (RUSTSEC-2026-0649, -0650, -0659). The bundled SQLite patch requires
the newer driver and a pinned Rust 1.89.0 toolchain. The Cargo lockfile is
generated by Cargo in CI, not edited manually. The follow-up dependency review (run 50165787732) passed advisories, bans,
licenses and sources. It inventoried 102 registry package versions, collected
notice files for 96 and flagged six for explicit notice follow-up. A duplicate
syn version and unused allowlist entries remain warnings. Re-evaluate on the
exact reviewed release commit; platform and independent notice checks remain gates.

## Target-specific follow-up

Distribution CI generates a CycloneDX 1.5 binary-project SBOM for each native
target, a target-filtered notice bundle, a manifest binding evidence to the
binary and locked revision, and native linkage output. The previous six
missing notices are explicitly tracked per target: OpenTelemetry, OpenTelemetry
SDK and tree-sitter-go use upstream notice retrieval at the crate's published
Git commit when absent from the registry package; r-efi, rsqlite-vfs and wasip2
are reported as excluded only if absent from the target graph. Any unhandled
missing native notice fails packaging. Embedded SQLite's opening source notice
is also collected. Check the actual CI logs before marking this gate passed.
The bundle is a review aid, not legal approval or complete binary introspection.
See [provenance](PROVENANCE.md).

## Release gate

Before public packages: independent review of authentication/authorization
boundaries and local denial-of-service risks; dependency results reviewed for
the exact candidate; review all discovered notices and missing files, bundled
native sources and linkage, source/CI provenance and signing; authenticated
agent and approved real pilot verification; maintainer approval. No production
support commitment until expressly declared.
