# Offline quality and regression gates (A6-03)

This alpha.6 development increment compares two existing, independently validated,
owner-reviewed Promptfoo v1 projections. It never runs Promptfoo/config/hooks,
loads model credentials, calls providers, changes telemetry or publishes CI actions.
The published alpha.5 package and version remain unchanged.

```sh
aiseeu eval gate --baseline baseline.json --candidate candidate.json \
  --manifest comparison.json --policy policy.json \
  --confirm-equivalent-workload --format json
```

`--format text` renders the same decision. Results use
`aiseeu.quality-gate-report.v1`. Exit codes and precedence are:

| Status | Code | Meaning |
|---|---:|---|
| invalid_input | 3 | Invalid policy/schema/scope/numbers/identities, unsupported fields, incomplete pairing or missing review acknowledgement. Validates before policy decisions. |
| failed | 1 | At least one known comparable threshold violation; other missing evidence remains in its metric row. |
| insufficient_evidence | 2 | No known violation, but required samples/coverage are absent. |
| passed | 0 | Every enabled requirement and inclusive threshold is satisfied. Equivalence can pass without strict improvement. |

Invalid CLI arguments and malformed/unavailable files also return a sanitized
versioned `invalid_input` JSON result (or text when explicitly selected). No raw
JSON error excerpt, path, prompt or provider error is echoed. Input files remain
unchanged. Inputs must be regular non-symlink files; this is a trusted local-file
interface, not a race-free filesystem sandbox or remote authorization mechanism.

## Inputs and review boundary

Produce each projection with the existing [Promptfoo workflow](PROMPTFOO_EVALUATION.md).
The gate independently validates both full grids, even configurations not selected
for comparison. Each projection is bounded to 8 MiB, 32 configurations and 10,000
cells. Scope identifiers use existing `Scope`/identifier grammar (1–128 ASCII
letters/digits/`._-`), including revision aliases. A Git SHA is not independently
attested. Baseline and candidate must have distinct `(revision, run_id)` identities.
The same configuration alias is permitted across distinct runs.

The manifest is at most 4 MiB and has exactly these fields:

```json
{
  "schema": "aiseeu.quality-gate-manifest.v1",
  "project": "pilot",
  "baseline": {
    "revision": "rev-baseline", "run_id": "baseline", "configuration": "reviewed-config",
    "projection_sha256": "<64 lowercase hexadecimal characters>",
    "test_conditions_sha256": "<64 lowercase hexadecimal characters>",
    "grade_conditions_sha256": "<64 lowercase hexadecimal characters>",
    "sampling_conditions_sha256": "<64 lowercase hexadecimal characters>"
  },
  "candidate": {
    "revision": "rev-candidate", "run_id": "candidate", "configuration": "reviewed-config",
    "projection_sha256": "<64 lowercase hexadecimal characters>",
    "test_conditions_sha256": "<same reviewed test conditions digest>",
    "grade_conditions_sha256": "<same reviewed grade conditions digest>",
    "sampling_conditions_sha256": "<same reviewed sampling conditions digest>"
  },
  "owner_reviewed_equivalence": true,
  "estimate_basis": "reviewed-price-v1",
  "pairs": [{"case_id": "case-001", "baseline_test_idx": 0, "candidate_test_idx": 7}]
}
```

Placeholders above describe required digests; they are not valid input values.
`projection_sha256` hashes exact file bytes. The other digests bind the owner's
reviewed test inputs/conditions, pass/fail graders and thresholds, and sampling
conditions/environment. These three digests must match across runs. No raw test
text, answers, grader prompt, configuration/provider IDs or secrets enter the
manifest. A digest binds bytes, not measurement truth, semantic equivalence,
provenance or the identity of a human reviewer. Both the manifest acknowledgement
and explicit CLI acknowledgement are required; neither is authentication.

Every case ID and each side's index must be unique. Pairing is bijective over all
test indices of both projections; omitted/extra/unpaired cases are invalid input,
not missing numeric evidence. Indices may differ between runs. Equal indices alone
do not establish equivalence. The owner must independently review that aliases,
conditions, test identities and estimation basis describe the intended workloads.

Unknown JSON fields and duplicate JSON keys (including escaped-equivalent keys)
are rejected; raw source exports are not accepted. Identifiers and evidence
references can still reveal customer information: review before sharing.

## Policy v1

No production SLA or financial threshold is supplied by AISeeU. The owner provides
all thresholds explicitly. Policy input is bounded to 64 KiB, with exactly:

