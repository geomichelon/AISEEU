"""SPDX-License-Identifier: Apache-2.0
Golden synthetic Git -> Go -> OTLP -> SQLite -> pricing -> retry-cost finding.
"""
from pathlib import Path
import json
import os
import hashlib
import subprocess
import tempfile
from smoke_otlp import run_receiver


def git(repo, *args):
    return subprocess.check_output(
        ["git", "-C", str(repo), "-c", "user.email=fixture@example.invalid",
         "-c", "user.name=Synthetic Fixture", "-c", "commit.gpgsign=false", *args],
        text=True, timeout=10,
    ).strip()


def main():
    with tempfile.TemporaryDirectory() as directory:
        repo = Path(directory) / "repo"
        repo.mkdir()
        git(repo, "init", "-q")
        source = Path("examples/go/retry.go").read_text()
        (repo / "retry.go").write_text(source)
        git(repo, "add", "retry.go")
        git(repo, "commit", "-qm", "synthetic source")
        revision = git(repo, "rev-parse", "HEAD")
        # Working-tree edits must not affect the selected committed blob.
        (repo / "retry.go").write_text("not Go source")
        db = Path(directory) / "pilot.sqlite"
        run_receiver(db, revision=revision, retry_pair=True)
        run_receiver(db, initial=2, revision=revision, retry_pair=True)
        common = ["--project", "pilot", "--revision", revision, "--repo", str(repo)]
        base = [os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu")]
        scan = subprocess.check_output(base + ["code", "scan"] + common + ["--file", "retry.go"], text=True, timeout=10)
        assert "explicit markers: 1" in scan
        assert "Selector: GenerateContent; invocation:" in scan
        args = base + ["analyze", "retry-cost"] + common + [
            "--callsite", "generate", "--db", str(db),
            "--catalog", "examples/pricing/synthetic.catalog", "--file", "retry.go",
        ]
        report = subprocess.check_output(args, text=True, timeout=10)
        assert "Retry-cost evidence: retry.go:" in report
        assert "Confirmed retries: 1" in report
        assert "Timeout-related retries: 1" in report
        assert "Known-cost attempts: 2/2" in report
        assert "Known estimated cost subtotal: USD 0.200004" in report
        assert "Known confirmed-retry cost subtotal: USD 0.100002" in report
        assert "Actual charges and savings: unknown" in report
        assert report == subprocess.check_output(args, text=True, timeout=10)
        # JSON and Markdown use the same snapshot and MCP exposes only read-only tools.
        suffix = ["--callsite", "generate", "--db", str(db), "--catalog", "examples/pricing/synthetic.catalog"]
        report_args = base + ["report", "retry-cost"] + common + suffix
        digest = hashlib.sha256(db.read_bytes()).hexdigest()
        structured = json.loads(subprocess.check_output(report_args + ["--format", "json", "--file", "retry.go"], text=True, timeout=10))
        assert structured["schema_version"] == "aiseeu.retry-cost.v1"
        assert structured["status"] == "finding"
        assert structured["finding"]["known_cost_usd_micros"] == "200004"
        assert structured["finding"]["known_retry_cost_usd_micros"] == "100002"
        assert structured["finding"]["verified_savings_usd_micros"] is None
        assert structured["finding"]["evidence_count"] == 2
        assert hashlib.sha256(db.read_bytes()).hexdigest() == digest
        md = subprocess.check_output(report_args + ["--format", "markdown", "--file", "retry.go"], text=True, timeout=10)
        assert "| Known estimated cost (USD micros) | 200004 |" in md
        assert "| Timeout-related retries | 1 |" in md
        id0 = structured["finding"]["evidence_ids_preview"][0]
        mcp = base + ["mcp", "serve"] + common + suffix + ["--file", "retry.go"]

        def request(i, method, params=None):
            obj = {"jsonrpc": "2.0", "id": i, "method": method}
            if params is not None:
                obj["params"] = params
            return obj

        def call(i, name, arguments):
            return request(i, "tools/call", {"name": name, "arguments": arguments})

        messages = [
            request(0, "tools/list"),
            request(1, "initialize", {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "synthetic-client", "version": "1"}}),
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
            request(2, "tools/list"),
            call(3, "get_report", {"format": "json"}),
            call(4, "get_report", {"format": "markdown"}),
            call(5, "get_evidence", {"id": id0}),
            call(6, "get_project_health", {}),
            call(7, "get_finding", {"id": "retry-cost"}),
            call(8, "list_evidence", {}),
            call(9, "get_evidence", {"id": "foreign"}),
            call(10, "get_report", {"format": "json", "path": "/etc/passwd"}),
            call(11, "run_command", {"command": "touch x"}),
            request(12, "ping"),
            call(13, "list_findings", {}),
        ]
        result = subprocess.run(mcp, input="not-json\n" + "".join(json.dumps(m) + "\n" for m in messages), text=True, capture_output=True, timeout=10, check=True)
        replies = {row["id"]: row for row in map(json.loads, result.stdout.splitlines())}
        assert replies[None]["error"]["code"] == -32700
        assert replies[0]["error"]["code"] == -32002
        assert replies[1]["result"]["protocolVersion"] == "2025-11-25"
        assert all(t["annotations"]["readOnlyHint"] for t in replies[2]["result"]["tools"])
        assert len(replies[2]["result"]["tools"]) == 6
        assert json.loads(replies[3]["result"]["content"][0]["text"]) == structured
        assert replies[4]["result"]["content"][0]["text"] == md
        assert json.loads(replies[5]["result"]["content"][0]["text"])["event_id"] == id0
        assert json.loads(replies[6]["result"]["content"][0]["text"])["scope"]["revision"] == revision
        assert json.loads(replies[7]["result"]["content"][0]["text"]) == structured["finding"]
        assert json.loads(replies[8]["result"]["content"][0]["text"])["total"] == 2
        assert replies[9]["result"]["isError"] is True
        assert replies[10]["error"]["code"] == -32602
        assert replies[11]["error"]["code"] == -32602
        assert replies[12]["result"] == {}
        assert json.loads(replies[13]["result"]["content"][0]["text"])["findings"] == [structured["finding"]]
        assert hashlib.sha256(db.read_bytes()).hexdigest() == digest
        oversized = subprocess.run(mcp, input="x" * 65537 + "\n", text=True, capture_output=True, timeout=10)
        assert oversized.returncode != 0 and not oversized.stdout
        print("JSON/Markdown parity and read-only MCP lifecycle, tool and privacy smoke passed.")
        # Stale scope cannot read the same database and old git source stays immutable.
        (repo / "retry.go").write_text(source.replace("GenerateContent", "OtherMethod"))
        (repo / "duplicate.go").write_text(source)
        git(repo, "add", "retry.go", "duplicate.go")
        git(repo, "commit", "-qm", "changed source")
        new_revision = git(repo, "rev-parse", "HEAD")
        stale = [new_revision if arg == revision else arg for arg in args]
        assert subprocess.run(stale, capture_output=True, timeout=10).returncode != 0
        old = subprocess.check_output(args, text=True, timeout=10)
        assert old == report
        invalid = base + ["code", "scan"] + common + ["--file", "../retry.go"]
        assert subprocess.run(invalid, capture_output=True, timeout=10).returncode != 0
        assert subprocess.run(base + ["code", "scan"] + common + ["--file", "absent.go"], capture_output=True, timeout=10).returncode != 0
        print("Committed Go source + OTLP + SQLite + pricing golden correlation passed.")


if __name__ == "__main__":
    main()
