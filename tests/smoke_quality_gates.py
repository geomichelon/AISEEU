"""SPDX-License-Identifier: Apache-2.0
A6-03 offline CLI acceptance. Synthetic projections only, no provider execution.
"""
import copy
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

BINARY = os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu")


def fixture(n=100):
    def run(name):
        return {"schema": "aiseeu-promptfoo-evaluation-v1", "project": "pilot", "revision": "rev-" + name,
                "run_id": name, "evaluated_ms": 1, "configurations": ["reviewed-config"],
                "test_indices": list(range(n)), "cells": [
                    {"configuration": "reviewed-config", "test_idx": i, "outcome": "pass", "cache": "fresh",
                     "score_ppm": 1000000, "latency_us": 100, "reported_cost_micros": 100} for i in range(n)]}
    metric = {"minimum_pairs": 1, "minimum_coverage_ppm": 1000000, "maximum_increase_ppm": 0, "maximum_candidate": None}
    policy = {"schema": "aiseeu.quality-gate-policy.v1", "id": "synthetic", "version": 1, "minimum_cases": 1,
              "minimum_candidate_success_ppm": 900000, "maximum_success_drop_ppm": 100000,
              "latency_p95_us": metric.copy(), "paired_estimated_cost_subtotal_micros": metric.copy()}
    return run("baseline"), run("candidate"), policy


