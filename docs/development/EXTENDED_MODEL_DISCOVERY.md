# Extended model discovery and gateway identity

This A7-01 development increment adds bounded configuration evidence to
[model intelligence](MODEL_INTELLIGENCE.md). The [offline tutorial](../alpha7/tutorial.md)
uses synthetic data. The [execution record](../alpha7/validation.md) distinguishes
local tests from hosted CI, live providers and release acceptance.

## Where discovery looks

Only `aiseeu-models.json`, `aiseeu-models.yml`, `aiseeu-models.yaml`, `litellm.json`,
`litellm.yml` and `litellm.yaml` in the repository root or its direct `config/`
directory are eligible. Discovery enumerates the pinned Git tree and reads each
regular 100644 or 100755 blob by object ID. A link or submodule at a recognized
file path counts as skipped. Other paths are outside this contract. Discovery
ignores dirty, untracked, environment and credential files as configuration
sources. Committing a supported configuration to one of these paths opts that
file into the scanner. Keep credentials out of Git.

The scanner accepts two data shapes.

* The generic schema `aiseeu.models.v1` contains only `schema` and a nonempty
  `models` list. Each item requires `provider` and `model`. Optional `modality`
  accepts `text`, `image`, `video`, `audio` or `embedding`.
* LiteLLM input requires `model_list` entries with a `model_name` and a
  `litellm_params.model` of the form `provider/model`. Optional
  `model_info.modality` follows the same vocabulary. A weight or fallbacks
  field on an entry or its parameters makes that entry ambiguous. Top-level
  `fallbacks` or `router_settings` in JSON makes every entry in that file
  ambiguous. Their contents never drive selection. Other fields, including
  endpoint and authentication settings, invalidate the document. Nested YAML
  routing policies outside the grammar also invalidate the document.

JSON uses the existing locked `serde_json` dependency. An initial bounded pass
rejects escaped strings, duplicate keys in every object, excessive depth, and
oversized tokens before constructing a JSON value. Keys use lowercase ASCII
letters, digits and underscores. YAML uses a deliberately small Rust reader
for a two-space indented block list with at most one subordinate mapping level.
Place `schema` first for generic YAML. Use LF or CRLF, ASCII, single-line values
with optional matching quotes and letters, digits or `_.-/:`. Blank lines and
whole-line comments are allowed. There are no YAML tags, anchors, imports,
includes, aliases, multiline values, interpolation or remote resolution. An
unsupported or malformed document contributes no candidates. No dependency
or license change was required.

| Budget | Maximum |
| --- | --- |
| Existing Git tree listing | 2 MiB |
| Configuration inputs per scan | 12 files of 32 KiB each |
| Each document | 32 entries |
| JSON | Depth 6, 512 counted containers, strings and commas combined, 192 bytes per string |
| YAML | 512 lines of 256 bytes each |
| Output | 128 declarations |
| Reviewed map | 8 KiB, 16 assertions |

Parsing time is bounded by those input and iteration limits with fixed nesting
and no expansion or backtracking. Alias lookup uses an ordered map. The Git
adapter requires a trusted local installation and repository. Its output budget
does not impose a wall-clock timeout on a stalled Git process.

## Meaning of each row

`discover --format json` adds `model_discovery.configuration` with schema
`aiseeu.model-configuration.v1`, the exact revision, a `references` list,
`coverage` and explicit limitations. The same object is available as
`configuration` in `models correlate`. A row identifies the relative file,
Git blob and zero-based `entry` index in its list. The evidence kind is
`committed_configuration` or `gateway_candidate`. The latter represents a
possible static target only.

| Status | Interpretation |
| --- | --- |
| `configured` | The exact case-sensitive provider and model match the reviewed registry. |
| `ambiguous` | Multiple declarations use the alias, a routing policy applies, or the gateway inventory is incomplete. Provider and model are withheld. |
| `unresolved` | The target is dynamic, unsupported or unknown. Provider and model are withheld. |
| `reviewed_custom_identity` | The private map asserts a scoped identity. The row contains a provider and one-based assertion index. The private model and digest stay hidden. |

