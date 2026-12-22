# Alpha.4 — Connector Hub and AI Model Registry

Development preview, not a published package. All features in this guide are
Community scope, one local project. Alpha.3 distribution is independent.

## Open the local dashboard

From an initialized project, run:

```sh
aiseeu dashboard
```

The page is a private, offline snapshot. Search the connector table, inspect
saved evidence state, or select rows to compose a terminal plan. A selection
does not activate, deactivate, authenticate, or synchronize anything.

## Add a custom connector

1. Open **Add connector**. Choose **Map external JSON (GET)** for a compatible
   external API or **Canonical AISeeU snapshot (GET)** for an existing snapshot
   endpoint. Enter a custom ID, fixed HTTPS endpoint, optional environment
   variable name, and a bounded time window.
2. For a mapped API enter documented JSON pointers, remote scope, status values,
   query parameters, optional paging and metric units. Do not enter API secrets,
   prompts, outputs, or private payloads. The default pointers are examples.
3. Preview and export the draft. The browser performs only preliminary checks.
   If the file downloads to a different folder, use its actual path.
4. Review the draft with the Rust CLI:

```sh
aiseeu connector validate custom-example.json
aiseeu connector preview custom-example.json redacted-sample.json
aiseeu connector install custom-example.json
# After the dry run and explicit review:
aiseeu connector install custom-example.json --apply
aiseeu sync custom-example
aiseeu dashboard
```

Use a redacted sample matching the mapping driver contract; a successful sample
preview does not authorize network access or prove real provider connectivity.
Native sources continue to use `aiseeu connect SOURCE` and credential
configuration in the terminal. Optionally ask Claude Code or Codex, through
the existing MCP, for `generate_connector_template`, `validate_connector` and
`preview_connector_mapping` assistance. The MCP cannot install or contact a
provider. An existing manifest can be imported through CLI validation and
installation, with instructions in the Hub.

## Models

The registry shows one row per named model evidence group and source. Each row
retains source, dimensions, window/limitations and native metric labels.
Unknown outcomes or costs remain unknown. The same model can appear in several
sources and periods; never sum or average them without reconciliation. Reported
cost is not estimated cost. Opaque LangSmith price IDs and billing SKU groups
are not model names and are not promoted into this list. The full source
tables remain available.

The read-only MCP tool `get_model_registry` takes optional `offset` and
`limit` (1–50, default 20). It returns the same source-scoped model evidence
and pagination metadata. Live provider catalog and detected model IDs will be
separate categories in a later increment.

## Security and acceptance

The page uses a SHA-256 CSP script allowlist and denies network connections and
form submission. It does not store selections or draft data in browser storage,
start a local daemon, execute commands, or manage secrets. Draft export is an
explicit user click. Workflow instructions remain usable without JavaScript.
Private file permissions are retained. Test on a real browser before release.



## Opt-in live workspace

Run `aiseeu dashboard --live` from the initialized project and open the private
URL printed in the terminal. Keep the terminal open; Ctrl+C stops the service.
The random session token is in the URL fragment and is removed by the page,
retained only in memory. Reopen the terminal URL after refreshing or opening a
new browser tab. Do not share it. The existing `aiseeu dashboard` remains offline.

- **Connectors**: choose a source, save only non-secret remote scope settings
  (no overwrite), then check local credential availability. This is not a
  network connection test. Use the environment or opted-in macOS Keychain;
  restart the service if environment variables change.
- **Sync**: explicit confirmation for one provider at a time. Requests may incur
  provider charges. Google billing sync remains terminal-only in this slice;
  synthetic examples cannot sync at all.
- **Add connector**: load a Rust template or import a manifest, edit fields or
  advanced JSON, validate, optionally preview a redacted sample, and explicitly
  install. Installation does not contact the provider. Existing manifests
  cannot be overwritten. The CLI and MCP use the same Rust contract.
- **AI Models**: page through observed source groups. Available model catalogs
  and code-detected model IDs remain future evidence classes.

Security boundary: an ephemeral IPv4 loopback port, exact Host and POST Origin,
random 256-bit session credential, custom request header, no CORS and no browser
credential storage, no third-party resources, CSP and no-store responses,
bounded request body, typed allowlisted operations, a single in-flight action
and scope revalidation per request. The process inherits local credentials.
This is an experimental local tool, not a remote service or a security audit.

## Detected integrations (live workspace)

The live page automatically runs the existing bounded committed-tree discovery
when it opens. **Detected integrations** lists recognized dependency identifiers,
their manifest, and any explicit connector mapping. The Connectors table marks
matching sources as dependency hints, independently of configured/saved state.
Use **Rescan committed project** to rerun discovery; an error or partial scan
must not be interpreted as absence. The scan reads committed Go, Python, Node
and Rust manifests, not dirty files, environment secrets, raw telemetry or
provider APIs. It does not modify the project or activate connectors.

Examples: OpenAI, Anthropic, Replicate, Datadog, Langfuse and LangSmith can
suggest direct connector review; OpenTelemetry suggests the local/imported
source. Gemini, LangChain and LiteLLM are integration hints with no automatic
direct native connector mapping. A Gemini SDK is not evidence of an authorized
Google Cloud billing scope. The observed model table retains its evidence semantics.

### Model references in committed source

