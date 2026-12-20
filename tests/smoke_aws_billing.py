"""SPDX-License-Identifier: Apache-2.0
Synthetic CUR 2.0 projection and independent read-only reconciliation.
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
from normalize_aws_billing import HEADER, normalize

ACCOUNT = "000000000001"
START = 86400
END = 172800
ROW = [ACCOUNT, "bedrock", str(START * 1000), str(END * 1000),
       str((END + 3600) * 1000), "USD", "AmazonBedrock", "Usage",
       "fixture-token", "InvokeModel", "250000", "2", "0"]


def csv_bytes(rows, header=HEADER):
    stream = io.StringIO()
    writer = csv.writer(stream)
    writer.writerow(header)
    writer.writerows(rows)
    return stream.getvalue().encode()


def offline_checks():
    result = normalize(csv_bytes([ROW]))
    assert result["groups"][0]["unblended_micros"] == "250000"
    credit = ROW.copy()
    credit[6:11] = ["AmazonBedrockService", "Credit", "", "", "-10000"]
    mixed = normalize(csv_bytes([ROW, credit]))
    assert mixed["groups"][1]["usage_type"] is None
    assert mixed["groups"][1]["unblended_micros"] == "-10000"
    bad_rows = [[], [ROW, ROW], [ROW[:-1]]]
    for idx, val in [(0, "invalid"), (1, "s3"), (4, "0"), (6, "AmazonS3"),
                     (7, ""), (10, ""), (10, "1.5"), (11, "0"), (12, "1")]:
        row = ROW.copy()
        row[idx] = val
        bad_rows.append([row])
    foreign = ROW.copy()
    foreign[0] = "000000000002"
    bad_rows.append([ROW, foreign])
    for rows in bad_rows:
        try:
            normalize(csv_bytes(rows))
        except ValueError:
            continue
        raise AssertionError("invalid projection accepted")
    print("Offline AWS CUR projection: scope, signed amounts, duplicate and boundary checks passed.")
    return result, mixed


def rust_checks(result, mixed):
    from smoke_otlp import run_receiver
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        db = root / "pilot.sqlite"
        export = root / "aws.json"
        catalog = root / "catalog"
        catalog.write_text(Path("examples/pricing/synthetic.catalog").read_text().replace(
            "google|", "aws.bedrock|"))
        run_receiver(db, retry_pair=True, provider="aws.bedrock", start_seconds=START)
        digest = hashlib.sha256(db.read_bytes()).hexdigest()
        args = [os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu"),
                "billing", "reconcile-aws", "--file", str(export), "--project", "pilot",
                "--revision", "rev-1", "--db", str(db), "--catalog", str(catalog),
                "--account", ACCOUNT]

        def run(data, *flags, ok=True):
            export.write_text(json.dumps(data))
            p = subprocess.run(args + list(flags), capture_output=True, text=True, timeout=10)
            assert (p.returncode == 0) == ok, p.stderr
            return json.loads(p.stdout) if ok else None

        flag = "--confirm-comparable-scope"
        report = run(result)
        assert report["usage_unblended_micros"] == "250000"
        assert report["estimated_known_micros"] == "200004"
        assert report["usage_minus_estimated_usd_micros"] is None
        assert run(result, flag)["usage_minus_estimated_usd_micros"] == "49996"
        report = run(mixed, flag)
        assert report["selected_unblended_micros"] == "240000"
        assert report["usage_minus_estimated_usd_micros"] is None
        assert run(dict(result, currency="EUR"), flag)["usage_minus_estimated_usd_micros"] is None
        negative = copy.deepcopy(result)
        negative["groups"][0]["unblended_micros"] = "-100"
        assert run(negative, flag)["usage_minus_estimated_usd_micros"] is None
        run(dict(result, account="000000000002"), ok=False)
        run(dict(result, groups=result["groups"] * 2), ok=False)
        broken = copy.deepcopy(result)
        broken["groups"][0]["cross_boundary_rows"] = 1
        run(broken, ok=False)
        broken["groups"][0]["cross_boundary_rows"] = 0
        broken["groups"][0]["product_code"] = "AmazonS3"
        run(broken, ok=False)
        assert hashlib.sha256(db.read_bytes()).hexdigest() == digest
        print("AWS CUR projected reconciliation and read-only SQLite passed.")


if __name__ == "__main__":
    values = offline_checks()
    if "--offline-only" not in sys.argv:
        rust_checks(*values)