```json
{
  "schema": "aiseeu.quality-gate-policy.v1", "id": "owner-policy", "version": 1,
  "minimum_cases": 20,
  "minimum_candidate_success_ppm": 900000,
  "maximum_success_drop_ppm": 50000,
  "latency_p95_us": {
    "minimum_pairs": 20, "minimum_coverage_ppm": 1000000,
    "maximum_increase_ppm": 100000, "maximum_candidate": null
  },
  "paired_estimated_cost_subtotal_micros": {
    "minimum_pairs": 20, "minimum_coverage_ppm": 1000000,
    "maximum_increase_ppm": 0, "maximum_candidate": null
  }
}
```

These are illustrative, owner-replaceable values. `null` for an entire latency or
cost policy explicitly disables that metric; it makes no claim that the disabled
metric was validated. Success remains enabled. `maximum_candidate: null` disables
only its absolute upper limit; the relative upper limit remains enabled.

`minimum_cases`/`minimum_pairs` are 1–10,000. Success and coverage ppm are
0–1,000,000. Other integer policy values are nonnegative and at most i64::MAX;
fractional, boolean, negative, malformed, unsupported or oversized numeric input
is invalid. Unsupported policy versions/metrics are invalid. All boundaries are
inclusive: equality passes. A success measurement below minimum cases remains
insufficient unless its fully known observed rate already violates a threshold;
that known violation fails and reports `insufficient_cases` separately.

## Metric and numeric semantics

- **Success:** pass count divided by all paired cases, including assertion failures
  and evaluation errors. Display is ppm truncated to integer; threshold checks use
  checked cross multiplication of counts. Maximum drop is baseline success minus
  candidate success in ppm points, not relative percent. Grade scores are not
  success rates and do not supply missing outcomes.
- **Latency:** nearest-rank p95 of the same eligible pairs on both sides. Both cells
  must be explicitly fresh, non-error and have known latency. Assertion failures
  can supply latency. Cached and unknown-cache values are excluded; fresh means
  response cache status, not a temporal freshness/TTL guarantee. Latency is
  microseconds, at most 86,400,000,000 per cell. Rank is `ceil(0.95*N)`.
- **Cost:** subtotal of the exact same pairs with known estimates on both sides,
  including known error-cell estimates. It is not a whole-workload cost when
  coverage is partial. No extrapolation or addition to production billing occurs.
  Cost units are USD millionths, at most 1,000,000,000,000 per cell. The reviewed
  common estimate basis must account for comparable sampling and pricing meaning;
  it does not prove grader spend, provider invoices or all upstream costs.
- **Coverage:** eligible paired samples divided by all manifest pairs, with counts
  and ppm shown. Each enabled metric's sample/coverage minima apply to its own
  comparable cohort. A metric below these minima is insufficient, not a known
  comparable regression merely because a partial value is high. A different known
  violation still fails the overall gate.
- **Relative upper limits:** `candidate*1,000,000 <= baseline*(1,000,000+maximum_increase_ppm)`.
  No division by a zero baseline occurs: a known zero baseline permits zero under
  a finite relative upper limit; a positive candidate violates it. Absolute limits
  use the metric's declared units and cohort. Cost limits on partial paired
  subtotals are not full-run budgets.
- **Unknown versus zero:** missing measurements remain null. Promptfoo literal-zero
  source cost is normalized to unknown; a positive sub-micro amount that rounds to
  zero is a valid known `Some(0)` and remains known. The gate never reapplies a
  blanket zero-to-unknown rule to normalized evidence.
- **Arithmetic:** integer bounds and checked sums/products/ranks; no f64 metrics.
  Signed candidate-minus-baseline deltas use i128. Report metric values/deltas are
  decimal strings (or null), preserving exact amounts for JSON clients.

Metric rows contain baseline, candidate, delta, unit, coverage, status and reasons.
Up to 32 sorted eligible case IDs reference the corresponding manifest pairs;
truncation is explicit. Global run refs and manifest/policy byte hashes bind these
references. Input order does not change the engine decision. Byte-level input
hashes intentionally change if source JSON is reformatted.

## Acceptance and integration

The seven scenarios in `origin/docs/alpha6-agent-handoff:docs/alpha6/features/A6-03.feature`
are implemented as executable synthetic Rust tests and CLI smoke cases:

