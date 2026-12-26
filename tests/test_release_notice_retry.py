"""Offline retry contract: never skip required license evidence."""
import io
from pathlib import Path
import sys
import unittest
from unittest.mock import patch
import urllib.error

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from prepare_release_evidence import fetch_notice

URL = "https://raw.githubusercontent.com/example/project/" + "a" * 40 + "/LICENSE"


def http_error(code):
    return urllib.error.HTTPError(URL, code, "synthetic", {}, None)


class NoticeRetryTest(unittest.TestCase):
    def test_transient_then_success_preserves_pinned_url_and_bytes(self):
        with patch("prepare_release_evidence.urllib.request.urlopen",
                   side_effect=[http_error(503), io.BytesIO(b"license")]) as fetch, \
             patch("prepare_release_evidence.time.sleep") as sleep:
            self.assertEqual(fetch_notice(URL), b"license")
            self.assertEqual(fetch.call_count, 2)
            self.assertTrue(all(call.args == (URL,) and call.kwargs == {"timeout": 15}
                                for call in fetch.call_args_list))
            sleep.assert_called_once_with(1)

    def test_persistent_failure_is_not_suppressed(self):
        with patch("prepare_release_evidence.urllib.request.urlopen",
                   side_effect=http_error(503)) as fetch, \
             patch("prepare_release_evidence.time.sleep"):
            with self.assertRaises(urllib.error.HTTPError):
                fetch_notice(URL)
            self.assertEqual(fetch.call_count, 4)

    def test_not_found_is_not_retried(self):
        with patch("prepare_release_evidence.urllib.request.urlopen",
                   side_effect=http_error(404)) as fetch, \
             patch("prepare_release_evidence.time.sleep") as sleep:
            with self.assertRaises(urllib.error.HTTPError):
                fetch_notice(URL)
            fetch.assert_called_once()
            sleep.assert_not_called()


if __name__ == "__main__":
    unittest.main()