The live registry has two distinct tables. **Detected in committed code**
displays only approved literal identifiers in simple model-key assignments
(e.g. `model = "gpt-4o"` or `model: "gemini-3-pro-image-preview"`).
**Observed in telemetry** continues to show named evidence with source/window
and metric semantics. A reference gives no proof of runtime invocation,
provider availability, successful connection or charge.

The scanner uses the pinned Git commit and a finite built-in recognition list,
not a live provider catalog. It checks Go, Python, JavaScript, TypeScript
(including JSX/TSX), Rust, Java, Swift and C# files, skips generated/vendor
directories, and checks at most 64 regular source blobs (64 KiB each),
32 references per file and 128 total. Common comments and escaped,
multiline or template strings are skipped. It deliberately does not evaluate
code, read dirty or untracked files, resolve environment variables, emit
unknown strings or inspect credentials. Syntax support is lexical, so model
aliases and typed/dynamic declarations can be missed.

Use the search field or rescan the pinned commit. Check coverage before drawing
any conclusion. `aiseeu discover --format json` exposes the same
`model_discovery` object and the text command lists file/line candidates.
Changed-path discovery reports partial scope. Unknown values never become
model evidence solely because they follow a model key.

Select **Review setup** to inspect the mapped connector if your local session
allows management. Configuration, credential preflight, install and sync retain
their existing approval gates.

## Local dashboard access roles

```sh
aiseeu dashboard --live --role owner
aiseeu dashboard --live --role admin
aiseeu dashboard --live --role developer
aiseeu dashboard --live --role viewer
```

| Capability | Owner | Admin | Developer | Viewer |
| --- | --- | --- | --- | --- |
| Saved evidence, models, committed discovery | Yes | Yes | Yes | Yes |
| Template, validate, redacted offline preview | Yes | Yes | Yes | No |
| Configure, install, credential preflight, approved sync | Yes | Yes | No | No |

The server selects the role at launch, binds it to its random session token and
checks each operation before dispatch. Client-supplied role fields cannot
elevate permission. Owner and Admin intentionally have identical capabilities
in this slice; neither can override provider approval or offline-example
restrictions. A restricted browser session does not enforce restrictions on
the local OS account, standalone CLI/MCP, or separate server processes. It is
not a multi-user authentication mechanism: the machine owner controls the
process and can select any role. Keep each token private and terminate the
process to revoke that session. No remote listener, individual accounts,
invitations, shared team workspace or cross-process audit is implemented.

The future team authorization layer must authenticate principals and enforce
membership plus project-scoped permissions on every shared execution surface.
Only then can role administration, per-user attribution and revocation be
advertised as team RBAC. Do not treat a UI restriction or possession of the
local session URL as a human identity.


## Local project member mode

Start `aiseeu dashboard --live --team` in an initialized trusted project.
The terminal owner URL authorizes the Owner role for this process. The Team
panel lets Owner issue named member credentials (Admin, Developer or Viewer),
update roles, rotate credentials or revoke access. Admin can inspect members
and audit, but cannot grant or revoke membership. Developer and Viewer have
their existing least-privilege report permissions and no Team administration.

An issued member URL contains a 256-bit random bearer credential in the
fragment, displayed once to Owner. It is intended for the named local member,
not for sharing across the Internet. The browser removes the fragment and
holds the credential in memory. The member identifier is owner-assigned,
not identity-provider verified. The server authenticates by comparing the
digest of the supplied token to the active, unexpired membership record for
this project; role changes are resolved on every request. Rotation invalidates
the old token and issues a new 24-hour credential; revocation invalidates the
credential and does not delete audit history. Revoked member IDs cannot be
silently reassigned. Restart rotates the ephemeral owner credential; active
member credentials remain valid until expiry/revocation/rotation, but reconnect
using the new local listener address.

| Operation | Owner | Admin | Developer | Viewer |
| --- | --- | --- | --- | --- |
| Read evidence, discover and models | Yes | Yes | Yes | Yes |
| Draft, validate and preview connectors | Yes | Yes | Yes | No |
| Approved connector management | Yes | Yes | No | No |
| View members and audit | Yes | Yes | No | No |
| Issue, rotate, change role, revoke member credentials | Yes | No | No | No |

The private SQLite database binds to the configured project identity and
holds a maximum of 64 member records (including revoked ones). The database
and lock file are private, regular and not hard-linked; one running team
server holds a kernel file lock. A workspace with a team database refuses the
ordinary live mode, and already-running ordinary dashboard operations are
rejected when the team database appears. The current Git revision and original
workspace scope are still checked before each operation.

The audit records authenticated requests with actor, role, allowlisted action,
member target (for membership operations), revision, timestamp and paired
start/final outcome or denial. No credential, connector request settings,
manifest/sample, provider response or error details are logged. Audit is
append-only through the dashboard API, limited to 100,000 rows; when capacity
or storage is unavailable, new actions are not dispatched. If a terminal
audit write fails after an operation, review saved state before retrying.
The OS owner can alter files, so this is not tamper-evident enterprise auditing.
Invalid/expired tokens have no verified principal and are rejected without
attribution. Requests already in flight finish before a role/revocation
change in the same server; the gate serializes operations.

**Boundary:** the server binds only to loopback. The trusted OS owner can start
team mode, access private workspace files and use the standalone CLI/MCP.
This increment does not authorize operations from a remote machine, verify
human identity, provide SSO, restrict someone who already has OS-level access,
or audit CLI/MCP invocations. Multi-machine shared services need a distinct
authentication and authorization layer, independent security review and
tamper-evident audit. Do not expose this experimental listener remotely.
