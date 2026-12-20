# Read-only observability connectors (experimental)

AISeeU adds optional customer-funded, read-only Datadog span search and Langfuse v2 observation adapters. The optional Python 3.10+ standard-library helper performs bounded HTTPS requests only after `--fetch`; the Rust binary validates a normalized JSON envelope and imports it into an explicit, dedicated SQLite database only with `--apply`. No SaaS subscription or keys are required for the existing local OTLP workflow.

Set the vendor credentials in your local environment (Datadog `DD_API_KEY` and `DD_APP_KEY`; Langfuse `LANGFUSE_PUBLIC_KEY` and `LANGFUSE_SECRET_KEY`). Grant the minimum read permissions. Never commit the environment or the normalized export. The helper currently supports selected Datadog commercial regions and Langfuse EU/US cloud; self-hosted/custom endpoints are not accepted.

From a reviewed development checkout with Python available:

```sh
umask 077
REV=$(git -C /path/to/your/project rev-parse HEAD)
python3 scripts/export_observability.py datadog --region us --project pilot --revision "$REV" --environment staging --start 2026-01-01T00:00:00Z --end 2026-01-01T01:00:00Z --fetch > /private/path/dd.json
aiseeu import telemetry --project pilot --revision "$REV" --db /private/path/dd.sqlite --file /private/path/dd.json
aiseeu import telemetry --project pilot --revision "$REV" --db /private/path/dd.sqlite --file /private/path/dd.json --apply
```

Replace the explicit dates and paths. Use `langfuse --region eu` for Langfuse, with a separate export and database. Each store accepts exactly one source (including OTLP); different sources may overlap and are not merged. Replaying the same normalized event is idempotent; conflicting attempts are rejected atomically. Import preview validates the input, not the destination database. Apply may create a private database; use a trusted private parent directory.

The selected Datadog spans must carry explicit AISeeU attempt attributes in the span attributes object; Langfuse GENERATION observations must carry them in metadata. Flat or unambiguous nested keys are accepted. A generation or span is not necessarily an attempt: require explicit project, full revision, operation, attempt and callsite. Unknown outcome stays unknown, actual vendor charges are not imported, and no retries are inferred from trace parent relationships. Token and image usage are only mapped from the reviewed AISeeU keys. Nonmatching/invalid rows are counted as skipped, never fabricated. Query completion does not imply unsampled coverage. Datadog can return unrestricted span data transiently; Langfuse selects only core and metadata, not IO. Review exporter-side minimization before fetching. Only normalized fields are written; vendor raw IDs are hashed. No redirect, arbitrary host, automatic retries, persistent raw response, inference or remote writes. Maximum 24-hour window, 10 pages of 100 rows; a continuation at the limit requires a smaller query.

References: [Datadog span search](https://docs.datadoghq.com/api/latest/spans/search-spans/), [Langfuse public API](https://api.reference.langfuse.com/). Tests mock these API contracts; authenticated vendor compatibility, source coverage and production use remain unverified.
