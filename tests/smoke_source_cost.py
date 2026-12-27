"""Synthetic end-to-end marked Python source, runtime, estimate and read-only report."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
from smoke_code import git
from smoke_dashboard_live import session
from smoke_otlp import run_receiver


def main():
    binary = os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu")
    catalog = Path("examples/pricing/synthetic.catalog").resolve()
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        repo = root / "repo"
        repo.mkdir()
        git(repo, "init", "-q", "--template=")
        (repo / "gateway.py").write_text("# aiseeu:callsite generate\nclient.responses.create(x)\n")
        (repo / "unused.py").write_text("# aiseeu:callsite unused\nclient.responses.create(x)\n")
        (repo / "duplicate.py").write_text("# aiseeu:callsite generate\nclient.responses.create(x)\n")
        git(repo, "add", ".")
        git(repo, "commit", "-qm", "synthetic marker")
        revision = git(repo, "rev-parse", "HEAD")
        db = root / "pilot.sqlite"
        run_receiver(db, revision=revision, retry_pair=True)
        before = hashlib.sha256(db.read_bytes()).hexdigest()
        args = [binary, "report", "source-cost", "--project", "pilot", "--revision", revision,
                "--repo", str(repo), "--callsite", "generate", "--db", str(db), "--catalog", str(catalog), "--file", "gateway.py"]
        data = json.loads(subprocess.check_output(args, text=True, timeout=15))
        assert data["source_location"]["language"] == "python"
        assert data["observed_attempts"] == 2 and data["confirmed_retries"] == 1
        assert data["known_estimated_cost_usd_micros"] == "200004"
        assert data["p95_duration_ms"] is not None and data["retry_policy_location"] is None
        assert data["verified_savings_usd_micros"] is None
        # Selected scope, exact marker association and no inferred location.
        inventory_args = [binary, "report", "callsites", "--project", "pilot", "--revision", revision,
                          "--repo", str(repo), "--db", str(db)]
        def inventory(*options):
            return json.loads(subprocess.check_output(inventory_args + list(options), text=True, timeout=15))

        result = inventory("--catalog", str(catalog), "--file", "gateway.py", "--file", "unused.py")
        assert result["observed_attempts"] == 2 and result["matched_attempts"] == 2
        assert result["runtime_only_attempts"] == result["ambiguous_attempts"] == 0
        rows = {row["callsite"]: row for row in result["callsites"]}
        assert rows["generate"]["state"] == "exact_marker_match"
        assert rows["generate"]["metrics"]["totals"]["known_estimated_cost_usd_micros"] == "200004"
        assert rows["generate"]["metrics"]["totals"]["confirmed_retries"] == 1
        assert rows["unused"]["state"] == "no_observed_attempts" and rows["unused"]["metrics"] is None
        assert result["actual_charges_usd_micros"] is None
        assert result["verified_savings_usd_micros"] is None
        no_price = inventory("--file", "gateway.py")
        assert no_price["callsites"][0]["metrics"]["totals"]["known_estimated_cost_usd_micros"] is None
        assert no_price["callsites"][0]["metrics"]["totals"]["unknown_cost_attempts"] == 2
        missing = inventory("--file", "unused.py")
        assert missing["matched_attempts"] == 0 and missing["runtime_only_attempts"] == 2
        assert missing["unattributed_runtime_metrics"]["totals"]["observed_attempts"] == 2
        ambiguous = inventory("--file", "gateway.py", "--file", "duplicate.py")
        assert ambiguous["matched_attempts"] == 0 and ambiguous["ambiguous_attempts"] == 2
        assert ambiguous["callsites"][0]["state"] == "ambiguous_marker"
        assert ambiguous["callsites"][0]["metrics"] is None
        assert len(ambiguous["callsites"][0]["locations"]) == 2
        review_args = inventory_args.copy()
        review_args[2] = "recommendations"

        def review(*options):
            return json.loads(subprocess.check_output(review_args + list(options), text=True, timeout=15))

        recommendations = review("--catalog", str(catalog), "--file", "gateway.py")
        assert recommendations["schema"] == "aiseeu.recommendation-review.v1"
        assert recommendations["verified_savings_usd_micros"] is None
        assert recommendations["callsite_coverage"][0]["sample_below_threshold"] is True
        candidates = recommendations["review_candidates"]
        assert len(candidates) == 1 and candidates[0]["rule"] == "inspect_confirmed_retries"
        assert candidates[0]["source_location"]["file"] == "gateway.py"
        assert candidates[0]["state"] == "review_required"
        assert candidates[0]["alternative_model"] is None
        assert candidates[0]["verified_savings_usd_micros"] is None
        assert review("--file", "gateway.py")["review_candidates"][0]["metrics"]["totals"]["known_estimated_cost_usd_micros"] is None
        assert review("--file", "gateway.py", "--file", "duplicate.py")["review_candidates"] == []
        assert review("--file", "unused.py")["review_candidates"] == []
        # Synthetic paired benchmark anchored to exact bytes of actual review output.
        review_path = root / "review.json"
        review_path.write_bytes(subprocess.check_output(
            review_args + ["--file", "gateway.py"], timeout=15))
        digest = hashlib.sha256(review_path.read_bytes()).hexdigest()
        baseline = {"fresh": True, "quality_pass": True, "terminal_error": False,
                    "attempts": 2, "failed_attempts": 1, "confirmed_retries": 1,
                    "latency_ms": 1000, "estimated_cost_usd_micros": 100}
        candidate = dict(baseline, attempts=1, failed_attempts=0, confirmed_retries=0,
                         latency_ms=500, estimated_cost_usd_micros=60)
        projection = {
            "schema": "aiseeu.recommendation-benchmark.v1", "project": "pilot",
            "baseline_revision": revision, "candidate_revision": revision,
            "callsite": "generate", "rule": "inspect_confirmed_retries",
            "review_sha256": digest, "workload_sha256": "a" * 64,
            "baseline_configuration": "baseline", "candidate_configuration": "candidate",
            "estimate_basis": "synthetic-catalog-v1",
            "cases": [{"case_id": f"case-{i}", "baseline": dict(baseline),
                       "candidate": dict(candidate)} for i in range(20)]
        }
        benchmark = root / "benchmark.json"
        validate_args = [
            binary, "report", "validate-recommendation", "--review", str(review_path),
            "--file", str(benchmark), "--project", "pilot", "--baseline-revision", revision,
            "--candidate-revision", revision, "--callsite", "generate", "--rule",
            "inspect_confirmed_retries", "--confirm-equivalent-workload"
        ]

        def validate():
            benchmark.write_text(json.dumps(projection))
            return json.loads(subprocess.check_output(validate_args, text=True, timeout=15))

        result = validate()
        assert result["status"] == "supported_in_reviewed_benchmark"
        assert result["candidate_minus_baseline"]["confirmed_retries"] == -20
        assert result["candidate_minus_baseline"]["estimated_cost_usd_micros"] == "-800"
        assert result["candidate_minus_baseline"]["case_latency_p95_ms"] == -500
        assert result["verified_savings_usd_micros"] is None
        assert result["review_sha256"] == digest
        projection["cases"][0]["candidate"]["quality_pass"] = False
        assert validate()["status"] == "refuted_by_benchmark_policy"
        projection["cases"][0]["candidate"]["quality_pass"] = True
        projection["cases"][0]["candidate"]["estimated_cost_usd_micros"] = None
        assert validate()["status"] == "insufficient_evidence"
        projection["cases"][0]["candidate"]["estimated_cost_usd_micros"] = 60
        assert validate()["status"] == "supported_in_reviewed_benchmark"
        absolute_binary = str(Path(binary).resolve())
        subprocess.run([absolute_binary, "init", "--project", "pilot"], cwd=repo,
                       check=True, capture_output=True, timeout=15)
        workspace = repo / ".aiseeu"
        (workspace / "telemetry.sqlite").write_bytes(db.read_bytes())
        (workspace / "pricing.catalog").write_bytes(catalog.read_bytes())
        subprocess.run([absolute_binary, "intelligence", "prepare", "--file", "gateway.py",
                        "--review", str(review_path), "--benchmark", str(benchmark),
                        "--candidate-revision", revision, "--callsite", "generate",
                        "--rule", "inspect_confirmed_retries", "--confirm-equivalent-workload",
                        "--apply"], cwd=repo, check=True, capture_output=True, timeout=15)
        stored = json.loads((workspace / "intelligence.snapshot.json").read_text())
        assert stored["tables"]["validation"][0][2] == "supported_in_reviewed_benchmark"
        assert stored["tables"]["validation"][0][10] == digest
        # Both real local transports expose only the approved compact projection.
        with session(Path(absolute_binary), repo, os.environ.copy()) as (_, api, _):
            page = api({"op": "intelligence", "view": "validation", "offset": 0})
            assert page["rows"] == stored["tables"]["validation"]
        messages = [
            {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
                "protocolVersion": "2025-11-25", "capabilities": {},
                "clientInfo": {"name": "fixture", "version": "1"}}},
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
            {"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
                "name": "get_recommendation_validation", "arguments": {"limit": 1}}},
        ]
        response = subprocess.run([absolute_binary, "mcp", "serve"], cwd=repo,
                                  input="".join(json.dumps(m)+"\n" for m in messages),
                                  text=True, capture_output=True, check=True, timeout=15)
        reply = json.loads(response.stdout.splitlines()[-1])
        assert json.loads(reply["result"]["content"][0]["text"])["rows"] == page["rows"]
        assert subprocess.run(validate_args[:-1], capture_output=True,
                              timeout=15).returncode != 0
        review_path.write_bytes(review_path.read_bytes() + b" ")
        assert subprocess.run(validate_args, capture_output=True,
                              timeout=15).returncode != 0
        projection["review_sha256"] = hashlib.sha256(review_path.read_bytes()).hexdigest()
        projection["cases"][0]["case_id"] = projection["cases"][1]["case_id"]
        benchmark.write_text(json.dumps(projection))
        assert subprocess.run(validate_args, capture_output=True,
                              timeout=15).returncode != 0
        wrong_scope = inventory_args.copy()
        wrong_scope[wrong_scope.index("--revision") + 1] = "0" * 40
        assert subprocess.run(wrong_scope + ["--file", "gateway.py"],
                              capture_output=True, timeout=15).returncode != 0
        assert hashlib.sha256(db.read_bytes()).hexdigest() == before
        print("Marked non-Go source-cost report smoke passed")


if __name__ == "__main__":
    main()
