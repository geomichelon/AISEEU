"""SPDX-License-Identifier: Apache-2.0
Offline projection of a single owner-reviewed Azure MCA ActualCost CSV.
"""
import argparse
import csv
from datetime import date
from decimal import Decimal, ROUND_HALF_UP, localcontext
import io
import json
from pathlib import Path
import re
import sys

MAX_BYTES = 64 * 1024 * 1024
MAX_ROWS = 200_000
MAX_GROUPS = 10_000
RESOURCE = re.compile(
    r"/subscriptions/([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})"
    r"/resourcegroups/[a-z0-9._()-]{1,90}/providers/microsoft\.cognitiveservices/accounts/"
    r"[a-z0-9._()-]{1,90}"
)
REQUIRED = set(("resourceid", "subscriptionid", "date", "meterid", "chargetype",
                "pricingmodel", "publishertype", "costinbillingcurrency",
                "billingcurrency", "costallocationrulename"))
EPOCH = date(1970, 1, 1)


def day(raw):
    if not re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}", raw):
        raise ValueError("expected ISO date")
    d = date.fromisoformat(raw)
    if d < EPOCH:
        raise ValueError("date precedes epoch")
    return d


def ms(d):
    return (d - EPOCH).days * 86_400_000


def label(raw, required=False):
    if len(raw) > 256 or any(not 32 <= ord(c) <= 126 for c in raw) or (required and not raw):
        raise ValueError("invalid group label")
    return raw or None


def amount(raw):
    if not re.fullmatch(r"-?[0-9]{1,20}(\.[0-9]{1,18})?", raw):
        raise ValueError("invalid decimal cost")
    return Decimal(raw)


def normalize(raw, resource, start, end, snapshot):
    if len(raw) > MAX_BYTES:
        raise ValueError("CSV exceeds limit")
    resource = resource.lower()
    match = RESOURCE.fullmatch(resource)
    start, end, snapshot = map(day, (start, end, snapshot))
    if not match or not start < end <= snapshot:
        raise ValueError("invalid selected resource or dates")
    reader = csv.DictReader(io.StringIO(raw.decode("utf-8-sig"), newline=""), strict=True)
    header = [name.lower() for name in (reader.fieldnames or ())]
    if len(header) != len(set(header)) or not REQUIRED.issubset(header):
        raise ValueError("unsupported MCA CSV columns")
    reader.fieldnames = header
    groups = {}
    currency = None
    with localcontext() as ctx:
        ctx.prec = 80
        for index, row in enumerate(reader, 1):
            if index > MAX_ROWS or None in row or any(v is None for v in row.values()):
                raise ValueError("invalid CSV row or row limit")
            if row["resourceid"].lower() != resource:
                continue
            if row["subscriptionid"].lower() != match.group(1):
                raise ValueError("subscription and resource conflict")
            usage_day = day(row["date"])
            if not start <= usage_day < end:
                continue
            row_currency = row["billingcurrency"]
            if not re.fullmatch(r"[A-Z]{3}", row_currency) or (
                currency is not None and currency != row_currency
            ):
                raise ValueError("mixed or invalid billing currency")
            currency = row_currency
            key = (label(row["meterid"]), label(row["chargetype"], True),
                   label(row["pricingmodel"]), label(row["publishertype"]))
            if key not in groups:
                if len(groups) >= MAX_GROUPS:
                    raise ValueError("group limit")
                groups[key] = [Decimal(0), 0, 0, 0]
            cost = amount(row["costinbillingcurrency"])
            group = groups[key]
            group[0] += cost
            group[1] += 1
            group[2] += int(cost < 0)
            group[3] += int(bool(row["costallocationrulename"]))
        if not groups:
            raise ValueError("no matching rows; cost unknown")
        result = []
        for key, (total, count, negative, allocated) in sorted(
            groups.items(), key=lambda pair: tuple(v or "" for v in pair[0])
        ):
            micros = int((total * 1_000_000).to_integral_value(rounding=ROUND_HALF_UP))
            if not -2**63 <= micros < 2**63:
                raise ValueError("cost overflow")
            result.append(dict(zip(("meter_id", "charge_type", "pricing_model", "publisher_type"),
                                   key), cost_micros=str(micros), source_rows=count,
                               negative_rows=negative, allocated_rows=allocated))
    return {"schema": "aiseeu-azure-mca-actual-v1", "resource": resource, "currency": currency,
            "start_ms": ms(start), "end_ms": ms(end), "snapshot_ms": ms(snapshot), "groups": result}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--file", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--resource", required=True)
    parser.add_argument("--start", required=True)
    parser.add_argument("--end", required=True)
    parser.add_argument("--snapshot-date", required=True)
    parser.add_argument("--confirm-actual-cost", required=True, action="store_true",
                        help="Owner confirms single current MCA ActualCost export, not amortized.")
    args = parser.parse_args()
    try:
        with args.file.open("rb") as stream:
            result = normalize(stream.read(MAX_BYTES + 1), args.resource, args.start,
                               args.end, args.snapshot_date)
        encoded = json.dumps(result, indent=2) + "\n"
        if len(encoded.encode("utf-8")) > 8 * 1024 * 1024:
            raise ValueError("projected JSON exceeds CLI limit")
        with args.output.open("x", encoding="utf-8") as stream:
            stream.write(encoded)
    except (OSError, ValueError, csv.Error):
        sys.exit("Azure MCA projection rejected or unavailable")


if __name__ == "__main__":
    main()
