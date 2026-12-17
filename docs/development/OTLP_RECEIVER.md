# Experimental OTLP/HTTP receiver

This is a development-only v0.1 increment, not a production-ready collector or a complete finding pipeline. It receives uncompressed OTLP/HTTP protobuf traces on loopback and imports a strict subset of attempt spans into bounded volatile memory or optional local SQLite. It does not intercept model calls. No provider keys, cloud account, inference or paid observability platform are required.

## Run

```sh
cargo run --locked -p aiseeu-cli -- ingest serve --project pilot --revision rev-1 --listen 127.0.0.1:4318
# In a second terminal:
curl http://127.0.0.1:4318/health
```

The endpoint is `POST /v1/traces` with `Content-Type: application/x-protobuf`. Configure the application's existing trace exporter for OTLP/HTTP protobuf (uncompressed) and explicitly set the required per-attempt span attributes. Do not redirect a production exporter to this alpha receiver: the store is bounded and the transport is not production-hardened. An existing collector can optionally fan out approved staging data. Keep the existing collector active; choose an unused port. A container's loopback is not the host's loopback.

## Narrow mapping contract

Each supported span represents **one model-provider attempt** (not an arbitrary chain or operation). The exporter must emit these span attributes; resource attributes are currently ignored. Use pseudonymous low-cardinality identifiers and an exact deployed revision. Required identifiers are 1–128 ASCII alphanumeric characters, dots, underscores or hyphens; keep actual content, secrets and personal data out of identifiers and instrumentation. Unsupported span schemas, ambiguous duplicate keys or invalid types are rejected, not guessed.

| Span attribute | Type | Meaning |
|---|---|---|
| `aiseeu.project_id` | string | Must match configured project |
| `aiseeu.revision` | string | Must match configured deployment revision |
| `aiseeu.operation_id` | string | Logical operation ID |
| `aiseeu.attempt_id` | string | Unique attempt ID in configured scope |
| `aiseeu.callsite` | string | Stable explicit callsite ID, not a source location |
| `aiseeu.retry_of_attempt_id` | optional string | Prior attempt ID, never inferred |
| `aiseeu.outcome` | optional string | success, timeout or error; must agree with OTLP status if present |
| `gen_ai.provider.name` | optional string | Provider, narrow identifier subset |
| `gen_ai.request.model` | optional string | Requested model, narrow identifier subset |
| `gen_ai.usage.input_tokens`, `gen_ai.usage.output_tokens` | optional nonnegative integer | Observed token counts |
| `aiseeu.pricing_profile` | optional string | Explicit reviewed billing profile; required for pricing |
| `aiseeu.usage.image_resolution` | optional string | Billing resolution bucket |
| `aiseeu.usage.output_images` | optional nonnegative integer | Observed billed-unit image count |
| `aiseeu.usage.output_text_tokens` | optional nonnegative integer | Disjoint text/thinking count for image mode |

Trace and span IDs must be nonzero and valid binary lengths. Timestamp resolution is milliseconds in the normalized foundation; sub-ms ordering is not reliable for retry correlation. OTLP status UNSET without explicit outcome remains unknown. Provider/model variants containing punctuation outside the supported subset are rejected for now. Ingestion never accepts or writes cost attributes. Optional usage metadata can be priced later with the local [catalog](PRICING.md); unsupported or missing usage remains unknown. Source scanning and billing reconciliation are later increments.

## Transport and retention

- Only loopback addresses; no TLS/auth in this development-only transport. Other local processes can reach it. Use a trusted development host, no public or container-bridge binding.
- Maximum 1 MiB request, 1,024 spans, four active request bodies, five-second body-read deadline and 10,000 unique observations per selected store. No raw prompts, responses, span names, status messages, arbitrary attributes, events, resource data or links are retained by this adapter. Raw request bytes exist transiently during parsing; privacy requires exporter-side minimization as well.
- HTTP 200 with OTLP partial-success count for invalid/unsupported spans; exact replay is idempotent. Conflicts or capacity rejection append nothing. Unsupported encoding/media (including gzip/JSON) returns 415; malformed protobuf returns 400; oversized body returns 413; busy/full/unavailable returns 429/503. No retry-after guarantee.
- HTTP success acknowledges acceptance by the selected store. Memory is cleared at exit; SQLite acknowledges after transaction commit and survives restart. A full SQLite store requires an explicit new database or a reviewed retention workflow (not yet implemented); no silent eviction. Health shows storage mode and normalized unique attempts only, not total traces or spend. A scoped internal runtime snapshot port is available; no external report/query API exists yet. See [SQLite storage](SQLITE_STORAGE.md).
- No arbitrary data sent to a remote service; no production request blocking. Exporter fail-open behavior belongs to the application and must be checked in the pilot.

The receiver uses upstream generated OTLP protobuf types and a maintained HTTP stack, isolated from the domain. Versions and feature flags are pinned/reviewed through Cargo.lock. The current incremental supported subset is not a claim of full OTLP conformance (no gzip, gRPC, JSON, metrics, logs, enterprise security or multi-source processing).

## Validation and next

Tests exercise generated protobuf payloads, redaction, invalid scope/identity, explicit retry metadata, partial responses, idempotency, capacity, oversized requests and non-loopback refusal. Next: validate actual Archmazing exporter compatibility and approved source metadata; validate SQLite persistence and query port in the pilot, implement versioned model pricing, source scanning and correlation. Keep the initial synthetic demo intact.
