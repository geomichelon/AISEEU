"""SPDX-License-Identifier: Apache-2.0
Offline Replicate projection, mocked GET scope and Rust estimates.
"""
import copy
from decimal import Decimal
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from export_replicate_predictions import normalize, fetch_rows

SNAPSHOT = 10000


def fixtures():
    manifest = {"schema": "aiseeu-replicate-manifest-v1", "project": "pilot", "revision": "rev-1",
                "predictions": [{"id": ident, "billing_mode": mode, "output_units": units}
                                for ident, mode, units in [
                                    ("a", "public_on_demand", 2), ("b", "public_on_demand", None),
                                    ("c", "public_on_demand", None), ("d", "unknown", None),
                                    ("e", "public_on_demand", None)]]}
    def row(ident, model, status, predict):
        return {"id": ident, "model": model, "version": "fixture-v1", "status": status,
                "created_at": "1970-01-01T00:00:01Z", "started_at": "1970-01-01T00:00:02Z",
                "completed_at": "1970-01-01T00:00:05Z",
                "metrics": {"predict_time": predict, "total_time": 4},
                "input": {"prompt": "fixture-secret-content-do-not-retain"}, "output": ["fixture-secret-content-do-not-retain"], "logs": "fixture-secret-content-do-not-retain"}
    rows = [row("a", "fixture/image", "succeeded", 2),
            row("b", "fixture/video", "succeeded", Decimal("2.5")),
            row("c", "fixture/video", "failed", 3),
            row("d", "fixture/video", "succeeded", 3),
            row("e", "fixture/fixed", "succeeded", 1)]
    catalog = {"schema": "aiseeu-replicate-pricing-v1", "version": "fixture-only",
               "provenance": "synthetic pricing, not provider rates", "currency": "USD",
               "from_ms": 0, "until_ms": 20000,
               "rates": [{"model": model, "version": "fixture-v1", "basis": basis,
                          "usd_micros_per_unit": rate} for model, basis, rate in [
                             ("fixture/image", "output", 20000),
                             ("fixture/video", "compute_second", 10000),
                             ("fixture/fixed", "prediction", 5000)]]}
    return manifest, rows, catalog


def rejected(manifest, rows):
    try:
        normalize(manifest, rows, SNAPSHOT)
    except ValueError:
        return
    raise AssertionError("invalid prediction export accepted")


def offline_checks():
    manifest, rows, catalog = fixtures()
    result = normalize(manifest, rows, SNAPSHOT)
    assert result["predictions"][1]["predict_us"] == 2500000
    assert "fixture-secret-content-do-not-retain" not in json.dumps(result)
    rejected(manifest, rows[:-1])
    rejected(manifest, rows[:-1] + [rows[0]])
    bad = copy.deepcopy(rows)
    bad[0]["id"] = "foreign"
    rejected(manifest, bad)
    bad = copy.deepcopy(rows)
    bad[0]["metrics"]["predict_time"] = -1
    rejected(manifest, bad)
    bad = copy.deepcopy(rows)
    bad[0]["completed_at"] = "1970-01-01T00:00:00Z"
    rejected(manifest, bad)

    class FakeOpener:
        def __init__(self):
            self.calls = []

        def open(self, req, timeout):
            ident = req.full_url.rsplit("/", 1)[1]
            assert req.full_url == "https://api.replicate.com/v1/predictions/" + ident
            assert req.get_method() == "GET"
            assert req.get_header("Authorization") == "Bearer synthetic-key"
            self.calls.append(ident)
            return io.BytesIO(json.dumps(next(r for r in rows if r["id"] == ident),
                                         default=float).encode())

    mock = FakeOpener()
    fetched = fetch_rows(manifest, "synthetic-key", mock)
    assert mock.calls == ["a", "b", "c", "d", "e"] and len(fetched) == 5
    print("Replicate allowlist, privacy, durations and mocked GET scope passed.")
    return result, catalog


def rust_checks(result, catalog):
    with tempfile.TemporaryDirectory() as tmp:
        projection = Path(tmp) / "projection.json"
        prices = Path(tmp) / "prices.json"
        args = [os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu"),
                "billing", "estimate-replicate", "--file", str(projection),
                "--project", "pilot", "--revision", "rev-1", "--catalog", str(prices)]

        def run(data, rate=catalog, ok=True):
            projection.write_text(json.dumps(data))
            prices.write_text(json.dumps(rate))
            p = subprocess.run(args, capture_output=True, text=True, timeout=10)
            assert (p.returncode == 0) == ok, p.stderr
            return json.loads(p.stdout) if ok else None

        report = run(result)
        assert report["reported_billed_usd_micros"] is None
        totals = report["total"]
        assert totals["predictions"] == 5 and totals["succeeded"] == 4 and totals["failed"] == 1
        assert totals["known_estimate_predictions"] == 3 and totals["unknown_estimate_predictions"] == 2
        assert totals["known_estimated_usd_micros"] == "70000"
        assert totals["success_compute_p95_us"] == 3000000
        assert totals["success_compute_samples"] == 4
        assert totals["success_created_to_started_p95_ms"] == 1000
        assert "fixture-secret-content-do-not-retain" not in json.dumps(report)
        assert run(result, dict(catalog, rates=[]))["total"]["known_estimated_usd_micros"] is None
        run(dict(result, project="foreign"), ok=False)
        run(dict(result, predictions=result["predictions"] * 2), ok=False)
        run(result, dict(catalog, rates=catalog["rates"] * 2), ok=False)
        unknown = copy.deepcopy(result)
        unknown["predictions"][0]["output_units"] = None
        assert run(unknown)["total"]["known_estimated_usd_micros"] == "30000"
        expired = dict(catalog, until_ms=5000)
        assert run(result, expired)["total"]["known_estimated_usd_micros"] is None
        print("Replicate Rust performance and estimated cost smoke passed.")


if __name__ == "__main__":
    data, prices = offline_checks()
    if "--offline-only" not in sys.argv:
        rust_checks(data, prices)
