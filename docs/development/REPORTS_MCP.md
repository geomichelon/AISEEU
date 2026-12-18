# Structured reports and local MCP (alpha)

The same read-only snapshot is used by the JSON/Markdown report adapter and the experimental MCP stdio adapter. It reads one explicitly configured project, full committed revision, callsite, SQLite file, user-reviewed price catalog, and selected committed Go files. No caller can change these paths, scope, catalog, or source selection through MCP. The snapshot is fixed when the process starts; rerun the command or restart the MCP session to refresh. No provider API key, AI call, network server, remote connector, mutation or source upload is needed.

## Reports

```sh
REV=$(git -C /path/to/repo rev-parse HEAD)
cargo run --locked -p aiseeu-cli -- report retry-cost --project pilot --revision "$REV" --repo /path/to/repo --callsite generate --db .aiseeu/pilot.sqlite --catalog examples/pricing/synthetic.catalog --format json --file internal/gateway.go
# Change --format json to --format markdown for the same fields.
```

Schema `aiseeu.retry-cost.v1`: project/revision, rule, callsite, status (finding, missing_marker, ambiguous_marker, incomplete_pattern, no_observations), selected-file coverage, catalog/version/provenance/validity, snapshot, finding or null, limitations. Monetary micro-USD values and potentially large timestamps are decimal strings or null, never floating-point; attempt counts are bounded integers. No billing or savings claims. Finding ID `retry-cost` is local to a configured snapshot, not globally unique. Runtime evidence preview includes at most 100 IDs; MCP provides paginated access and one event lookup. Markdown is a human-readable summary of that same structured report, not a separate calculation. No raw prompts, responses, code snippets or credentials. Identifiers and paths may still be sensitive; review before sharing reports or connecting a client.

## Configured project shortcut

See [Existing-project onboarding](ONBOARDING.md) for `aiseeu init`, `doctor`, `configure`, configured reports, `mcp serve --repo /absolute/repo/root` and `integrate claude|codex [--apply]`. This pins a private workspace to one committed revision and does not silently discover runtime data or prices. The explicit commands below remain supported.

## MCP configuration

Build an installed binary first: `cargo build --release --locked -p aiseeu-cli`. Use absolute paths, a full deployed revision and authorized files. Example shell template (replace all placeholders and validate the corresponding runtime DB first):

```sh
codex mcp add aiseeu -- /absolute/path/aiseeu mcp serve --project pilot --revision FULL_COMMIT_SHA --repo /absolute/path/repo --callsite generate --db /absolute/path/pilot.sqlite --catalog /absolute/path/prices.catalog --file internal/gateway.go
claude mcp add --transport stdio --scope local aiseeu -- /absolute/path/aiseeu mcp serve --project pilot --revision FULL_COMMIT_SHA --repo /absolute/path/repo --callsite generate --db /absolute/path/pilot.sqlite --catalog /absolute/path/prices.catalog --file internal/gateway.go
```

See [Codex MCP configuration](https://developers.openai.com/codex/mcp) and [Claude Code MCP configuration](https://code.claude.com/docs/en/mcp). These client commands are documented configuration examples, not a claim of live client-session validation. Only authorize data that may be sent to the client's model under its policies; local server transport does not guarantee local model processing. Never inject API keys or raw prompts into identifiers.

### Read-only tools
- `list_findings`: zero or one scoped finding plus status.
- `get_finding`: finding by local ID.
- `list_evidence`: 100 IDs per page with next offset.
- `get_evidence`: allowlisted metadata and estimate status for one ID within that finding.
- `get_project_health`: configured scope, coverage, snapshot status.
- `get_report`: JSON text or Markdown text, same as CLI.

Transport implements a narrow JSON-RPC/MCP stdio subset (initialization, initialized notification, ping, tools/list, tools/call, EOF shutdown), negotiating supported protocol versions including 2025-11-25. No HTTP, auth, remote access, resources, prompts, tasks, sampling, cancellation of background work or dynamic tools. Input lines bounded at 64 KiB; malformed messages return protocol errors, oversized or unterminated requests close the process. No arbitrary commands, file/path arguments or out-of-finding event retrieval; stdin/stdout protocol only, stderr for startup/framing errors. Use only with a trusted local OS account. Snapshot building is synchronous and bounded by existing storage/parser limits. The core protocol test uses a synthetic subprocess fixture. A separate [official CLI acceptance suite](OFFICIAL_MCP_ACCEPTANCE.md) tests actual client transport without model turns; authenticated agent acceptance remains separate. See [MCP lifecycle](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle), [stdio](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) and [tools](https://modelcontextprotocol.io/specification/2025-11-25/server/tools).

## Verification

The golden test generates real OTLP protobuf traces into an isolated SQLite DB for a synthetic Git commit, asserts report parity and MCP negotiation, tool listing, scoped evidence, invalid arguments, unknown tools, malformed/oversized frames, stable DB bytes and dirty checkout isolation. No real provider data. Authenticated client-session tests, approved Archmazing staging workload and broader security review remain release gates.
