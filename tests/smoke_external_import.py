"""Synthetic tests for read-only vendor and framework adapters; no credentials."""
import json
from pathlib import Path
import subprocess
import tempfile
from types import SimpleNamespace
from unittest.mock import Mock
import sys
import os

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from export_observability import collect
from normalize_framework_export import collect as collect_local

REV = "a" * 40
BASE = {"project": "pilot", "revision": REV, "environment": "staging", "start": "2026-01-01T00:00:00Z", "end": "2026-01-01T01:00:00Z"}
META = {"aiseeu.project_id": "pilot", "aiseeu.revision": REV, "aiseeu.operation_id": "op1", "aiseeu.attempt_id": "attempt1", "aiseeu.callsite": "generate", "aiseeu.outcome": "timeout", "gen_ai.provider.name": "google", "prompt": "do-not-retain"}
START = "2026-01-01T00:00:01Z"
END = "2026-01-01T00:00:02Z"


def main():
    dd = {"id": "dd-id", "attributes": {"attributes": META, "start_timestamp": START, "end_timestamp": END}}
    lf = {"id": "lf-id", "type": "GENERATION", "metadata": META, "startTime": START, "endTime": END}
    binary = Path(os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu")).resolve()
    if not binary.exists():
        subprocess.run(["cargo", "build", "--locked", "-p", "aiseeu-cli"], check=True)
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        db = root / "db.sqlite"
        export = root / "normalized.json"
        def run(*args, ok=True):
            p = subprocess.run([str(binary), "import", "telemetry", "--project", "pilot", "--revision", REV, "--db", str(db), "--file", str(export), *args], capture_output=True, text=True, timeout=15)
            assert (p.returncode == 0) == ok, p.stderr
            return p.stdout
        for source, row in [("datadog", dd), ("langfuse", lf)]:
            cursor = {"page": {"after": "next"}} if source == "datadog" else {"cursor": "next"}
            fetch = Mock(side_effect=[{"data": [], "meta": cursor}, {"data": [row], "meta": {}}])
            result = collect(SimpleNamespace(source=source, region="eu", **BASE), fetch, {})
            assert len(result["attempts"]) == 1 and fetch.call_count == 2
            assert "do-not-retain" not in json.dumps(result)
            assert result["attempts"][0]["duration_ms"] == 1000
            export.write_text(json.dumps(result))
            assert json.loads(run())["db_written"] is False
            if source == "datadog":
                assert not db.exists()
                assert json.loads(run("--apply"))["inserted"] == 1
                assert json.loads(run("--apply"))["duplicates"] == 1
            else:
                # No mixed-source append to a Datadog database.
                run("--apply", ok=False)
        # Each source is isolated; local exports must attest individual attempts.
        for source in ("langsmith", "litellm"):
            meta = dict(META, **{"aiseeu.record_kind": "provider_attempt", "aiseeu.environment": "staging"})
            if source == "langsmith":
                valid = {"id": "external-id", "run_type": "llm", "extra": {"metadata": meta},
                         "start_time": START, "end_time": END, "inputs": {"prompt": "do-not-retain"}}
                logical = dict(valid, run_type="chain")
            else:
                valid = {"request_id": "external-id", "metadata": meta, "startTime": START, "endTime": END,
                         "spend": 1.23, "response": "do-not-retain"}
                logical = dict(valid, metadata=dict(meta, **{"aiseeu.record_kind": "logical_request"}))
            foreign_meta = dict(meta, **{"aiseeu.environment": "production"})
            foreign = (dict(valid, extra={"metadata": foreign_meta}) if source == "langsmith"
                       else dict(valid, metadata=foreign_meta))
            raw = root / (source + ".json")
            raw.write_text(json.dumps([valid, logical, foreign, {"invalid": True}]))
            normalized = collect_local(SimpleNamespace(source=source, file=raw, **BASE))
            assert normalized["source"] == source and normalized["skipped_rows"] == 3
            assert normalized["complete_query"] is False
            assert len(normalized["attempts"]) == 1
            assert "do-not-retain" not in json.dumps(normalized)
            assert "spend" not in json.dumps(normalized)
            export.write_text(json.dumps(normalized))
            run("--apply", ok=False)  # mixed source rejected
            db = root / (source + ".sqlite")
            assert json.loads(run())["db_written"] is False and not db.exists()
            assert json.loads(run("--apply"))["inserted"] == 1
            assert json.loads(run("--apply"))["duplicates"] == 1
            # Invalid metadata does not fabricate a run.
            raw.write_text(json.dumps([logical, foreign]))
            assert collect_local(SimpleNamespace(source=source, file=raw, **BASE))["attempts"] == []
            db = root / "db.sqlite"
        print("External telemetry adapter and import smoke passed")


if __name__ == "__main__":
    main()
