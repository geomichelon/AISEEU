# Custom connector SDK — proposed public extension contract

> **Implementation update:** The Community Connector Builder development candidate now includes a constrained manifest, canonical snapshot, read-only MCP template/validation tools, explicit CLI installation and a Cloudflare analytics reference. See [current usage and limitations](CONNECTOR_BUILDER.md). The broader design below remains prospective; live validation is pending.

Status: proposed; not available as a native custom connector command yet.

AISeeU must not require a maintainer release for every new data source.
Community ships native first-party connectors and a stable,
language-neutral extension protocol. An organization can implement its own
adapter for internal metrics, billing or traces without forking core.

## Proposed first slice

- Versioned connector manifest: ID, protocol version, supported evidence
  types, required configuration and credential names, permissions and
  declared endpoint scope. No secrets in manifests.
- Explicit installation/approval scoped per project. No automatic download
  or execution from a repository or discovery result; pin the adapter's
  version/digest. Use a reviewed local executable over bounded JSON-lines
  stdio or a reviewed declarative API adapter (later).
- Read-only lifecycle: describe, validate config, collect scoped snapshot.
  An adapter is a separate process, not an unsafe in-process dynamic library.
  Core validates output, limits bytes/time/rows, checks project and revision
  scope, and refuses unknown fields and unsupported protocol versions.
- Canonical evidence types: provider-reported costs, estimated costs,
  aggregate usage, operation attempts, quality evaluations. Record units,
  interval, source identity, provenance, freshness, coverage, and
  whether values are sampled/estimated; never imply identical populations.
- Adapter secrets belong to the owner; forward only explicitly authorized
  environment variables, no inherited broad credentials. Process launch
  is not a security sandbox; document OS isolation and network policy before
  third-party execution. Never execute adapter commands via MCP.
- The same snapshot renders in CLI, dashboard and MCP with no custom
  tool required. The extension protocol is open source; third-party adapters
  can be maintained independently in any language.

Target experience (illustrative only):

```sh
aiseeu connector install ./my-adapter
aiseeu connect my-adapter
aiseeu sync my-adapter
aiseeu dashboard
```

An existing owner may already write an offline projection for the legacy
import path, or instrument OpenTelemetry; those are not an installed
custom-connector SDK. Keep first-party adapters native Rust; extract common
configuration, transport and projection validation into shared ports before
committing the public versioned contract. Test conformance, malicious
responses, timeout, scope, secret isolation and version compatibility.
