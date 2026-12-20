"""SPDX-License-Identifier: Apache-2.0
Synthetic Phoenix traces and exact-span annotation coverage, no network.
"""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from normalize_phoenix import collect, quality

REV = "a" * 40
START = "2026-01-01T00:00:00Z"
END = "2026-01-01T00:01:00Z"
SPAN = "1" * 16
TRACE = "2" * 32
PREFIX = "attributes."
BASE = {
    "context.span_id": SPAN, "context.trace_id": TRACE,
    "start_time": "2026-01-01T00:00:01Z", "end_time": "2026-01-01T00:00:02Z",
    "span_kind": "LLM", "status_code": "ERROR",
    PREFIX + "openinference.span.kind": "LLM",
    PREFIX + "aiseeu.project_id": "pilot", PREFIX + "aiseeu.revision": REV,
    PREFIX + "aiseeu.environment": "staging", PREFIX + "aiseeu.record_kind": "provider_attempt",
    PREFIX + "aiseeu.operation_id": "op", PREFIX + "aiseeu.attempt_id": "attempt1",
    PREFIX + "aiseeu.callsite": "generate", PREFIX + "aiseeu.outcome": "timeout",
    PREFIX + "llm.provider": "aws", PREFIX + "llm.system": "anthropic",
    PREFIX + "llm.request.model_name": "fixture-model",
    PREFIX + "llm.response.model_name": "fixture-model",
    PREFIX + "llm.token_count.prompt": 50.0, PREFIX + "llm.token_count.completion": 10,
    PREFIX + "aiseeu.pricing_profile": "fixture-profile",
    PREFIX + "input.value": "private-content", PREFIX + "output.value": "private-content",
}
ANNOTATION = {"span_id": SPAN, "name": "private-criterion", "annotator_kind": "HUMAN",
              "result": {"score": 0.8, "explanation": "private-content",
                         "label": "private-content"}}


def project(rows):
    return collect(rows, "pilot", REV, "staging", START, END)


def offline_checks():
    second = dict(BASE, **{"context.span_id": "3" * 16, "status_code": "OK",
                          PREFIX + "aiseeu.attempt_id": "attempt2",
                          PREFIX + "aiseeu.outcome": "success",
                          PREFIX + "aiseeu.retry_of_attempt_id": "attempt1",
                          PREFIX + "llm.response.model_name": "fallback-model"})
    chain = dict(BASE, **{"span_kind": "CHAIN", PREFIX + "openinference.span.kind": "CHAIN"})
    foreign = dict(BASE, **{PREFIX + "aiseeu.environment": "production"})
    conflict = dict(BASE, **{PREFIX + "gen_ai.usage.input_tokens": 51})
    boundary = dict(BASE, end_time="2026-01-01T00:01:01Z")
    result, span_map = project([BASE, second, chain, foreign, conflict, boundary])
    assert len(result["attempts"]) == 2 and result["skipped_rows"] == 4
    first, fallback = result["attempts"]
    assert first["provider"] == "aws.bedrock" and first["input_tokens"] == 50
    assert first["duration_ms"] == 1000 and first["outcome"] == "timeout"
    assert fallback["retry_of"] == "attempt1" and "pricing_profile" not in fallback
    assert "private-content" not in json.dumps(result)
    scores = quality([ANNOTATION], span_map, "pilot", REV, "private-criterion", "HUMAN", "relevance")
    assert scores["cells"][0]["score_ppm"] == 800000
    assert scores["cells"][0]["event_id"] == first["event_id"]
    assert scores["cells"][1]["annotated"] is False
    assert "private" not in json.dumps(scores)
    for rows in ([BASE, BASE], [foreign], [conflict]):
        try:
            project(rows)
        except ValueError:
            continue
        raise AssertionError("invalid trace grid accepted")
    for annotations in ([ANNOTATION, ANNOTATION],
                        [dict(ANNOTATION, span_id="4" * 16)],
                        [dict(ANNOTATION, result={"score": 5})]):
        try:
            quality(annotations, span_map, "pilot", REV, "private-criterion", "HUMAN", "relevance")
        except ValueError:
            continue
        raise AssertionError("invalid annotation accepted")
    print("Phoenix projection: scope, attempts, token mapping, fallback pricing and annotation privacy passed.")
    return result, scores


def rust_checks(result, scores):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        binary = os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu")
        export = root / "attempts.json"
        db = root / "phoenix.sqlite"
        export.write_text(json.dumps(result))
        args = [binary, "import", "telemetry", "--project", "pilot", "--revision", REV,
                "--db", str(db), "--file", str(export)]

        def run(argv, ok=True):
            p = subprocess.run(argv, capture_output=True, text=True, timeout=10)
            assert (p.returncode == 0) == ok, p.stderr
            return json.loads(p.stdout) if ok else None

        assert run(args)["validated_rows"] == 2 and not db.exists()
        assert run(args + ["--apply"])["inserted"] == 2
        assert run(args + ["--apply"])["duplicates"] == 2
        foreign = dict(result, source="langfuse")
        export.write_text(json.dumps(foreign))
        run(args + ["--apply"], ok=False)
        report_path = root / "quality.json"
        report_path.write_text(json.dumps(scores))
        quality_args = [binary, "eval", "phoenix", "--file", str(report_path), "--project", "pilot",
                        "--revision", REV, "--criterion", "relevance"]
        report = run(quality_args)
        assert report["total"] == {"selected_attempts": 2, "annotated_attempts": 1,
                                   "scored_attempts": 1, "mean_score_ppm": 800000}
        assert report["callsites"][0]["callsite"] == "generate"
        assert "private" not in json.dumps(report)
        report_path.write_text(json.dumps(dict(scores, cells=scores["cells"] * 2)))
        run(quality_args, ok=False)
        report_path.write_text(json.dumps(dict(scores, revision="b" * 40)))
        run(quality_args, ok=False)
        unannotated = copy.deepcopy(scores)
        for cell in unannotated["cells"]:
            cell["annotated"] = False
            cell["score_ppm"] = None
        report_path.write_text(json.dumps(unannotated))
        assert run(quality_args)["total"]["mean_score_ppm"] is None
        print("Phoenix runtime replay, source isolation and read-only annotation coverage passed.")


if __name__ == "__main__":
    values = offline_checks()
    if "--offline-only" not in sys.argv:
        rust_checks(*values)
