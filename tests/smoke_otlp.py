"""SPDX-License-Identifier: Apache-2.0
Development-only socket smoke test using the built CLI and a synthetic protobuf.
No external network or third-party Python packages.
"""
import os
import re
import selectors
import signal
import subprocess
import tempfile
from pathlib import Path
import urllib.request


def varint(value):
    result = bytearray()
    while value > 127:
        result.append((value & 127) | 128)
        value >>= 7
    result.append(value)
    return bytes(result)


def field(number, data):
    return varint((number << 3) | 2) + varint(len(data)) + data


def fixed64(number, value):
    return varint((number << 3) | 1) + value.to_bytes(8, "little")


def attribute(key, text):
    # KeyValue.key = 1, KeyValue.value = 2, AnyValue.string_value = 1.
    return field(9, field(1, key.encode()) + field(2, field(1, text.encode())))


def int_attribute(key, number):
    # AnyValue.int_value = field 3, wire type 0.
    return field(9, field(1, key.encode()) + field(2, varint(3 << 3) + varint(number)))


def synthetic_span(revision, n, retry_pair, provider="google", start_seconds=0):
    # Official Span fields: trace_id=1, span_id=2, name=5,
    # start_time_unix_nano=7, end_time_unix_nano=8, attributes=9.
    extra = {}
    if retry_pair:
        extra["aiseeu.outcome"] = "timeout" if n == 1 else "success"
        if n == 2:
            extra["aiseeu.retry_of_attempt_id"] = "attempt-1"
    return (
        field(1, bytes([1]) * 16)
        + field(2, bytes([n]) * 8)
        + field(5, b"synthetic-attempt")
        + fixed64(7, (start_seconds + n) * 1_000_000_000)
        + fixed64(8, (start_seconds + n) * 1_000_000_000 + 20_000_000)
        + b"".join(
            attribute(key, text)
            for key, text in {
                "aiseeu.project_id": "pilot",
                "aiseeu.revision": revision,
                "aiseeu.operation_id": "op-1",
                "aiseeu.attempt_id": f"attempt-{n}",
                "aiseeu.callsite": "generate",
                "gen_ai.provider.name": provider,
                "gen_ai.request.model": "gemini-fixture",
                "aiseeu.pricing_profile": "image",
                "aiseeu.usage.image_resolution": "2K",
                **extra,
            }.items()
        )
        + int_attribute("gen_ai.usage.input_tokens", 1)
        + int_attribute("gen_ai.usage.output_tokens", 10000)
        + int_attribute("aiseeu.usage.output_text_tokens", 1)
        + int_attribute("aiseeu.usage.output_images", 1)
    )


def synthetic_export(revision="rev-1", retry_pair=False, provider="google", start_seconds=0):
    spans = [synthetic_span(revision, 1, retry_pair, provider, start_seconds)]
    if retry_pair:
        spans.append(synthetic_span(revision, 2, retry_pair, provider, start_seconds))
    # ExportTraceServiceRequest.resource_spans=1;
    # ResourceSpans.scope_spans=2; ScopeSpans.spans=2.
    return field(1, field(2, b''.join(field(2, span) for span in spans)))


def run_receiver(db=None, initial=0, revision="rev-1", retry_pair=False, provider="google", start_seconds=0):
    args = [] if db is None else ["--db", str(db)]
    mode = "volatile" if db is None else "sqlite"
    with subprocess.Popen(
        [
            os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu"),
            "ingest",
            "serve",
            "--project",
            "pilot",
            "--revision",
            revision,
            "--listen",
            "127.0.0.1:0",
        ] + args,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    ) as process:
        try:
            with selectors.DefaultSelector() as selector:
                selector.register(process.stdout, selectors.EVENT_READ)
                if not selector.select(10):
                    raise RuntimeError("receiver readiness timeout")
                line = process.stdout.readline()
            match = re.search(r"http://127\.0\.0\.1:(\d+)/v1/traces", line)
            if not match:
                raise RuntimeError("receiver did not report an ephemeral loopback endpoint")
            base = f"http://127.0.0.1:{match.group(1)}"
            # Explicitly avoid using proxy environment settings for loopback.
            opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
            with opener.open(base + "/health", timeout=3) as response:
                assert response.read() == f"mode={mode}\nunique_attempts={initial}\n".encode()
            payload = synthetic_export(revision, retry_pair, provider, start_seconds)
            for _ in range(2):
                request = urllib.request.Request(
                    base + "/v1/traces",
                    data=payload,
                    headers={"Content-Type": "application/x-protobuf"},
                    method="POST",
                )
                with opener.open(request, timeout=3) as response:
                    assert response.status == 200
                    assert response.headers["Content-Type"] == "application/x-protobuf"
                    assert response.read() == b""  # no partial failure
            with opener.open(base + "/health", timeout=3) as response:
                assert response.read() == f"mode={mode}\nunique_attempts={2 if retry_pair else 1}\n".encode()
            print(f"Loopback OTLP protobuf ingestion and replay smoke passed ({mode}, initial={initial}).")
        finally:
            if process.poll() is None:
                process.send_signal(signal.SIGINT)
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()


def main():
    run_receiver()
    with tempfile.TemporaryDirectory() as directory:
        db = Path(directory) / "pilot.sqlite"
        run_receiver(db)
        run_receiver(db, initial=1)
        args = [
            os.environ.get("AISEEU_TEST_BINARY", "target/debug/aiseeu"), "cost", "estimate", "--project", "pilot",
            "--revision", "rev-1", "--db", str(db),
            "--catalog", "examples/pricing/synthetic.catalog",
        ]
        report = subprocess.check_output(args, text=True, timeout=10)
        assert "Known-cost attempts: 1/1" in report
        assert "Known estimated cost subtotal: USD 0.100002" in report
        assert "Catalog: fixture-v1 / provenance: synthetic" in report
        assert "google/gemini-fixture/image/2K" in report
        assert report == subprocess.check_output(args, text=True, timeout=10)
        print("Read-only SQLite pricing smoke passed (synthetic image + separate text tokens).")


if __name__ == "__main__":
    main()