Repeated alias checks include other files and unknown or dynamic targets.
A skipped, unsupported or unreadable gateway file can shadow any alias, so
other gateway candidates become ambiguous. Independent generic pairs are
still eligible. A changed-path-only `--since` scan lacks a whole-tree alias
inventory and therefore withholds gateway targets. The only printable alias
names are the five modality labels plus `chat`, `vision`, `default`,
`primary`, `secondary`, `assistant` and `embeddings`. Other valid names
participate in ambiguity checks but remain redacted. Alias names never establish
modality. Only explicit declaration metadata yields `declared_metadata`.
Otherwise both modality and origin remain `unknown`.

Coverage distinguishes eligible, attempted and unsupported files, skipped
entries, unresolved and ambiguous references, truncation and partial scope.
The two uncertainty counts describe emitted rows. Absence of supported
evidence cannot establish the absence of other configuration or runtime use.
The existing literal and environment-binding results keep their own limits.

## Private owner assertions

Pass `--model-map .aiseeu/model-map.json` explicitly from the initialized
project root. The option is available for `discover` including checkpoint
mode, `models correlate` after any local catalog and bindings options, and
`intelligence prepare`. It cannot be combined with live listing.
The CLI verifies the private workspace and exact project/revision, refuses a
tracked workspace and only opens this fixed local path. It rejects links,
group or public file permissions on Unix, malformed or duplicate keys, extra
fields, duplicate pairs and unsupported namespaces.

The map requires schema `aiseeu.model-map.v1`, `project`, `revision`,
`owner_reviewed: true` and `models`. Each assertion contains only `provider`
and `identity_sha256`. Providers are `openai`, `anthropic`, `google`,
`replicate`, `mistral`, `cohere` and `deepseek`. Compute lowercase SHA-256 over
the exact UTF-8 bytes of `provider/model` without trailing whitespace or a
newline. Model IDs use 1 to 128 ASCII letters, digits or `-_.:/`. URL-like
double slashes and dynamic environment prefixes are excluded. A provider
mismatch for an existing registry model cannot be overridden.

Review each ID locally and keep the map private. A digest may be guessable.
Owner review is a local assertion without authentication or signature. The
scanner never returns a raw custom ID, digest, unused mapping or private alias.
Private assertions cannot participate in public catalog or observation joins.
The local owner and filesystem remain trusted. A concurrent hostile OS writer
is outside the supported threat model.

## Correlation, checkpoints and readers

`models[].references` retains the existing literal and reviewed-binding shape.
`models[].configuration_references` holds only fully identified configured rows.
The join uses the exact provider and model. A listed catalog entry and positive
observed group rows per saved source remain distinct evidence. A source's
`saved_window` is a pair of validated RFC3339 bounds with kind
`observed_envelope` for local or Datadog activity or `closed_utc_end_exclusive`
for supported provider usage. Unsupported or unparseable windows yield `null`.
No free-form source detail, overall cost subtotal or cross-source total is
attributed to a declaration. Matches establish neither execution nor routing,
availability, entitlement, model capability or cost. Missing matches leave
usage unknown.

The [alpha.6 checkpoint](INCREMENTAL_DISCOVERY_CHECKPOINTS.md) still reuses
validated unchanged scanner results only under matching scope, path, blob and
rules. Rule digests include the new parser and vocabulary. Every scan rebuilds
configuration from current bounded blobs and revalidates any map. This avoids
retaining a stale target when another file changes, disappears or gains the
same alias. No private mapping or configuration row is cached. Checkpoint reuse
counts concern the original cacheable scanners.

Explicit `intelligence prepare --file gateway.py --apply` stores a private
`aiseeu.intelligence-snapshot.v2`. Previous v1 snapshots remain readable for
their original views. They report `not_prepared` for configuration. The new
projection has a dedicated table and coverage. Snapshot parsing checks the
fixed paths, source kind, known pairs, modality, redaction, row limits and
scope. It treats the owner's saved snapshot as an assertion. An operator must
review and prepare a replacement to change it.

The live dashboard's Intelligence view is limited to owner, admin and developer
roles. The generic discovery route also withholds configuration from viewers.
The configured project MCP adds optional `view` to `get_model_intelligence`.
Use `{"view":"configuration","offset":0,"limit":20}` for the prepared table.
The default `models` view and tool count remain unchanged. Limits are 1 to 50
rows per MCP page and 20 per dashboard page. Neither reader accepts mapping
paths or writes, activates connectors, syncs providers or starts inference.
Restart MCP after replacing a snapshot.
