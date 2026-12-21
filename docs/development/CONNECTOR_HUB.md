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
