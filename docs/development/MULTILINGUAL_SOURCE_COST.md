# Multilingual marked source-cost report (experimental)

The opt-in Tree-sitter adapter recognizes a standalone explicit `# aiseeu:callsite ID` (Python) or `// aiseeu:callsite ID` (other languages) immediately before one supported invocation. Invalid, duplicate, orphaned or ambiguous markers in an inspected file are rejected. A matching marker must be reviewed and added by the application owner; the runtime must emit the exact same ID and deployed revision.

```sh
aiseeu report source-cost --project pilot --revision "$REV" --repo /path/to/project --callsite generate --db /private/telemetry.sqlite --catalog /private/pricing.catalog --file gateway.py
```

The JSON report links the committed language, file, blob and line to observed attempts, error and unknown outcome counts, confirmed and unresolved retry links, estimated cost coverage and retry cost, nearest-rank p50/p95 latency and bounded evidence IDs. Only the selected files are checked. Exact marker equality is not proof of provider identity or of causation; the report leaves retry-policy location, actual charges and verified savings null. The existing Go-only retry-policy report and six MCP tools remain unchanged. No source edits, automatic recommendations, broad policy analysis or paid requests are made. Test real language/package patterns and validate source identity on staging before relying on this experimental report.
