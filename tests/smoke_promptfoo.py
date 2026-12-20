"""SPDX-License-Identifier: Apache-2.0
Offline Promptfoo v3 projection and Rust comparative evidence.
"""
import copy
from decimal import Decimal
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from normalize_promptfoo import normalize, load


def fixtures():
    manifest = {"schema": "aiseeu-promptfoo-manifest-v1", "project": "pilot",
                "revision": "rev-1", "run_id": "quality-1", "test_indices": [0, 1, 2],
                "configurations": [
                    {"prompt_idx": 0, "alias": "baseline", "provider_id": "private:base",
                     "prompt_id": "private-prompt"},
                    {"prompt_idx": 1, "alias": "candidate", "provider_id": "private:candidate",
                     "prompt_id": "private-prompt"}]}

    def row(col, idx, reason, score, latency, cached, cost):
        cfg = manifest["configurations"][col]
        return {"promptIdx": col, "testIdx": idx, "promptId": cfg["prompt_id"],
                "provider": {"id": cfg["provider_id"], "label": "private"},
                "success": reason == 0, "failureReason": reason, "score": score,
                "latencyMs": latency, "cost": cost,
                "response": {"cached": cached, "output": "private-content"},
                "vars": {"secret": "private-content"}, "error": "private-content"}

    rows = [row(0, 0, 0, 1, 100, False, Decimal("0.02")),
            row(0, 1, 1, Decimal("0.5"), 400, False, Decimal("0.03")),
            row(0, 2, 2, 0, 900, False, None),
            row(1, 0, 0, 1, 120, True, 0),
            row(1, 1, 0, 1, 200, False, Decimal("0.01")),
            row(1, 2, 1, 0, 800, None, None)]
    export = {"results": {"version": 3, "timestamp": "2026-01-01T00:00:00Z", "results": rows},
              "config": {"env": {"SECRET": "private-content"}}}
    return export, manifest


def offline_checks():
    raw, manifest = fixtures()
    result = normalize(raw, manifest)
    assert normalize(raw["results"], manifest) == result
    assert "private" not in json.dumps(result)
    assert result["cells"][0]["reported_cost_micros"] == 20000
    assert result["cells"][2]["score_ppm"] is None
    assert result["cells"][3]["reported_cost_micros"] is None
    assert result["cells"][5]["cache"] == "unknown"
    cases = []
    for key, val in [("promptId", "other"), ("success", False), ("score", 2),
                     ("cost", -1), ("latencyMs", -10), ("testIdx", 1)]:
        broken = copy.deepcopy(raw)
        broken["results"]["results"][0][key] = val
        cases.append(broken)
    broken = copy.deepcopy(raw)
    broken["results"]["results"].pop()
    cases.append(broken)
    broken = copy.deepcopy(raw)
    broken["results"]["version"] = 2
    cases.append(broken)
    for item in cases:
        try:
            normalize(item, manifest)
        except ValueError:
            continue
        raise AssertionError("invalid source accepted")
    with tempfile.TemporaryDirectory() as tmp:
        bad = Path(tmp) / "duplicate.json"
        bad.write_text('{"version":3,"version":3}')
        try:
            load(bad)
        except ValueError:
            pass
        else:
            raise AssertionError("duplicate JSON keys accepted")
    print("Promptfoo v3 offline projection: complete grid, scope, numeric metrics and privacy passed.")
    return result


def rust_checks(result):
    with tempfile.TemporaryDirectory() as tmp:
        projection = Path(tmp) / "evaluation.json"
        args = [os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu"),
                "eval", "promptfoo", "--file", str(projection), "--project", "pilot",
                "--revision", "rev-1", "--run", "quality-1"]

        def run(data, *flags, ok=True):
            projection.write_text(json.dumps(data))
            original = projection.read_bytes()
            p = subprocess.run(args + list(flags), capture_output=True, text=True, timeout=10)
            assert (p.returncode == 0) == ok, p.stderr
            assert projection.read_bytes() == original
            return json.loads(p.stdout) if ok else None

        report = run(result)
        assert report["paired_comparisons"] == []
        baseline, candidate = report["configurations"]
        assert baseline["passed"] == 1 and baseline["assertion_failures"] == 1
        assert baseline["errors"] == 1 and baseline["fresh_latency_p95_us"] == 400000
        assert baseline["fresh_latency_samples"] == 2 and baseline["score_mean_ppm"] == 750000
        assert baseline["known_cost_cells"] == 2 and baseline["known_reported_cost_micros"] == "50000"
        assert candidate["passed"] == 2 and candidate["pass_rate_ppm"] == 666666
        assert candidate["cached_cells"] == 1 and candidate["unknown_cache_cells"] == 1
        assert candidate["fresh_latency_samples"] == 1 and candidate["fresh_latency_p95_us"] == 200000
        assert candidate["known_cost_cells"] == 1 and candidate["known_reported_cost_micros"] == "10000"
        report = run(result, "--baseline", "baseline", "--confirm-equivalent-tests")
        assert report["paired_comparisons"] == [{"candidate": "candidate", "matched_cases": 3,
                                                "baseline_only_pass": 0, "candidate_only_pass": 1}]
        assert "private" not in json.dumps(report)
        run(result, "--baseline", "baseline", ok=False)
        run(dict(result, project="foreign"), ok=False)
        run(dict(result, cells=result["cells"][:-1]), ok=False)
        run(dict(result, cells=result["cells"][:-1] + [result["cells"][0]]), ok=False)
        bad = copy.deepcopy(result)
        bad["cells"][0]["score_ppm"] = 1000001
        run(bad, ok=False)
        for row in bad["cells"]:
            row["score_ppm"] = None
            row["reported_cost_micros"] = None
            row["cache"] = "unknown"
        report = run(bad)
        for row in report["configurations"]:
            assert row["known_reported_cost_micros"] is None
            assert row["fresh_latency_p95_us"] is None
            assert row["score_mean_ppm"] is None
        print("Rust Promptfoo report: paired outcomes, cache exclusion, coverage and scope passed.")


if __name__ == "__main__":
    evidence = offline_checks()
    if "--offline-only" not in sys.argv:
        rust_checks(evidence)
