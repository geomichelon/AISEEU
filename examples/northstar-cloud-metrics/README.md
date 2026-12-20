# Northstar Cloud Metrics

An optional offline developer example of how AISeeU handles AWS CloudWatch
and Azure Monitor metrics, including missing data.

## Start here — no downloads

If AISeeU is already installed, run:

```sh
aiseeu demo
```

This is the built-in cost/retry demo, not the AWS/Azure example. It needs no
credentials, JSON files, Python, SQL or cloud account.

## What the cloud example demonstrates

| Synthetic AWS CloudWatch evidence | Synthetic Azure Monitor evidence |
| --- | --- |
| 4 invocations | 3 known requests |
| Maximum latency: 20 ms | Maximum time to last token: 50 ms |
| Throttle count: unknown | One missing time bucket |

These are invented values, not live metrics, real charges or savings.
The AWS and Azure latency measurements are different and must not be compared directly.

## Do I need these JSON files?

**No.** They are test fixtures: saved, fictional provider responses used by
AISeeU contributors to verify the importer. They do not contain API keys.
You do not need to create, edit or download them to use AISeeU.

Native AWS and Azure setup is not yet available. The existing importer is a
development workflow, not the recommended first-time user experience.

- [Quick start for your own application](https://github.com/geomichelon/AISEEU/blob/main/docs/USAGE_TUTORIAL.md)
- [Optional reproducible contributor lab](DEVELOPER_LAB.md)
- [Download the optional ZIP](https://raw.githubusercontent.com/geomichelon/AISEEU/main/downloads/northstar-cloud-metrics.zip) · [GitHub file page (Download raw file)](https://github.com/geomichelon/AISEEU/blob/main/downloads/northstar-cloud-metrics.zip)
