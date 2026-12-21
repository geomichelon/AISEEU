#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
import hashlib
import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "scripts"))
from verify_notarization import verify


class NotarizationEvidenceTest(unittest.TestCase):
    def test_accept_only_matching_accepted_binary(self):
        with tempfile.TemporaryDirectory() as tmp:
            binary = pathlib.Path(tmp) / "aiseeu"
            evidence = pathlib.Path(tmp) / "evidence.json"
            binary.write_bytes(b"synthetic fixture")
            data = {
                "schema": "aiseeu.apple-notarization.v1",
                "status": "Accepted",
                "ticket": "online",
                "submission_id": "00000000-0000-4000-8000-000000000000",
                "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
            }
            evidence.write_text(json.dumps(data))
            verify(binary, evidence)
            binary.write_bytes(b"tampered")
            with self.assertRaises(ValueError):
                verify(binary, evidence)
            binary.write_bytes(b"synthetic fixture")
            data["status"] = "Invalid"
            evidence.write_text(json.dumps(data))
            with self.assertRaises(ValueError):
                verify(binary, evidence)


if __name__ == "__main__":
    unittest.main()
