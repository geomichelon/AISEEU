# Multilingual marked source-cost report (experimental)

The opt-in Tree-sitter adapter recognizes a standalone explicit `# aiseeu:callsite ID` (Python) or `// aiseeu:callsite ID` (other languages) immediately before one supported invocation. Invalid, duplicate, orphaned or ambiguous markers in an inspected file are rejected. A matching marker must be reviewed and added by the application owner; the runtime must emit the exact same ID and deployed revision.

```sh
aiseeu report source-cost --project pilot --revision "$REV" --repo /path/to/project --callsite generate --db /private/telemetry.sqlite --catalog /private/pricing.catalog --file gateway.py
```

The JSON report links the committed language, file, blob and line to observed attempts, error and unknown outcome counts, confirmed and unresolved retry links, estimated cost coverage and retry cost, nearest-rank p50/p95 latency and bounded evidence IDs. Only the selected files are checked. Exact marker equality is not proof of provider identity or of causation; the report leaves retry-policy location, actual charges and verified savings null. The existing Go-only retry-policy report and six MCP tools remain unchanged. No source edits, automatic recommendations, broad policy analysis or paid requests are made. Test real language/package patterns and validate source identity on staging before relying on this experimental report.

## Multi-callsite inventory (alpha.5 development)

For a selected set of up to 16 committed supported source files and exactly one
saved normalized runtime snapshot:

```sh
aiseeu report callsites --project pilot --revision "$REV" --repo /path/to/project \
  --db /private/telemetry.sqlite --catalog /private/pricing.catalog \
  --file gateway.py --file retry.go
```

The optional pricing catalog can be omitted: counts, errors, timeouts,
retry links and p50/p95 latency are still available; costs remain unknown.
The inventory validates all stored observations first (exact project/revision,
single source, no conflicting identities), deduplicates exact replay, then
partitions the saved attempts into exact marker matches, ambiguous marker
attempts and runtime-only attempts. A unique explicit marker and supported
unambiguous invocation in the selected files are required to associate
metrics with a committed location. Duplicate marker IDs across selected
files, or a line with more than one candidate, never receive attributed metrics.
Malformed or unavailable selected source fails closed. Unmarked candidates are
counted, and unique markers without observed attempts receive a distinct state
with null metrics, not a claim that the code was never used.

The JSON schema is `aiseeu.callsite-inventory.v1`. It includes scope, selected
files, source, counts, source blob/location, attempt/error/timeout and retry
counts, nearest-rank p50/p95, time envelope, known estimated cost subtotal,
known/unknown estimate coverage, and bounded provider/model/profile/resolution
group previews. All amounts are integer USD millionths encoded as strings;
missing cost is null. Runtime evidence IDs and group previews are limited to
32 per row; truncation is explicit. Up to 256 invocation hints and 10,000
observations are validated, with no silent truncation at input.
Unmatched/ambiguous runtime metrics appear only in a separate aggregate
without a source location. Runtime-only ID previews are bounded and may include
private identifiers; review before sharing.

This is a single-source, selected-file report, not whole-project uniqueness,
deployment attestation, provider binding, causal analysis or verified billed
costs/savings. No mutable workspace, network request or source edit is required.
Real staging acceptance, structured gateway/configuration resolution, and MCP
and dashboard presentation remain future gates.

## Evidence-backed review candidates (alpha.5 development)

```sh
aiseeu report recommendations --project pilot --revision "$REV" --repo /path/to/project \
  --db /private/telemetry.sqlite --catalog /private/pricing.catalog --file gateway.py
```

Uses the same inventory, read-only database, bounds and exact selected-file
marker checks. JSON schema: `aiseeu.recommendation-review.v1`. Candidate rules
are explicit experimental heuristics; they are not operating SLOs or
statistical confidence levels:

- Inspect confirmed retry links (at least one, even with a small sample).
- Investigate failures (at least 20 attempts, all outcomes known, at least 10%
  error or timeout).
- Investigate latency tail (at least 20 attempts, p95 >= 1000 ms, p95 >
  p50 and at least twice p50).
