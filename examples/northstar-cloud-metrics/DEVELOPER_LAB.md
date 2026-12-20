# Contributor lab — reproducible offline test

> This is a technical acceptance test for contributors, not the normal installation or onboarding flow. For first-time use, return to [the example overview](README.md).

Synthetic CloudWatch and Azure Monitor snapshots from a fictional workload.
All resource IDs, model names, time windows and metric values are invented.
There is no live cloud query, credential, billed cost or per-attempt inference.

Use the same reviewed alpha.2 source revision as the
[main tutorial](https://github.com/geomichelon/AISEEU/blob/main/docs/USAGE_TUTORIAL.md).
Python 3.11+ and the reviewed AISeeU binary on PATH are required for all steps.
The projection-only stage can run with Python alone.

```sh
OUT=$(mktemp -d)
REV=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
python3 normalize_cloud_metrics.py --manifest aws-manifest.json \
  --file aws-response.json --confirm-reviewed-query --output "$OUT/aws.json"
aiseeu metrics cloud --file "$OUT/aws.json" --project northstar-demo \
  --revision "$REV" --source aws --scope 123456789012/us-east-1 --target fixture-model

python3 normalize_cloud_metrics.py --manifest azure-manifest.json \
  --file azure-counts.json --latency-file azure-latency.json \
  --confirm-reviewed-query --output "$OUT/azure.json"
aiseeu metrics cloud --file "$OUT/azure.json" --project northstar-demo \
  --revision "$REV" --source azure \
  --scope /subscriptions/aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa/resourcegroups/fixture/providers/microsoft.cognitiveservices/accounts/fixture \
  --target fixture-deployment
```

The AWS report should show 4 invocations over two known buckets and a known
maximum latency of 20000 microseconds. Throttles are unknown, not zero.
Azure requests have a known subtotal of 3, one missing bucket, and a known
maximum TTLT of 50000 microseconds. Do not compare these distinct latency
measures as if they were the same.

The all-a revision is an invented scope identifier for aggregate evidence only;
it does not point to actual deployed code. The included normalizer is copied
from the pinned alpha.2 source. The explicit reviewed-query flag here attests
only to reviewing the synthetic files. For real provider exports, follow the
[cloud operational metric contract](https://github.com/geomichelon/AISEEU/blob/513e3d52813903ea4376c6326cf43088d37e6e47/docs/development/CLOUD_OPERATIONAL_METRICS.md).
