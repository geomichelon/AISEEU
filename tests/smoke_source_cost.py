"""Synthetic end-to-end marked Python source, runtime, estimate and read-only report."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
from smoke_code import git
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
        wrong_scope = inventory_args.copy()
        wrong_scope[wrong_scope.index("--revision") + 1] = "0" * 40
        assert subprocess.run(wrong_scope + ["--file", "gateway.py"],
                              capture_output=True, timeout=15).returncode != 0
        assert hashlib.sha256(db.read_bytes()).hexdigest() == before
        print("Marked non-Go source-cost report smoke passed")


if __name__ == "__main__":
    main()
