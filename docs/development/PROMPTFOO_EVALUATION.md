# Promptfoo evaluation evidence (experimental)

AISeeU ingests a customer-reviewed, completed Promptfoo EvaluateSummary v3 result grid and analyzes it locally in Rust. It does not launch Promptfoo, execute config/hooks/tests, call models, read credentials or upload outputs. Evaluation results complement production OTel observations; an evaluation cell is not a runtime attempt, and cost estimates from evaluations are never added to production billing.

## Workflow

1. With your existing Promptfoo configuration and model credentials, independently review and run the desired evaluation. Model and grader calls may incur fees. For example, in your project (not in AISeeU):

   ```sh
   promptfoo eval --output private-results.json
   ```

   Promptfoo result JSON may contain prompts, outputs, variables, config, credentials, assertion details and identifiers. Keep it private. Use a completed v3 summary, directly or under the outer `results` key, with explicit prompt/test indices, provider ID, prompt ID, outcome and failure reason. Review the exact version and schema before use; repeated/partial/conflicting grid cells are rejected.
2. Create a private manifest as illustrated by [synthetic manifest](../../examples/promptfoo/synthetic-manifest.json). Set project, revision and run ID to your own reviewed identifiers. List exactly the expected test indices and each expected promptIdx, its exact provider.id and promptId from the export, with a unique safe human-selected configuration alias. These aliases, not raw provider/prompt IDs, appear in normalized evidence. Alias describes a configuration, not necessarily a globally unique model. Only compare a complete rectangular grid with one result per configuration/test index. Other versions, assertion score scales outside 0–1, incomplete grids and duplicate cells are unsupported.
3. Normalize from the AISeeU source checkout:

   ```sh
   python3 scripts/normalize_promptfoo.py --file private-results.json \
     --manifest private-manifest.json --output private-projection.json
   ```

   Limits: 64 MiB raw JSON, 1 MiB manifest, 32 configurations, 10,000 total cells and 8 MiB projection. The output is created without overwriting. The raw file is not modified. Unknown/missing metrics remain null; raw prompts, outputs, variables, configs, error text, provider IDs and credential fields are not copied. The manifest and output still contain private project/run identifiers: do not commit them.
4. Generate an independent report:

   ```sh
   aiseeu eval promptfoo --file private-projection.json \
     --project pilot --revision rev-1 --run quality-1
   ```

   For an explicitly reviewed apples-to-apples comparison, add `--baseline baseline --confirm-equivalent-tests`. The owner must verify that the same test indices denote semantically equivalent cases, graders, thresholds, prompt conditions, sampling conditions and intended workload; matching indices do not prove this. The manifest itself is owner-supplied, not independently verified. The report never selects a winning model.

## Metric semantics

* Outcome classification is based on Promptfoo's failureReason (0 pass, 1 assertion failure, 2 error) and consistent success boolean. Pass rate includes errors in the denominator. It is reported in parts per million (ppm), truncated to integer. Score means include available non-error scores in [0,1], with a sample count.
* Response cache status is fresh, cached, or unknown. Fresh p95 (nearest rank) includes only non-error cells with explicit response.cached=false and an available latency in milliseconds converted to microseconds. Cached and unknown-cache cells are excluded from latency samples; assertion failure can still have a useful measured latency.
* Promptfoo's USD cost field is estimated, not invoiced; missing and literal zero are unknown because zero is sometimes a placeholder. Positive values are rounded per cell to millionths of USD (ties away from zero), summed with sample coverage; a positive sub-micro amount may round to zero. The result is not incurredCost, complete grader spend or actual provider invoice. No savings claim or booking into production telemetry.
* The comparison counts paired baseline-only passes and candidate-only passes over all manifest cases; errors remain nonpasses. It computes no statistical significance or generalizability. Results are one run, not a regression across revisions or an independent benchmark.
* Rust validates the projection independently, refuses scope mismatch/invalid values/duplicate or incomplete cells and prints JSON without mutating stored telemetry. Evaluation-to-code or trace linkage, cross-run regression, CI quality gates and MCP access are future increments, requiring independently verified evidence and explicit policy.

References: [Promptfoo output formats](https://www.promptfoo.dev/docs/configuration/outputs/), [evaluation result contract](https://github.com/promptfoo/promptfoo/blob/main/site/docs/configuration/reference.md), [types](https://github.com/promptfoo/promptfoo/blob/main/src/types/index.ts).

Verification: synthetic normalization and Rust end-to-end smoke testing. Authenticated live evaluation, broader versions, exact deployment identities and cost validation remain acceptance gates.