def main():
    assertions = 0
    with tempfile.TemporaryDirectory(prefix="aiseeu-a603-") as folder:
        root = Path(folder)
        paths = {x: root / (x + ".json") for x in ["baseline", "candidate", "manifest", "policy"]}

        def check(b, c, p, code, *, ack=True, mutate_manifest=None, raw_candidate=None, fmt="json"):
            nonlocal assertions
            for key, value in [("baseline", b), ("candidate", c), ("policy", p)]:
                paths[key].write_text(json.dumps(value), encoding="utf-8")
            if raw_candidate is not None:
                paths["candidate"].write_text(raw_candidate, encoding="utf-8")
            def binding(name, value):
                return {"revision": value["revision"], "run_id": value["run_id"], "configuration": "reviewed-config",
                        "projection_sha256": hashlib.sha256(paths[name].read_bytes()).hexdigest(),
                        "test_conditions_sha256": "a" * 64, "grade_conditions_sha256": "b" * 64,
                        "sampling_conditions_sha256": "c" * 64}
            manifest = {"schema": "aiseeu.quality-gate-manifest.v1", "project": "pilot",
                        "baseline": binding("baseline", b), "candidate": binding("candidate", c),
                        "owner_reviewed_equivalence": True, "estimate_basis": "synthetic-price-v1",
                        "pairs": [{"case_id": "case-%05d" % i, "baseline_test_idx": i, "candidate_test_idx": i}
                                  for i in range(len(b["test_indices"]))]}
            if mutate_manifest:
                mutate_manifest(manifest)
            paths["manifest"].write_text(json.dumps(manifest), encoding="utf-8")
            before = {name: path.read_bytes() for name, path in paths.items()}
            args = [BINARY, "eval", "gate"]
            for key, path in paths.items():
                args += ["--" + key, str(path)]
            args += ["--format", fmt]
            if ack:
                args += ["--confirm-equivalent-workload"]
            result = subprocess.run(args, capture_output=True, text=True, timeout=15)
            assert result.returncode == code, (code, result.returncode, result.stderr, result.stdout)
            assert not result.stderr, result.stderr
            assert all(path.read_bytes() == before[name] for name, path in paths.items())
            assert "DO_NOT_ECHO_PRIVATE" not in result.stdout + result.stderr
            assertions += 1
            return json.loads(result.stdout) if fmt == "json" else result.stdout

        b, c, p = fixture()
        # A6-03 scenario 1: threshold reject, equality pass.
        for cell in b["cells"][95:]:
            cell["outcome"] = "assertion_failure"
        for cell in c["cells"][88:]:
            cell["outcome"] = "assertion_failure"
        r = check(b, c, p, 1)
        assert "quality_below_minimum" in r["metrics"]["success_rate_ppm"]["reasons"]
        c["cells"][88]["outcome"] = c["cells"][89]["outcome"] = "pass"
        assert check(b, c, p, 0)["metrics"]["success_rate_ppm"]["candidate"] == "900000"

        # Scenario 2: equivalent measurements pass, stable repeat output.
        b, c, p = fixture()
        r = check(b, c, p, 0)
        assert r == check(b, c, p, 0)
        assert r["actual_charges_usd_micros"] is None and r["verified_savings_usd_micros"] is None
        assert "passed (exit 0)" in check(b, c, p, 0, fmt="text")
        # Scenario 3: mandatory missing latency stays null.
        for cell in c["cells"]:
            cell["latency_us"] = None
        r = check(b, c, p, 2)
        assert r["metrics"]["fresh_latency_p95_us"]["candidate"] is None
        # Scenario 6: known quality failure wins over missing latency.
        for cell in c["cells"][88:]:
            cell["outcome"] = "assertion_failure"
        r = check(b, c, p, 1)
        assert r["metrics"]["fresh_latency_p95_us"]["status"] == "insufficient_evidence"
        # Scenario 4: review, semantic conditions, scope and full bijection.
        b, c, p = fixture(3)
        check(b, c, p, 3, ack=False)
        check(b, c, p, 3, mutate_manifest=lambda m: m.update(owner_reviewed_equivalence=False))
        check(b, c, p, 3, mutate_manifest=lambda m: m["candidate"].update(grade_conditions_sha256="d" * 64))
        check(b, c, p, 3, mutate_manifest=lambda m: m.update(project="foreign"))
        check(b, c, p, 3, mutate_manifest=lambda m: m["pairs"].pop())
        check(b, c, p, 3, mutate_manifest=lambda m: m["candidate"].update(projection_sha256="0" * 64))
        # Scenario 5: both fresh intersection; literal known rounded zero retained.
        b["cells"][0]["cache"] = "cached"
        c["cells"][1]["cache"] = "unknown"
        p["latency_p95_us"]["minimum_coverage_ppm"] = 300000
        for cell in b["cells"] + c["cells"]:
            cell["reported_cost_micros"] = 0
        r = check(b, c, p, 0)
        assert r["metrics"]["fresh_latency_p95_us"]["eligible_pairs"] == 1
        assert r["metrics"]["paired_estimated_cost_subtotal_micros"]["candidate"] == "0"
        c["cells"][0]["reported_cost_micros"] = None
        assert check(b, c, p, 2)["metrics"]["paired_estimated_cost_subtotal_micros"]["eligible_pairs"] == 2
        # Scenario 7: invalid numeric/duplicates/unsupported data and no secret echoes.
        for value in [-1, 1.5, True, 2**64]:
            bad = copy.deepcopy(c)
            bad["cells"][0]["latency_us"] = value
            check(b, bad, p, 3)
        check(b, c, p, 3, mutate_manifest=lambda m: m["pairs"][1].update(case_id=m["pairs"][0]["case_id"]))
        bad = copy.deepcopy(c)
        bad["cells"][1] = copy.deepcopy(bad["cells"][0])
        check(b, bad, p, 3)
        bad = copy.deepcopy(c)
        bad["raw_prompt"] = "DO_NOT_ECHO_PRIVATE"
        check(b, bad, p, 3)
        bad = copy.deepcopy(p)
        bad["unsupported_metric"] = "DO_NOT_ECHO_PRIVATE"
        check(b, c, bad, 3)
        for raw in ['{"schema":"first","schema":"DO_NOT_ECHO_PRIVATE"}',
                    '{"schema":"first","\\u0073chema":"DO_NOT_ECHO_PRIVATE"}',
                    '{"a":NaN}', '[]', '{', '"DO_NOT_ECHO_PRIVATE"']:
            check(b, c, p, 3, raw_candidate=raw)
        # Version/policy bounds and bijection with different numeric indices.
        b, c, p = fixture(2)
        bad_policy = copy.deepcopy(p)
        bad_policy["version"] = 2
        check(b, c, bad_policy, 3)
        bad_policy = copy.deepcopy(p)
        bad_policy["latency_p95_us"]["minimum_coverage_ppm"] = 1000001
        check(b, c, bad_policy, 3)
        check(b, c, p, 3, mutate_manifest=lambda m: m.update(schema="aiseeu.quality-gate-manifest.v2"))
        for cell in b["cells"]:
            cell["reported_cost_micros"] = 0
        check(b, c, p, 1)
        b, c, p = fixture(2)
        c["test_indices"] = [3, 7]
        for cell, idx in zip(c["cells"], c["test_indices"]):
            cell["test_idx"] = idx
        def remap(m):
            for pair, idx in zip(m["pairs"], [3, 7]):
                pair["candidate_test_idx"] = idx
        check(b, c, p, 0, mutate_manifest=remap)
        malformed_args = subprocess.run([BINARY, "eval", "gate", "--not-supported", "DO_NOT_ECHO_PRIVATE"],
                                        capture_output=True, text=True, timeout=10)
        assert malformed_args.returncode == 3
        assert "DO_NOT_ECHO_PRIVATE" not in malformed_args.stdout + malformed_args.stderr
        assert json.loads(malformed_args.stdout)["status"] == "invalid_input"
        assertions += 1
    print("A6-03 offline CLI smoke: %d invocations passed; 7 scenarios, no input writes or provider calls." % assertions)


if __name__ == "__main__":
    main()
