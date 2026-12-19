"""SPDX-License-Identifier: Apache-2.0
Offline Anthropic beta projection, mock pagination, Rust/SQLite reconciliation.
"""
import copy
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
from export_anthropic_billing import DAY, MIN_START, BETA, API_VERSION, iso, fetch_pages, normalize

WORKSPACE = "wrkspc_fixture"
START = MIN_START
END = START + DAY
SNAPSHOT = END + DAY


def page(rows, more=False):
    return {"data": rows, "has_more": more, "next_page": "fixture-cursor" if more else None,
            "data_refreshed_at": iso(END)}


def fixtures():
    base = {"starting_at": iso(START), "ending_at": iso(END)}
    cost = dict(base, group={"workspace_id": WORKSPACE, "model": "fixture-model",
                             "cost_type": "tokens", "token_type": "uncached_input_tokens"},
                cost={"amount": "25.00004", "currency": "USD"})
    usage = dict(base, group={"workspace_id": WORKSPACE, "model": "fixture-model"},
                 usage={"uncached_input_tokens": 20, "cache_read_input_tokens": 5,
                        "output_tokens": 30, "total_tokens": 57, "requests": 2,
                        "cache_creation": {"ephemeral_5m_input_tokens": 2}, "discard": "private"})
    return [page([cost])], [page([usage])]


def reject(costs, usage):
    try:
        normalize(WORKSPACE, START, END, SNAPSHOT, costs, usage)
    except ValueError:
        return
    raise AssertionError("invalid projection accepted")


def offline_checks():
    costs, usage = fixtures()
    result = normalize(WORKSPACE, START, END, SNAPSHOT, costs, usage)
    assert result["costs"][0]["reported_micros"] == "250000"
    assert result["usage"][0]["requests"] == 2
    assert result["usage"][0]["ephemeral_1h_input_tokens"] is None
    assert "private" not in json.dumps(result)
    broken = copy.deepcopy(costs)
    broken[0]["has_more"] = True
    reject(broken, usage)
    broken = copy.deepcopy(costs)
    broken[0]["data_refreshed_at"] = iso(START)
    reject(broken, usage)
    broken = copy.deepcopy(costs)
    broken[0]["data"][0]["group"]["workspace_id"] = "wrkspc_foreign"
    reject(broken, usage)
    broken = copy.deepcopy(costs)
    broken[0]["data"] *= 2
    reject(broken, usage)
    broken = copy.deepcopy(usage)
    broken[0]["data"][0]["ending_at"] = iso(END + DAY)
    reject(costs, broken)
    broken = copy.deepcopy(costs)
    broken[0]["data"][0]["cost"]["amount"] = 25
    reject(broken, usage)
    broken = copy.deepcopy(costs)
    other = copy.deepcopy(broken[0]["data"][0])
    other["group"]["cost_type"] = "web_search"
    other["cost"]["currency"] = "EUR"
    broken[0]["data"].append(other)
    reject(broken, usage)

    class FakeOpener:
        def __init__(self):
            self.calls = []

        def open(self, req, timeout):
            url = urlsplit(req.full_url)
            assert url.scheme == "https" and url.netloc == "api.anthropic.com"
            assert url.path == "/v1/organizations/analytics/cost" and req.get_method() == "GET"
            assert req.get_header("X-api-key") == "synthetic-key"
            assert req.get_header("Anthropic-version") == API_VERSION
            assert req.get_header("Anthropic-beta") == BETA
            params = parse_qs(url.query)
            assert params["workspace_ids[]"] == [WORKSPACE]
            assert params["group_by[]"] == ["workspace_id", "model", "cost_type", "token_type"]
            self.calls.append(params)
            idx = len(self.calls) - 1
            if idx:
                assert params["page"] == ["fixture-cursor"]
            return io.BytesIO(json.dumps(page([], idx == 0)).encode())

    opener = FakeOpener()
    pages = fetch_pages("cost", WORKSPACE, START, END, "synthetic-key", opener)
    assert len(pages) == 2 and len(opener.calls) == 2
    print("Offline Anthropic projection, decimal cents and mocked pagination passed.")
    return result


def rust_checks(result):
    from smoke_otlp import run_receiver
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        db = root / "pilot.sqlite"
        export = root / "anthropic.json"
        catalog = root / "catalog"
        catalog.write_text(Path("examples/pricing/synthetic.catalog").read_text().replace("google|", "anthropic|"))
        run_receiver(db, retry_pair=True, provider="anthropic", start_seconds=START)
        digest = hashlib.sha256(db.read_bytes()).hexdigest()
        args = [os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu"),
                "billing", "reconcile-anthropic", "--file", str(export), "--project", "pilot",
                "--revision", "rev-1", "--db", str(db), "--catalog", str(catalog),
                "--workspace", WORKSPACE]

        def run(data, *flags, ok=True):
            export.write_text(json.dumps(data))
            p = subprocess.run(args + list(flags), capture_output=True, text=True, timeout=10)
            assert (p.returncode == 0) == ok, p.stderr
            return json.loads(p.stdout) if ok else None

        report = run(result)
        assert report["reported_cost_micros"] == "250000"
        assert report["estimated_known_micros"] == "200004"
        assert report["reported_minus_estimated_usd_micros"] is None
        assert report["provider_requests"] == 2
        flag = "--confirm-comparable-scope"
        assert run(result, flag)["reported_minus_estimated_usd_micros"] == "49996"
        run(dict(result, currency="EUR"), flag, ok=False)
        run(dict(result, workspace="wrkspc_other"), ok=False)
        run(dict(result, costs=result["costs"] * 2), ok=False)
        run(dict(result, usage=result["usage"] * 2), ok=False)
        run(dict(result, cost_refreshed_ms=START * 1000), ok=False)
        assert hashlib.sha256(db.read_bytes()).hexdigest() == digest
        print("Anthropic projected billing and read-only SQLite reconciliation passed.")


if __name__ == "__main__":
    projection = offline_checks()
    if "--offline-only" not in sys.argv:
        rust_checks(projection)