| Scenario | Rust integration test / CLI assertion |
|---|---|
| Quality regression | `a603_01_*`: 88% fails 90%, exact 90% passes. |
| Comparable measurements | `a603_02_*`: equivalence passes; shuffled evidence yields same decision. |
| Missing evidence | `a603_03_*`: mandatory missing values stay null and insufficient. |
| Incompatible/unreviewed workloads | `a603_04_*`: scope, conditions, acknowledgement and complete pairing. |
| Fresh latency / estimates | `a603_05_*`: joint fresh cohort, cache exclusion and paired estimate coverage. |
| Known failure plus missing metric | `a603_06_*`: quality failure wins; missing latency remains visible. |
| Invalid/duplicate evidence | `a603_07_*`: invalid numbers/overflow bounds/duplicate identities reject. |

`tests/smoke_quality_gates.py` also verifies actual exit codes, JSON/text output,
no input mutation, strict JSON keys/schema, unsupported input and private-string
non-disclosure. Existing Promptfoo normalization/report and recommendation
validation semantics remain unchanged. The root integrator owns central module
exports, CLI dispatch/help and combined workflow integration; no MCP/dashboard,
role policy, Cargo dependency, version, distribution or Homebrew change is needed.

Synthetic tests establish deterministic contract behavior, not real evaluation
truth, authenticated reviewer identity, statistical generalizability, causal
performance changes, billed amounts, verified savings or release readiness.
Real evaluations remain independently produced/reviewed and separately authorized.

## Executed local verification

Verified on macOS ARM64 with the pinned Rust/cargo 1.89.0, from alpha.5 base
`1dbae8c270597ab067c9d39fba9010bc9650448a` plus this feature delta:

| Check | Observed result |
|---|---|
| Targeted `cargo test --locked -p aiseeu-application --test quality_gates` | 10 passed, zero failures/ignored. |
| `cargo check --locked -p aiseeu-cli` and `cargo build --locked -p aiseeu-cli` | PASS. |
| `cargo test --locked --workspace --quiet` after shared wiring/lint fix | 110 passed, zero failures/ignored. |
| `cargo fmt --all -- --check` | PASS after mechanically formatting the root-provided CLI wiring. Initial formatting-only failure preserved here. |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | PASS after root's mechanical fix of pre-existing macOS `credentials.rs` nested-if lint. Credential policy unchanged; no lint suppression. |
| `tests/smoke_quality_gates.py` | 35 synthetic CLI invocations passed, all seven acceptance scenarios plus schema/version, remapped indices, zero baseline, privacy and input immutability. |
| `tests/smoke_promptfoo.py` | Existing normalization and Rust comparative report checks passed. |
| `tests/smoke_source_cost.py` | Existing synthetic OTLP/source-cost/recommendation checks passed with an authorized temporary loopback listener. Initial sandbox attempt failed receiver readiness; rerun with local loopback permission passed. |
| `git diff --check` | PASS. |

Builds used `CARGO_TARGET_DIR=/private/tmp/aiseeu-alpha6-target-a603`,
`CARGO_BUILD_JOBS=2`, and (after the first small domain test) the low-disk settings
`CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0`.
The target directory was approximately 650 MiB after the local gates. No other
agent's cache was removed. Smoke commands set
`AISEEU_TEST_BINARY=/private/tmp/aiseeu-alpha6-target-a603/debug/aiseeu` and
`PYTHONDONTWRITEBYTECODE=1`.

The root-provided functional CI matrix checks Ubuntu 22.04 x86-64 and macOS 15
ARM64 with Rust 1.89.0; the new gate smoke is added to both. Remote CI results
must be checked on the exact draft PR SHA. They are not claimed by these local
results. No live evaluation, model call, customer credential, production data,
release, binary distribution, notarization or Homebrew acceptance was performed.

### Functional CI infrastructure correction

The coordinator confirmed an initial Ubuntu 22.04 functional-matrix failure on
PR #36: its default Python 3.10 lacks `hashlib.file_digest`, required by an existing
offline notarization-evidence test. This is a shared workflow/runtime failure,
not an observed A6-03 Rust gate regression; A6-03 used the same unpinned Python
setup. The coordinator verified the logs and added the repository's existing
pinned `actions/setup-python` action to select Python 3.12 on both matrix hosts.
Coordinator-run actionlint checks passed for all three alpha.6 branches.

This follow-up changes only the workflow and this execution record. The Rust
source tree and previously passing local gates are unchanged, so they were not
rerun for this infrastructure-only correction. Exact-head remote CI reruns are
pending and must be checked before acceptance. The offline notarization tests,
distribution workflows, version and publication state were not changed.
