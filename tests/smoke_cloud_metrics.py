"""SPDX-License-Identifier: Apache-2.0
Synthetic cloud aggregate snapshots; no cloud credentials or network.
"""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from normalize_cloud_metrics import AWS, AZURE, aws_queries, normalize

START = "2026-01-01T00:00:00Z"
MID = "2026-01-01T00:01:00Z"
END = "2026-01-01T00:02:00Z"
REV = "a" * 40
RESOURCE = "/subscriptions/aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa/resourcegroups/fixture/providers/microsoft.cognitiveservices/accounts/fixture"
BASE = dict(schema="aiseeu-cloud-metrics-manifest-v1", project="pilot",
            revision=REV, start=START, end=END)
AM = dict(BASE, source="aws", account="123456789012", region="us-east-1", target="fixture-model")
ZM = dict(BASE, source="azure", resource=RESOURCE, target="fixture-deployment")


def reject(fn):
    try:
        fn()
    except (ValueError, TypeError, KeyError, AttributeError):
        return
    raise AssertionError("invalid input accepted")


def offline():
    queries = aws_queries(AM)
    assert len(queries) == 7
    assert all(q["MetricStat"]["Metric"]["Dimensions"] == [
        {"Name": "ModelId", "Value": AM["target"]}] for q in queries)
    rows = [{"Id": key, "StatusCode": "Complete", "Timestamps": [], "Values": []}
            for key in AWS]
    rows[0].update(Timestamps=[START, MID], Values=[4, 0])
    rows[1].update(Timestamps=[MID], Values=[0])
    rows[-1].update(Timestamps=[START, MID], Values=[12, 20])
    response = {"MetricDataResults": rows}
    aws = normalize(AM, response)
    points = {s["metric"]: s["points"] for s in aws["series"]}
    assert len(points["Invocations"]) == 2 and points["Invocations"][1]["value"] == 0
    assert points["InvocationThrottles"] == [] and len(points["InvocationClientErrors"]) == 1
    assert points["InvocationLatency"][1]["value"] == 20000
    for mutation in (
        lambda r: r.update(NextToken="page"),
        lambda r: r["MetricDataResults"][0].update(StatusCode="PartialData"),
        lambda r: r["MetricDataResults"][0].update(Timestamps=[START, START]),
        lambda r: r["MetricDataResults"][0].update(Timestamps=[START, END]),
        lambda r: r["MetricDataResults"][0].update(Values=[4, None]),
        lambda r: r["MetricDataResults"][0].update(Values=[4, "2"]),
    ):
        bad = copy.deepcopy(response)
        mutation(bad)
        reject(lambda: normalize(AM, bad))
    def metric(name):
        aggregation, unit = AZURE[name]
        return {"id": RESOURCE + "/providers/Microsoft.Insights/metrics/" + name,
                "name": {"value": name}, "unit": "Count" if unit == "count" else "MilliSeconds",
                "timeseries": [{"metadatavalues": [{"name": {"value": "ModelDeploymentName"},
                                                    "value": ZM["target"]}],
                                "data": [{"timeStamp": START, aggregation: 3},
                                         {"timeStamp": MID, aggregation: None}]}]}
    meta = {"namespace": "Microsoft.CognitiveServices/accounts", "interval": "PT1M",
            "timespan": START + "/" + END}
    counts = dict(meta, value=[metric(name) for name in AZURE if name != "AzureOpenAITTLTInMS"])
    latency = dict(meta, value=[metric("AzureOpenAITTLTInMS")])
    latency["value"][0]["timeseries"][0]["data"][1]["maximum"] = 50
    azure = normalize(ZM, counts, latency)
    assert len(next(s for s in azure["series"] if s["metric"] == "AzureOpenAIRequests")["points"]) == 1
    bad = copy.deepcopy(counts)
    bad["value"][0]["timeseries"][0]["metadatavalues"][0]["value"] = "foreign"
    reject(lambda: normalize(ZM, bad, latency))
    reject(lambda: normalize(ZM, dict(counts, interval="PT5M"), latency))
    bad = copy.deepcopy(counts)
    bad["value"][0]["id"] = "/foreign"
    reject(lambda: normalize(ZM, bad, latency))
    print("Offline AWS/Azure projection: scope, missing points, explicit zero, completeness passed.")
    return aws, azure


def rust(projections):
    binary = os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu")
    with tempfile.TemporaryDirectory() as directory:
        path = Path(directory) / "metrics.json"
        for projection in projections:
            args = [binary, "metrics", "cloud", "--file", str(path), "--project", "pilot",
                    "--revision", REV, "--source", projection["source"],
                    "--scope", projection["cloud_scope"], "--target", projection["target"]]
            def run(value, ok=True, command=None):
                path.write_text(json.dumps(value))
                process = subprocess.run(command or args, capture_output=True, text=True, timeout=10)
                assert (process.returncode == 0) == ok, process.stderr
                return json.loads(process.stdout) if ok else None
            report = run(projection)
            metrics = {s["metric"]: s for s in report["metrics"]}
            if projection["source"] == "aws":
                assert metrics["Invocations"]["known_total"] == "4"
                assert metrics["InvocationClientErrors"]["known_total"] == "0"
                assert metrics["InvocationClientErrors"]["missing_buckets"] == 1
                assert metrics["InvocationThrottles"]["known_total"] is None
                assert metrics["InvocationLatency"]["known_maximum_us"] == "20000"
            else:
                assert metrics["AzureOpenAIRequests"]["known_total"] == "3"
                assert metrics["AzureOpenAIRequests"]["missing_buckets"] == 1
                assert metrics["AzureOpenAITTLTInMS"]["known_maximum_us"] == "50000"
            bad = copy.deepcopy(projection)
            bad["series"][1] = bad["series"][0]
            run(bad, False)
            bad = copy.deepcopy(projection)
            bad["series"][0]["points"] = [{"start_ms": projection["start_ms"], "value": 1}] * 2
            run(bad, False)
            bad = copy.deepcopy(projection)
            bad["series"][0]["aggregation"] = "average"
            run(bad, False)
            run(projection, False, args[:-1] + ["other-target"])
    print("Rust aggregate report and rejection checks passed.")


if __name__ == "__main__":
    result = offline()
    if "--offline-only" not in sys.argv:
        subprocess.run(["cargo", "build", "--locked", "-p", "aiseeu-cli"], check=True)
        rust(result)