- Benchmark model cost (at least 20 attempts, complete estimated price coverage,
  positive estimated cost and one recorded provider/model/profile group).
  This is a request to benchmark an owner-approved alternative, not an
  assertion that a cheaper or equivalent model exists.

Order is fixed by rule above, descending observed count (retry or failure),
p95 (latency), or known subtotal (cost) within each rule, then callsite ID.
These different signals are not a common severity score. Each candidate has
the committed location, metrics, bounded callsite evidence preview and
a validation plan; the preview may not include every triggering event.
Coverage rows include missing estimates, unknown outcomes, unresolved retry
links and insufficient sample flags. Ambiguous/unobserved markers and
runtime-only attempts never receive source-linked recommendations. An empty
candidate list is not proof of health. No actual charges, verified savings,
model substitutions, provider requests or code/config changes are produced.
Benchmark quality, latency and cost under comparable inputs and owner-approved
guardrails before accepting a recommendation. MCP/dashboard exposure and real
staging validation are separate steps.

## Recommendation validation (alpha.5 development)

Save the original review JSON, then prepare an owner-reviewed paired benchmark
projection. The owner must confirm comparable inputs, scoring criteria,
workload/environment and cost-estimation basis (including all attempts), and
must review that both configurations refer to the intended callsite. No
provider requests or benchmark execution are performed by AISeeU.

```sh
aiseeu report validate-recommendation --review review.json --file benchmark.json \
  --project pilot --baseline-revision "$REV" --candidate-revision "$NEW_REV" \
  --callsite generate --rule inspect_confirmed_retries --confirm-equivalent-workload
```

Schema `aiseeu.recommendation-benchmark.v1` has exactly these keys:
`schema`, `project`, `baseline_revision`, `candidate_revision`, `callsite`,
`rule`, `review_sha256` (SHA-256 of the exact review file bytes),
`workload_sha256` (owner-recorded workload manifest digest), 
`baseline_configuration`, `candidate_configuration` (distinct safe IDs),
`estimate_basis` (one common reviewed pricing/estimation basis ID), and
`cases` (up to 5000 distinct paired cases).
Each case has exactly `case_id`, `baseline`, `candidate`; each measurement
contains the fields shown below. Numeric amounts are integer USD millionths,
latency is wall-clock milliseconds for the entire case including retries,
and failures are errors/timeouts among the recorded attempts. Quality is a
shared pass/fail criterion, not a generic model quality score; terminal error
means the overall case failed to execute. Missing fields must be explicit null
(not zero); fresh must be true for both measurements.

```json
{
  "case_id": "case-001",
  "baseline": {
    "fresh": true, "quality_pass": true, "terminal_error": false,
    "attempts": 2, "failed_attempts": 1, "confirmed_retries": 1,
    "latency_ms": 2000, "estimated_cost_usd_micros": 100
  },
  "candidate": {
    "fresh": true, "quality_pass": true, "terminal_error": false,
    "attempts": 1, "failed_attempts": 0, "confirmed_retries": 0,
    "latency_ms": 1000, "estimated_cost_usd_micros": 80
  }
}
```

A distinct matching review candidate and exact scope/digest are required.
Malformed, duplicate, mis-scoped, and oversized input fails closed. With fewer
than 20 pairs or any missing/nonfresh measurement the result is
`insufficient_evidence` and aggregates are null. Complete data must show strict
improvement on the rule's objective (retry count, failed-attempt count, case
p95, or estimated subtotal). Any loss of a previously passing quality case,
zero candidate quality passes, increasing terminal errors, failed-attempt
count or rate, retries, case p95, or estimated total cost refutes the fixed
policy. Otherwise the result is `supported_in_reviewed_benchmark`.
The policy is conservative, not a statistical significance test or adjustable
production SLA. Output contains both summary rows, signed candidate-minus-
baseline deltas, coverage, reasons and both input SHA-256 digests. The reviewed
baseline location is quoted from the supplied report, not authenticated.
Neither digest proves the measurement's truth; no production savings or
actual invoice amounts are claimed, and no changes are applied. The benchmark
producer, real Archmazing staging acceptance, independent provenance, and
MCP/dashboard surfaces remain separate gates.
