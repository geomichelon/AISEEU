# Universal Connector Engine — alpha.3 development

The `https-json-map` driver consumes event-shaped JSON APIs directly without
a backend adapter. Native connectors and canonical `https-json` remain compatible.

## Local preview (no API or credentials)

```sh
aiseeu connector template custom-media https-json-map > manifest.json
# Edit the endpoint, approved remote scope, query parameter names and JSON pointers.
aiseeu connector validate manifest.json
aiseeu connector preview manifest.json sample.json
```

Use a synthetic or redacted sample envelope:
```json
{"start_ms":3600000,"end_ms":7200000,"pages":[{"data":[{"id":"event-1","project":"your-project","created_ms":4000000,"model":"image-model","status":"succeeded","latency_ms":250}]}]}
```

The template includes all allowed fields. Set optional paths to null for unavailable
metrics; input/output prompt content is never required. For each event the scope,
timestamp, ID and model must be present and valid; IDs must be unique across all pages.
One record must represent one event. Invalid scope/window, duplicate IDs, malformed
metrics and overflow reject the batch. A missing or unclassified measurement makes
the corresponding group metric unknown, not zero. No model quality or cost savings
are inferred. The timestamp is integer Unix milliseconds; numeric metrics must be
nonnegative integer values in the named unit. Cost is supplied by the source in
USD millionths, not an invoice or automatic pricing calculation.

For cursor pagination configure `pagination` as
`{"cursor":"/next_cursor","parameter":"cursor","max_pages":3}`.
Every page must contain this cursor field, and the last must return null. The
engine uses the approved endpoint only, no redirects, no next URLs, at most five
pages, 5,000 events, 999 model groups, and 8 MiB total response. GET parameters
are configurable scope/start/end and cursor names. This first implementation
does not support offset pagination, arbitrary expressions, POST, nested arrays
inside a record, RFC3339 timestamps or unscoped APIs. Never map prompts,
credentials or output content; pointers are deliberately restricted.

## Authorize and collect

```sh
aiseeu connector install manifest.json
aiseeu connector install manifest.json --apply
aiseeu connector test custom-media
aiseeu sync custom-media
aiseeu connector hub
aiseeu dashboard
```

Installation is a dry run unless explicitly applied. Test checks local registration
and credentials only; sync is the explicit live read, using an approved TLS endpoint.
The owner must establish the endpoint and remote project scope; AISeeU does not
independently prove attribution. Raw pages, cursors and event IDs are never persisted
by this driver. Only allowlisted aggregates, the locally approved manifest and scope
are saved. A source may return sensitive data in memory; use a metadata-only endpoint
whenever possible. No query or raw provider body is printed. Source completeness
remains unknown. For offline evidence, use `aiseeu connector ingest-sample custom-media sample.json --apply`
after installing; this is owner-supplied sample evidence, not a verified provider response.

MCP tools `get_connector_schema`, `generate_connector_template`, `validate_connector`,
`preview_connector_mapping` and `get_connector_hub` enable read-only assistance.
Only use synthetic or redacted data with an agent. The MCP server never installs or
syncs sources. Restart the server after syncing to view new snapshots.

## Snapshot history

Run `aiseeu connector history custom-media` for the latest 50 matching local
builder snapshots, their windows, origin and model-group counts. Each snapshot
is revalidated against the approved manifest and current revision. Overlapping
windows are never summed, invalid snapshots are counted separately, and older
entries are explicitly marked truncated. Native connector history and automatic
checkpoints are not included in this increment.

## Multimodal evidence

Snapshot v2 adds optional integer counters `output_images`, `output_video_ms`,
`output_audio_ms`, and `compute_ms`; all are nullable. v1 remains unchanged.
The mapped driver does not estimate quantities from content, charge units from
media length, or prices without evidence. Existing Replicate native evidence keeps
its independent timing and lifecycle metrics.

## Credential lookup

Environment variables remain supported. On macOS, optionally create a generic
password in Keychain Access named `org.aiseeu.credentials.AISEEU_CUSTOM_MEDIA_TOKEN`
with account `aiseeu`. Use that variable name (not its value) in the manifest.
Run the CLI with `AISEEU_KEYCHAIN=1` to allow a Keychain lookup when the environment
value is absent. Existing provider names work the same way. The keychain may prompt
for permission; no keychain access occurs on dashboard or MCP reads. No automatic
secret creation, storage in Git, or Linux Keychain integration.

## Incremental discovery

```sh
aiseeu discover --since FULL_ANCESTOR_COMMIT --format json
```

Compares the ancestor against committed HEAD and inspects only changed paths that
still exist. Deleted paths are not scanned; reports are explicitly partial and
never select a callsite automatically. No local source changes, history fetching
or automatic checkpointing. Ordinary discovery remains unchanged.
