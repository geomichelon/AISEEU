"""SPDX-License-Identifier: Apache-2.0
Official MCP client transport acceptance; no model calls or credentials.
Run from the repository root after cargo build --locked -p aiseeu-cli.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import queue
import re
import shutil
import subprocess
import tempfile
import threading

from smoke_code import git
from smoke_otlp import run_receiver

TOOLS = {
    "list_findings", "get_finding", "list_evidence", "get_evidence",
    "get_project_health", "get_report",
}


def client_env(root):
    home = root / "home"
    home.mkdir()
    for name in (".codex", ".claude", ".config", ".local/share", ".cache"):
        (home / name).mkdir(parents=True)
    # Deliberately do not inherit API keys, cloud credentials or user configuration.
    env = {k: os.environ[k] for k in ("PATH", "LANG", "LC_ALL", "SystemRoot")
           if k in os.environ}
    env.update({
        "HOME": str(home), "USERPROFILE": str(home),
        "CODEX_HOME": str(home / ".codex"),
        "CLAUDE_CONFIG_DIR": str(home / ".claude"),
        "XDG_CONFIG_HOME": str(home / ".config"),
        "XDG_DATA_HOME": str(home / ".local" / "share"),
        "XDG_CACHE_HOME": str(home / ".cache"),
        "DISABLE_TELEMETRY": "1", "DISABLE_ERROR_REPORTING": "1",
        "DISABLE_AUTOUPDATER": "1", "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
        "CI": "true", "NO_COLOR": "1",
    })
    return env


def command(args, cwd, env):
    result = subprocess.run(args, cwd=cwd, env=env, text=True,
                            capture_output=True, timeout=90)
    if result.returncode:
        # This environment contains only synthetic data and no credentials.
        raise RuntimeError(f"{args[1:3]} exited {result.returncode}: {result.stdout}{result.stderr}")
    return result.stdout + result.stderr


def codex_test(exe, args, repo, env):
    command([exe, "mcp", "add", "aiseeu", "--", *args], repo, env)
    # App-server is the actual Codex client, not a replacement MCP implementation.
    with subprocess.Popen([exe, "app-server"], cwd=repo, env=env,
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL, text=True, bufsize=1) as process:
        lines = queue.Queue()

        def reader():
            for line in process.stdout:
                lines.put(line)
            lines.put(None)

        threading.Thread(target=reader, daemon=True).start()

        def send(message):
            process.stdin.write(json.dumps(message) + "\n")
            process.stdin.flush()

        def rpc(i, method, params):
            send({"id": i, "method": method, "params": params})
            import time
            deadline = time.monotonic() + 90
            while True:
                remaining = deadline - time.monotonic()
                if remaining <= 0:
                    raise TimeoutError(method)
                line = lines.get(timeout=remaining)
                if line is None:
                    raise RuntimeError(f"Codex exited before {method}")
                message = json.loads(line)
                if message.get("id") == i and ("result" in message or "error" in message):
                    if "error" in message:
                        raise RuntimeError(f"{method}: {message['error']}")
                    return message["result"]

        try:
            rpc(1, "initialize", {"clientInfo": {
                "name": "aiseeu-acceptance", "version": "1.0.0"}})
            send({"method": "initialized"})
            status = rpc(2, "mcpServerStatus/list", {"serverName": "aiseeu"})
            server = next(s for s in status["data"] if s["name"] == "aiseeu")
            assert set(server["tools"]) == TOOLS, server["tools"].keys()
            print("Codex: actual MCP client discovered all six tools.", flush=True)
            thread = rpc(3, "thread/start", {"cwd": str(repo), "ephemeral": True})
            result = rpc(4, "mcpServer/tool/call", {
                "threadId": thread["thread"]["id"], "server": "aiseeu",
                "tool": "get_report", "arguments": {"format": "json"},
            })
            assert not result.get("isError"), result
            report = json.loads(next(c["text"] for c in result["content"]
                                     if c["type"] == "text"))
            assert report["schema_version"] == "aiseeu.retry-cost.v1"
            assert report["finding"]["known_cost_usd_micros"] == "200004"
            assert report["finding"]["known_retry_cost_usd_micros"] == "100002"
            assert report["finding"]["verified_savings_usd_micros"] is None
            print("Codex: direct MCP tool call returned expected synthetic report.", flush=True)
        finally:
            process.terminate()
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


def claude_test(exe, args, repo, env):
    command([exe, "mcp", "add", "--transport", "stdio", "--scope", "local",
             "aiseeu", "--", *args], repo, env)
    status = command([exe, "mcp", "get", "aiseeu"], repo, env)
    # The CLI can exit successfully even if the server failed to connect.
    # Require its positive connection status (not simply configuration presence).
    assert re.search(r"(?im)^.*(?:status:|✔|✓)\s*(?:✔\s*|✓\s*)?connected\s*$",
                     status), status
    print("Claude Code: actual MCP client reports Connected.", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("client", choices=["codex", "claude"])
    opts = parser.parse_args()
    exe = shutil.which(opts.client)
    if not exe:
        raise SystemExit(f"Official {opts.client} CLI must be installed first")
    exe = str(Path(exe).absolute())
    base = Path.cwd()
    binary = base / "target/debug/aiseeu"
    if not binary.is_file():
        raise SystemExit("Build the AISeeU CLI first: cargo build --locked -p aiseeu-cli")
    with tempfile.TemporaryDirectory(prefix="aiseeu-official-mcp-") as tmp:
        root = Path(tmp)
        repo = root / "repo"
        repo.mkdir()
        git(repo, "init", "-q")
        (repo / "retry.go").write_bytes((base / "examples/go/retry.go").read_bytes())
        git(repo, "add", "retry.go")
        git(repo, "commit", "-qm", "synthetic source")
        revision = git(repo, "rev-parse", "HEAD")
        db = root / "pilot.sqlite"
        run_receiver(db, revision=revision, retry_pair=True)
        before = hashlib.sha256(db.read_bytes()).hexdigest()
        args = [str(binary), "mcp", "serve", "--project", "pilot", "--revision",
                revision, "--repo", str(repo), "--callsite", "generate",
                "--db", str(db), "--catalog", str(base / "examples/pricing/synthetic.catalog"),
                "--file", "retry.go"]
        env = client_env(root)
        print(command([exe, "--version"], repo, env).strip(), flush=True)
        (codex_test if opts.client == "codex" else claude_test)(exe, args, repo, env)
        assert hashlib.sha256(db.read_bytes()).hexdigest() == before
        assert not git(repo, "status", "--porcelain")
        print("Synthetic SQLite and Git worktree unchanged. No model turn requested.")


if __name__ == "__main__":
    main()
