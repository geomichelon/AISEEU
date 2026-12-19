"""SPDX-License-Identifier: Apache-2.0
Synthetic BigQuery aggregate -> local OTLP estimates; no cloud access.
"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

from smoke_otlp import run_receiver


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        db = root / "pilot.sqlite"
        billing = root / "billing.json"
        run_receiver(db, retry_pair=True)
        digest = hashlib.sha256(db.read_bytes()).hexdigest()
        row = dict(schema="aiseeu-bigquery-billing-v1", cloud_project="fixture",
                   service="fixture-service", sku="fixture-sku", currency="USD",
                   start_ms="1000", end_ms="3000", snapshot_ms="4000",
                   before_credits_micros="250000", credits_micros="-10000",
                   source_rows="2")
        args = [os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu"),
                "billing", "reconcile", "--file", str(billing), "--project", "pilot",
                "--revision", "rev-1", "--db", str(db), "--catalog",
                "examples/pricing/synthetic.catalog", "--provider", "google",
                "--cloud-project", "fixture", "--service", "fixture-service"]

        def run(rows, *flags, ok=True):
            billing.write_text(json.dumps(rows))
            p = subprocess.run(args + list(flags), capture_output=True, text=True, timeout=10)
            assert (p.returncode == 0) == ok, p.stderr
            return json.loads(p.stdout) if ok else None

        report = run([row])
        assert report["billing_net_micros"] == "240000"
        assert report["estimated_known_micros"] == "200004"
        assert report["before_credits_minus_estimated_usd_micros"] is None
        flag = "--confirm-comparable-scope"
        assert run([row], flag)["before_credits_minus_estimated_usd_micros"] == "49996"
        assert run([dict(row, currency="BRL")], flag)["before_credits_minus_estimated_usd_micros"] is None
        assert run([dict(row, start_ms="2000", end_ms="3000")])["observed_attempts"] == 1
        run([row, row], ok=False)
        run([row, dict(row, sku="other", currency="BRL")], ok=False)
        run([dict(row, cloud_project="other")], ok=False)
        run([dict(row, credits_micros=-10000)], ok=False)
        run([dict(row, unexpected="private")], ok=False)
        run([], ok=False)
        assert hashlib.sha256(db.read_bytes()).hexdigest() == digest
        print("Synthetic BigQuery reconciliation and read-only SQLite smoke passed.")


if __name__ == "__main__":
    main()
