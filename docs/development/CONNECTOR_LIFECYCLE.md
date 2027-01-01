# Connector lifecycle — alpha.6 candidate

This increment is local development, not a release or live-provider acceptance.
The published alpha.5 package, version, formula and Cask remain unchanged.

## Supported matrix

| Connector | Disable / validated enable | Reconfiguration |
|---|---|---|
| Datadog, Google, Langfuse, LangSmith, OpenAI, Anthropic, Replicate | Supported, persisted | Native schema remains unchanged. Only Google maximum_bytes_billed and OpenAI/Anthropic days may change where accepted by the native validator. Other native remote identity/scope changes are explicitly refused. |
| Cloudflare and installed custom HTTPS / mapped connectors | Supported | Full validated manifest with the same ID; archive prior manifests and retain snapshot digest association. Never a credential value. |
| Legacy script/import adapters outside native/Builder management | Not claimed | Unchanged; no lifecycle state is invented for these adapters. |

The native exception is deliberate: several existing native readers bind their
latest evidence to current remote settings. Until those readers have a versioned
scope contract, changing remote scope must not silently relabel or hide history.
Custom readers validate old snapshots against their archived manifest, not the new
manifest. Public history retains original windows/digest/group counts; the usual
report also displays original evidence and its saved configuration revision/digest.
No merging of overlapping sources or windows is introduced.

## Explicit commands

```sh
aiseeu connector lifecycle datadog
aiseeu connector disable datadog         # validation / dry run only
aiseeu connector disable datadog --apply
aiseeu connector enable datadog --apply   # validate; no credential lookup or sync
aiseeu connector reconfigure custom-metrics reviewed-manifest.json --apply
aiseeu connector config-history custom-metrics
aiseeu connector history custom-metrics
aiseeu connector report custom-metrics
```

Reconfiguration preserves current enabled status. A disabled connector stays
disabled until an explicitly validated enable. Enabling never schedules sync;
subsequent sync remains an explicit existing command/approved dashboard action.
Non-secret configuration fields follow the existing strict native/manifest
validators, including credential-variable names instead of secret values.

The live dashboard uses existing session/member authentication and owner/admin
management permissions. Viewer/developer cannot enable, disable or reconfigure,
including direct HTTP requests. Read-only lifecycle status/history do not expose
raw settings, tokens or audit events. Existing project scope/roles govern evidence.
MCP remains read-only. Standalone CLI executes with the local OS user's trust:
its actor is local_cli/owner, not a verified human identity or OS isolation boundary.
A local user able to edit private workspace files can bypass local state.

## Persistence, locks, failures and audit

`lifecycle-ID.json` is a bounded, versioned, private sidecar containing exact
project/revision/connector identity, original config digest, enabled status,
generation, at most32 configurations and256 allowlisted audit events (1MiB cap).
The original connector files, registration schema and evidence are not rewritten.
No sidecar means the legacy configured connector keeps its existing effective
state. Invalid/private-file/scope/configuration/audit failures fail closed.

`connector-lifecycle.lock` is a kernel file lock shared by every managed sync,
preflight, explicit Builder evidence ingest and lifecycle mutation in the workspace.
Sync uses try-lock and retains ownership through credential access, provider IO and
persistence. Mutation waits for the current sync to finish, then validates current
state and commits its action and audit together. It does not cancel a remote request;
a caller may need to wait. A process crash releases the kernel lock; no stale PID
claim is treated as ownership. The dashboard operation semaphore remains in place.

For multi-source sync, each native connector retains its validated preflight
configuration through confirmation. Under the sync lock, the CLI verifies the
entire effective configuration again before acquiring credentials for execution.
A changed configuration, including a different Google maximum bytes billed,
requires a new review and retry for that source. Other successful syncs remain saved.

The atomic sidecar is authoritative for successful lifecycle mutation and failed
configuration-validation outcomes. It records action, actor, role, outcome,
generation, timestamp and config digest, never raw payloads/credential values.
Dashboard team audit additionally records denied/started/completed operations using
the existing store. A denial before sidecar access does not change lifecycle state;
standalone CLI is not a member-authorization service. Team-audit outcome failure
can occur after sidecar commit: inspect saved state before retrying; no false
promise of rollback. Audit capacity exhaustion refuses further mutation.

Writes stage a0600 file, sync it, rename it atomically and sync the directory.
Pre-rename failures retain prior state. A directory-sync failure after rename is
reported explicitly as committed with uncertain crash durability; inspect saved
state before retrying. A crash leaving `.lifecycle-ID-pending` blocks later writes
rather than overwriting unknown intent. The owner must review preserved state and
staging data before explicitly repairing that private fixture/workspace. No
automatic cleanup, history rotation or secret copying is introduced.

## Migration and rollback

No existing schema or evidence migration/backfill occurs. State is initialized
only when explicitly applied; reads derive the legacy default without creating
sidecars. New configurations are effective through this binary's adapters while
the original registration remains intact. Reports remain available when disabled.

An old alpha.5 binary does not understand lifecycle sidecars and will ignore a
disabled state or new effective configuration. **Do not run old/new binaries
concurrently or roll back sync execution blindly.** Quiesce managed sync and
preserve private sidecars, configuration history and evidence. Use a compatible
reader/executor, or have the owner explicitly reconcile/review the configuration
and disabled policy before using an old binary. Deleting sidecars is not a safe
rollback procedure. Read-only saved-data recovery remains subject to old-reader
format/scope compatibility; no promise of reverse migration is made.

## Verification boundary

Synthetic Rust, CLI, loopback HTTP and deterministic UI tests cover the alpha.6
scenarios; see [execution report](../alpha6/A6-01/REPORT.md). No real credential,
Keychain, provider request, remote listener, release or paid inference is needed.
Ubuntu x86-64 and macOS ARM64 functional CI are separate from distribution evidence.
