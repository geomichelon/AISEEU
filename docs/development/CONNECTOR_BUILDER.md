# Community Connector Builder — development candidate

Create integrations without modifying AISeeU or installing another MCP server. The
first version is declarative: use an HTTPS endpoint that emits the canonical snapshot
or the built-in Cloudflare AI Gateway analytics driver. An agent can help generate an
adapter for an incompatible upstream API in the developer's own project; arbitrary
code, scripts, generic OAuth, or arbitrary API mappings are not executed by AISeeU.

## Cloudflare reference

From an existing Git project, run:

```sh
aiseeu init
aiseeu connect cloudflare
aiseeu sync cloudflare
aiseeu dashboard
aiseeu integrate claude --apply
# Or: aiseeu integrate codex --apply
```

The wizard requests your Cloudflare account ID, authorized AI Gateway ID, closed UTC
hour window (1–24), and explicit approval. Set CLOUDFLARE_API_TOKEN through your
existing secure environment mechanism; use the narrowest read-only account analytics
permission allowed by Cloudflare and an authorized account. Do not paste tokens into
agent conversations or manifests. The GraphQL query is fixed and read-only, scoped
to one account/gateway/window. Only sampled counts and estimated USD cost grouped
by provider/model are projected. Latency, failures and tokens remain unknown; no
raw prompts, responses, invoices or source-code attribution. Live authorization,
actual schema/filter compatibility and coverage must be checked in staging before release.
See [Cloudflare contract](CLOUDFLARE_CONNECTOR.md).

## Create a custom connector with Claude Code or Codex

After registering the existing project MCP, ask:

> Use AISeeU Connector Builder to create a connector named custom-northstar for
> our approved metrics endpoint. Discover the contract, generate a manifest,
> validate it and test with a synthetic snapshot. Do not install or contact the
> endpoint until I approve. Show me the endpoint, scope and permissions.

The agent uses get_connector_schema, discover_connector, generate_connector_template,
validate_connector, test_connector and get_connector_status. These tools can generate
and test JSON values in memory only. The coding agent may save the reviewed draft using
its own editor. The developer explicitly installs and syncs:

```sh
aiseeu connector install manifest.json
aiseeu connector install manifest.json --apply
aiseeu connect custom-northstar
aiseeu sync custom-northstar
aiseeu dashboard
```

No separate MCP registration is needed; restart the existing MCP after sync. The
developer may also generate a draft using `aiseeu connector template custom-northstar https-json`
and view the public schema with `aiseeu connector schema`. The endpoint must return
the canonical snapshot, including the exact connector, project, Git revision,
start_ms and end_ms from the GET query. A credential may be referenced by a dedicated
AISEEU_CUSTOM_*_TOKEN environment variable; never include secret values. The endpoint
must be HTTPS with an explicit DNS hostname/path; redirects are disabled. The owner
must trust the endpoint and its DNS/network, not treat this as a sandbox. Registration
is immutable and revision-pinned in the private local workspace (up to 32 connectors).
A changed scope or manifest fails closed; reconfiguration lifecycle is a future feature.
An offline conformance fixture can be stored with
`aiseeu connector ingest custom-northstar snapshot.json --apply`; its measurements are
source-declared, not independently verified.

## Validation

Rust unit tests exercise schema rejection and fixed Cloudflare projection. The
integration test exercises dry-run, explicit approval, duplicate registration,
fixture import, unsupported metrics rejection, local analysis and MCP. No live API,
secret or inference call is required for these tests. GitHub CI, authenticated
Cloudflare staging and real Claude/Codex turns are distinct release gates.
