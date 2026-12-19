# Existing-project onboarding (alpha development increment)

AISeeU is installed once and configured separately for each trusted Git
repository. This increment is local-first; it does not proxy inference, change
application code, install an exporter, use credentials, call an LLM, or replace
existing observability. It recognizes committed manifest hints, not actual live
instrumentation or provider usage. Only the narrow supported Go retry rule is
currently correlated with telemetry.

## 1. Initialize an existing repository

Build the same reviewed source or use its approved native development candidate.
Use a trusted local Git repository containing at least one commit.

```sh
cd /path/to/existing/repository
/path/to/aiseeu init --project archmazing-staging
/path/to/aiseeu doctor
```

With no project ID, init uses the Git root directory name if it satisfies the
existing identifier grammar. The command discovers the repository root even
when invoked from a subdirectory, pins the full local HEAD, inventories
committed Go, Python and Node manifests and checks bounded conventional
manifests for an OpenTelemetry dependency hint. It does not read secrets,
untracked files, execute source or contact providers. No provider identity is
inferred. A hint is not evidence of instrumentation.

The command refuses existing or tracked .aiseeu paths. It creates only a
private .aiseeu directory (0700 on Unix), a nested .gitignore (ignores all
workspace contents), a scoped empty SQLite database and a canonical config:

```toml
version = 1
project = "archmazing-staging"
revision = "FULL_COMMIT_SHA"
callsite = ""
files = []
```

Actual configuration uses the full local commit. The TOML file is a strict
five-line canonical subset, not a general TOML interpreter. Never insert API
keys or arbitrary paths. Pricing and runtime evidence are not synthesized.
No existing repository settings or application files are overwritten.

## 2. Complete the first callsite and pricing

Owner-approved setup is still required. Review the exact deployed commit and
the [supported Go syntax](GO_SCANNER.md). Select only a matching explicit marker
already in the committed source. If the deployed code lacks this supported
pattern, record a gap and separately review an instrumentation change; do
not invent a mapping or modify production code automatically.

```sh
aiseeu configure --callsite generate --file backend/internal/gateway/gateway.go
# Copy a reviewed catalog to .aiseeu/pricing.catalog, following PRICING.md.
aiseeu doctor
aiseeu scan
```

The sample path and callsite are illustrative; substitute the actual approved
selection. Configure validates committed files and exactly one matching marker
before replacing only the local config. No model pricing is bundled for
actual projects. The doctor validates the pinned revision, SQLite scope,
catalog syntax, source selection, and report construction, with explicit
status when no finding exists. A READY result means that a local snapshot can
be constructed; not that telemetry is complete, prices are correct, or a
finding exists.

## 3. Ingest approved local staging telemetry

```sh
aiseeu ingest serve --listen 127.0.0.1:4318
```

Configure only a separately approved staging OTLP exporter following the
[receiver contract](OTLP_RECEIVER.md), including the pinned project/revision
and explicit attempt/callsite identities. Never send raw customer prompts,
responses, images or credentials. Keep production telemetry unchanged.
AISeeU does not configure exporters automatically. Stop the receiver when
finished or restart the MCP client for a fresh immutable snapshot.

```sh
aiseeu analyze
aiseeu report --format json
aiseeu report --format markdown
```

The commands use the same deterministic report as the existing explicit
CLI, with fixed local data paths. No automatic complexity analysis, invoice
reconciliation, multi-provider discovery or total historical reconstruction.

## 4. Connect coding agents (review first)

```sh
aiseeu integrate claude
aiseeu integrate codex
```

By default these commands validate the snapshot and print a shell-quoted
registration command, without changing any client settings. To explicitly
invoke an installed official client CLI:

```sh
aiseeu integrate claude --apply
aiseeu integrate codex --apply
```

The helper first checks the client's MCP list; it refuses a matching generated
name rather than overwriting it. The name uses the project ID (normalized and
truncated) and revision prefix. Registration is an explicit local action.
Claude uses local project scope; the Codex CLI's registration is user-level,
but its command is explicitly pinned to this repository and revision. Do not
use a registered Codex server in an unrelated project session. Restart the
client and independently verify its connection. The registration command
does not request a model turn, but official clients control their own
network and authentication behavior. Review what evidence may be processed
by the chosen provider.

The server is invoked with an absolute binary path and
`aiseeu mcp serve --repo /absolute/repo/root`; it rejects a stale HEAD or
non-root repo path. `aiseeu mcp serve` works from an initialized repository.
Stdout remains MCP-only. Existing explicit argument commands remain supported.

## 5. Isolation and removal

One workspace is pinned to one committed HEAD. A changed HEAD is rejected,
not silently merged with old telemetry. Preserve/backup the previous
private workspace after stopping the receiver and client, then initialize a
fresh workspace for the new authorized revision; automated multi-revision
migration is explicitly deferred. Do not delete evidence automatically.
Use unique repositories or approved separate worktrees for independent scopes.

To disconnect, review the exact name printed by the integration command
and remove only that entry using the respective official client:
`claude mcp remove NAME -s local` or `codex mcp remove NAME`.
Then close sessions and, if desired, privately archive .aiseeu. The project
source stays unchanged. There is no automatic uninstall or destructive
cleanup. Local directories and Git executables must be trusted; bounded
Git output is not a complete process sandbox or wall-clock timeout. File
checks do not protect against a hostile process with the same user permissions.

## Acceptance

Native CI exercises initialization in an existing Git repo with spaces in
its path, detection hints, no overwrite, missing configuration, path traversal,
explicit source selection, synthetic OTLP replay, report/MCP parity, dry-run,
fake-client registration and conflict refusal, unchanged database and worktree,
and stale revision refusal. Real authenticated client model reasoning and
Archmazing staging remain approval-gated, as does public distribution.
