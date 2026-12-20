"""SPDX-License-Identifier: Apache-2.0
Synthetic MCA ActualCost CSV and read-only Rust reconciliation.
"""
import copy
import csv
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from normalize_azure_billing import normalize

SUB = "00000000-0000-0000-0000-000000000001"
RESOURCE = f"/subscriptions/{SUB}/resourceGroups/fixture/providers/Microsoft.CognitiveServices/accounts/pilot"
PROVIDER = "azure.ai.openai"
START, END, SNAPSHOT = "1970-01-02", "1970-01-03", "1970-01-04"
HEADER = ["ResourceId", "SubscriptionId", "Date", "MeterId", "ChargeType", "PricingModel",
          "PublisherType", "CostInBillingCurrency", "BillingCurrency", "CostAllocationRuleName",
          "Tags"]
ROW = [RESOURCE, SUB, START, "synthetic-meter", "Usage", "OnDemand", "Microsoft",
       "0.1250004", "USD", "", "sensitive-fixture"]


def encode(rows, header=HEADER):
    stream = io.StringIO()
    writer = csv.writer(stream)
    writer.writerow(header)
    writer.writerows(rows)
    return stream.getvalue().encode()


def project(rows):
    return normalize(encode(rows), RESOURCE, START, END, SNAPSHOT)


def offline_checks():
    second = ROW.copy()
    second[7] = "0.1249996"
    foreign = ROW.copy()
    foreign[0] = RESOURCE + "-foreign"
    outside = ROW.copy()
    outside[2] = END
    result = project([ROW, second, foreign, outside])
    assert result["groups"][0]["cost_micros"] == "250000"
    assert result["groups"][0]["source_rows"] == 2
    assert "sensitive-fixture" not in json.dumps(result)
    submicro = ROW.copy()
    submicro[7] = "0.0000004"
    assert project([submicro, submicro])["groups"][0]["cost_micros"] == "1"
    refund = ROW.copy()
    refund[4] = "Refund"
    refund[7] = "-0.01"
    mixed = project([ROW, second, refund])
    assert sum(int(g["cost_micros"]) for g in mixed["groups"]) == 240000
    for idx, value in [(1, "foreign"), (2, "01/02/1970"), (4, ""), (7, "NaN"), (8, "usd")]:
        bad = ROW.copy()
        bad[idx] = value
        try:
            project([bad])
        except ValueError:
            continue
        raise AssertionError("invalid CSV accepted")
    for rows in [[], [foreign], [outside], [ROW[:-1]]]:
        try:
            project(rows)
        except ValueError:
            continue
        raise AssertionError("invalid or empty projection accepted")
    other = ROW.copy()
    other[8] = "EUR"
    try:
        project([ROW, other])
    except ValueError:
        pass
    else:
        raise AssertionError("mixed currency accepted")
    print("Offline Azure MCA projection: scope, decimal aggregation, privacy and rejection passed.")
    return result, mixed


def rust_checks(result, mixed):
    from smoke_otlp import run_receiver
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        db = root / "pilot.sqlite"
        export = root / "azure.json"
        catalog = root / "catalog"
        catalog.write_text(Path("examples/pricing/synthetic.catalog").read_text().replace(
            "google|", PROVIDER + "|"))
        run_receiver(db, retry_pair=True, provider=PROVIDER, start_seconds=86400)
        digest = hashlib.sha256(db.read_bytes()).hexdigest()
        args = [os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu"),
                "billing", "reconcile-azure", "--file", str(export), "--project", "pilot",
                "--revision", "rev-1", "--db", str(db), "--catalog", str(catalog),
                "--resource", RESOURCE, "--provider", PROVIDER]

        def run(data, *flags, ok=True):
            export.write_text(json.dumps(data))
            p = subprocess.run(args + list(flags), capture_output=True, text=True, timeout=10)
            assert (p.returncode == 0) == ok, p.stderr
            return json.loads(p.stdout) if ok else None

        flag = "--confirm-comparable-scope"
        report = run(result)
        assert report["usage_cost_micros"] == "250000"
        assert report["estimated_known_micros"] == "200004"
        assert report["usage_minus_estimated_usd_micros"] is None
        assert run(result, flag)["usage_minus_estimated_usd_micros"] == "49996"
        assert run(mixed, flag)["selected_cost_micros"] == "240000"
        assert run(mixed, flag)["usage_minus_estimated_usd_micros"] is None
        assert run(dict(result, currency="EUR"), flag)["usage_minus_estimated_usd_micros"] is None
        run(dict(result, resource=result["resource"] + "-foreign"), ok=False)
        run(dict(result, groups=result["groups"] * 2), ok=False)
        run(dict(result, start_ms=1), ok=False)
        for key, val in [("publisher_type", "Marketplace"), ("pricing_model", "Reservation"),
                         ("negative_rows", 1), ("allocated_rows", 1), ("meter_id", None)]:
            changed = copy.deepcopy(result)
            changed["groups"][0][key] = val
            assert run(changed, flag)["usage_minus_estimated_usd_micros"] is None
        assert hashlib.sha256(db.read_bytes()).hexdigest() == digest
        print("Azure MCA reconciliation and read-only SQLite passed.")


if __name__ == "__main__":
    values = offline_checks()
    if "--offline-only" not in sys.argv:
        rust_checks(*values)
