"""SPDX-License-Identifier: Apache-2.0
Offline projection, mocked GET-only pagination, and Rust/SQLite reconciliation.
"""
import copy
from decimal import Decimal
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from urllib.parse import parse_qs, urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from export_openai_billing import DAY, fetch_pages, normalize

PROJECT = "proj_fixture"


def page(start, rows, more=False):
    return {"object": "page", "data": [{"object": "bucket", "start_time": start,
            "end_time": start + DAY, "results": rows}], "has_more": more,
            "next_page": "fixture-cursor" if more else None}


def fixtures():
    cost = {"object": "organization.costs.result", "project_id": PROJECT,
            "line_item": "fixture, input_tokens",
            "amount": {"value": Decimal("0.2500004"), "currency": "usd"}}
    usage = {"object": "organization.usage.completions.result", "project_id": PROJECT,
             "model": "fixture-model", "num_model_requests": 2, "input_tokens": 20,
             "output_tokens": 30, "input_cached_tokens": 5, "discard": "private"}
    return [page(0, [cost])], [page(0, [usage])]


def assert_rejected(costs, usage):
    try:
        normalize(PROJECT, 0, DAY, DAY, costs, usage)
    except ValueError:
        return
    raise AssertionError("invalid projection accepted")


def offline_checks():
    costs, usage = fixtures()
    result = normalize(PROJECT, 0, DAY, DAY, costs, usage)
    assert result["costs"][0]["reported_micros"] == "250000"
    assert result["completions_usage"][0]["num_model_requests"] == 2
    assert "private" not in json.dumps(result)
    broken = copy.deepcopy(costs)
    broken[0]["has_more"] = True
    assert_rejected(broken, usage)
    broken = copy.deepcopy(costs)
    broken[0]["data"][0]["results"][0]["project_id"] = "proj_foreign"
    assert_rejected(broken, usage)
    broken = copy.deepcopy(costs)
    broken[0]["data"][0]["results"] *= 2
    assert_rejected(broken, usage)
    broken = copy.deepcopy(usage)
    broken[0]["data"][0]["start_time"] = 1
    assert_rejected(costs, broken)
    broken = copy.deepcopy(costs)
    other = copy.deepcopy(broken[0]["data"][0]["results"][0])
    other["line_item"] = "other"
    other["amount"]["currency"] = "eur"
    broken[0]["data"][0]["results"].append(other)
    assert_rejected(broken, usage)

    class FakeOpener:
        def __init__(self):
            self.calls = []

        def open(self, req, timeout):
            url = urlsplit(req.full_url)
            assert url.scheme == "https" and url.netloc == "api.openai.com"
            assert url.path == "/v1/organization/costs" and req.get_method() == "GET"
            assert req.get_header("Authorization") == "Bearer synthetic-key"
            params = parse_qs(url.query)
            assert params["project_ids[]"] == [PROJECT]
            assert params["group_by"] == ["project_id", "line_item"]
            self.calls.append(params)
            idx = len(self.calls) - 1
            if idx:
                assert params["page"] == ["fixture-cursor"]
            return io.BytesIO(json.dumps(page(idx * DAY, [], idx == 0)).encode())

    opener = FakeOpener()
    pages = fetch_pages("costs", "line_item", PROJECT, 0, 2 * DAY, "synthetic-key", opener)
    assert len(pages) == 2 and len(opener.calls) == 2
    print("Offline OpenAI projection and mocked pagination passed.")
    return result


def rust_checks(result):
    from smoke_otlp import run_receiver
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        db = root / "pilot.sqlite"
        export = root / "openai.json"
        catalog = root / "catalog"
        catalog.write_text(Path("examples/pricing/synthetic.catalog").read_text().replace("google|", "openai|"))
        run_receiver(db, retry_pair=True, provider="openai")
        digest = hashlib.sha256(db.read_bytes()).hexdigest()
        args = [os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu"),
                "billing", "reconcile-openai", "--file", str(export), "--project", "pilot",
                "--revision", "rev-1", "--db", str(db), "--catalog", str(catalog),
                "--openai-project", PROJECT]

        def run(data, *flags, ok=True):
            export.write_text(json.dumps(data))
            p = subprocess.run(args + list(flags), capture_output=True, text=True, timeout=10)
            assert (p.returncode == 0) == ok, p.stderr
            return json.loads(p.stdout) if ok else None

        report = run(result)
        assert report["reported_cost_micros"] == "250000"
        assert report["estimated_known_micros"] == "200004"
        assert report["reported_minus_estimated_usd_micros"] is None
        assert report["completions_model_requests"] == 2
        flag = "--confirm-comparable-scope"
        assert run(result, flag)["reported_minus_estimated_usd_micros"] == "49996"
        assert run(dict(result, currency="EUR"), flag)["reported_minus_estimated_usd_micros"] is None
        run(dict(result, openai_project="proj_other"), ok=False)
        run(dict(result, costs=result["costs"] * 2), ok=False)
        run(dict(result, completions_usage=result["completions_usage"] * 2), ok=False)
        assert hashlib.sha256(db.read_bytes()).hexdigest() == digest
        print("OpenAI projected billing and read-only SQLite reconciliation passed.")


if __name__ == "__main__":
    projection = offline_checks()
    if "--offline-only" not in sys.argv:
        rust_checks(projection)
