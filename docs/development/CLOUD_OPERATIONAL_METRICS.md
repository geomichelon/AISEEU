# Cloud operational metrics (experimental)

This review increment accepts owner-reviewed, offline AWS CloudWatch (Amazon Bedrock)
and Azure Monitor (Azure OpenAI) aggregate metric snapshots. It is a read-only
command, independent of application telemetry, billing and MCP; it requests no credentials
and makes no network calls. The customer performs the provider query using their own
credentials and is responsible for cloud query charges and export access.

## Scope and coverage

Copy the synthetic manifests in [examples/cloud-metrics](../../examples/cloud-metrics/)
to a private directory. Replace the project, full Git revision, source account/region
or Cognitive Services ARM resource, model/deployment, and UTC start/end with reviewed
values for a single workload. The interval must be minute-aligned, at most 24 hours,
with start inclusive and end exclusive. Select a window where 60-second metrics are
available. The manifest is an owner attestation, not cryptographic proof of the query
or of the association of provider activity with a particular code revision.

### AWS CloudWatch

Generate the required exact ModelId-only query definitions:

```sh
python3 scripts/normalize_cloud_metrics.py --manifest private-aws-manifest.json \
  --write-aws-queries --output private-queries.json
aws sts get-caller-identity
aws cloudwatch get-metric-data --metric-data-queries file://private-queries.json \
  --start-time "$START" --end-time "$END" --region "$REGION" \
  --no-paginate --output json > private-aws.json
python3 scripts/normalize_cloud_metrics.py --manifest private-aws-manifest.json \
  --file private-aws.json --confirm-reviewed-query --output private-aws-projection.json
aiseeu metrics cloud --file private-aws-projection.json --project "$PROJECT" \
  --revision "$REV" --source aws --scope "$ACCOUNT/$REGION" --target "$MODEL"
```

Set these shell variables to the manifest values first. Verify the caller account, region,
query definitions, time window, complete result and any missing series before attesting.
The adapter rejects continuation tokens, diagnostics, incomplete query statuses,
misaligned or duplicate points. It sums Invocations, InvocationClientErrors,
InvocationServerErrors, InvocationThrottles, InputTokenCount and OutputTokenCount;
InvocationLatency uses Maximum (milliseconds converted to integer microseconds).
ModelId-dimensioned errors can omit calls whose model is unknown. Throttling is not
an invocation count, and these metrics cannot reconstruct individual attempts or retries.

### Azure Monitor

Use the Azure Monitor Metrics List REST endpoint on the selected resource:
`{resource}/providers/Microsoft.Insights/metrics?api-version=2023-10-01`.
Query parameter values must be URL encoded. Use
`metricnamespace=Microsoft.CognitiveServices/accounts`, the exact manifest
`timespan=START/END`, `interval=PT1M`, `AutoAdjustTimegrain=false`,
`ValidateDimensions=true`, and `$filter=ModelDeploymentName eq 'DEPLOYMENT'`.
Retrieve two raw REST JSON responses (e.g. using an authorized Azure CLI session with
`az rest --method get --url "$REVIEWED_URL"`):

- `metricnames=AzureOpenAIRequests,ProcessedPromptTokens,GeneratedTokens`,
  `aggregation=Total`, saved as private-azure-counts.json.
- `metricnames=AzureOpenAITTLTInMS`, `aggregation=Maximum`, saved as private-azure-latency.json.

Verify resource identity, deployment dimension, timespan, interval and returned
metric names. Do not combine different dimension series or deployments.

```sh
python3 scripts/normalize_cloud_metrics.py --manifest private-azure-manifest.json \
  --file private-azure-counts.json --latency-file private-azure-latency.json \
  --confirm-reviewed-query --output private-azure-projection.json
aiseeu metrics cloud --file private-azure-projection.json --project "$PROJECT" \
  --revision "$REV" --source azure --scope "$RESOURCE_LOWERCASE" --target "$DEPLOYMENT"
```

Azure's request count is not a success/error breakdown. Time to last token (TTLT)
is not identical to Bedrock invocation latency. Availability depends on the provider,
model, deployment and metric dimensions; unsupported metrics are not inferred.

## Report contract

The Rust read-only command validates the caller-selected scope against the projection
and validates each exact metric/aggregation/unit and minute bucket. The JSON report
contains expected, known and missing bucket counts, known count subtotal (decimal string
or null), known observed maximum latency in microseconds (decimal string or null) and
its peak minute. Missing and null points are unknown; explicit zero is known. Even a
provider that suppresses zero points is treated conservatively. No global p95, cost,
individual attempt, retry, code attribution, source deduplication or cross-cloud ranking
is inferred. Do not combine these values with provider billing or OTel attempt counts.

The normalizer projects only the bounded selected fields, refuses overwrite, and does
not persist prompts or responses. Keep manifests, raw exports and projections private;
resource identifiers and aggregate usage may be sensitive. Synthetic tests cover both
paths; live provider queries and workload mapping still need owner validation.

Official references: [Bedrock CloudWatch metrics](https://docs.aws.amazon.com/bedrock/latest/userguide/monitoring-cw.html),
[CloudWatch GetMetricData](https://docs.aws.amazon.com/AmazonCloudWatch/latest/APIReference/API_GetMetricData.html),
[Azure supported metrics](https://learn.microsoft.com/en-us/azure/azure-monitor/reference/supported-metrics/microsoft-cognitiveservices-accounts-metrics),
[Azure Metrics List](https://learn.microsoft.com/en-us/rest/api/monitor/metrics/list).
