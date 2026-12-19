"""SPDX-License-Identifier: Apache-2.0
Shared strict JSON, limits and redirect policy for billing exporters.
"""
from decimal import Decimal
import json
from pathlib import Path
from urllib.request import HTTPRedirectHandler

DAY = 86400
MAX_BYTES = 8 * 1024 * 1024
MAX_PAGES = 32
MAX_ROWS = 10000
MAX_I64 = 2**63 - 1


def require(condition, message):
    if not condition:
        raise ValueError(message)


def integer(v):
    require(type(v) is int and 0 <= v <= MAX_I64, "invalid integer")
    return v


def label(v):
    require(v is None or (isinstance(v, str) and 0 < len(v) <= 256
                          and all(32 <= ord(c) <= 126 for c in v)), "invalid group label")
    return v


def decode(data):
    require(len(data) <= MAX_BYTES, "input exceeds byte limit")

    def pairs(items):
        out = {}
        for key, value in items:
            require(key not in out, "duplicate JSON field")
            out[key] = value
        return out

    def nonfinite(_):
        raise ValueError("nonfinite JSON")

    return json.loads(data, parse_float=Decimal, parse_constant=nonfinite, object_pairs_hook=pairs)


def load(path):
    with Path(path).open("rb") as f:
        return decode(f.read(MAX_BYTES + 1))


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


