# Model Pricing Engine (alpha)

The engine estimates a bounded local runtime snapshot with a user-supplied price catalog. It never calls a model, a billing API, or changes stored evidence. A price is only an estimate for the declared billing profile, not a provider invoice. No live provider rates are shipped.

## Run
```sh
cargo run --locked -p aiseeu-cli -- cost estimate --project pilot --revision rev-1 --db .aiseeu/pilot.sqlite --catalog examples/pricing/synthetic.catalog
```

The bundled catalog is **invented test data** for a fixture model only. Create your own reviewed catalog for real telemetry and use a new version ID every time rates, units, profiles or validity change. Preserve catalog files alongside reports. For the Gemini pilot, consult the [official Gemini API pricing](https://ai.google.dev/gemini-api/docs/pricing) or your actual Vertex AI agreement and billing export. AISeeU does not assume they have the same rates.

## Catalog format v1

UTF-8 pipe-delimited lines, no escaping or spaces. Blank lines and lines starting with `#` are ignored. Maximum 256 KiB and 1,024 unique price rows.

```
aiseeu-pricing-v1|VERSION|PROVENANCE|VALID_FROM_EPOCH_MS|VALID_UNTIL_EPOCH_MS
PROVIDER|REQUESTED_MODEL|PROFILE|RESOLUTION|INPUT_USD_MICROS_PER_MILLION|OUTPUT_USD_MICROS_PER_MILLION|IMAGE_USD_MICROS_EACH
```

All numeric fields are canonical unsigned decimal integers. USD 1 = 1,000,000 microdollars; e.g. an invented USD 0.50 per million tokens is represented as 500000. The time interval uses UTC Unix milliseconds, inclusive start and exclusive end, compared to attempt start time. Provider/model/profile/resolution match exactly, case-sensitive; no wildcard, alias or tariff fallback. Provenance is a user-defined identifier; preserve official source, date, agreement and assumptions separately. Profile labels must correspond to the actual billing tier, region, SKU, usage definition and other price conditions; no automatic validation of that correspondence. A catalog version is user-managed, not a cryptographic fingerprint.

- Text-only row: resolution and image rate are both `-`. Both input and output usage counts must be present, including explicitly observed zero. Use only for a homogeneous token billing profile.
- Image row: exact resolution bucket (e.g. `2K`) and nonnegative per-image rate. Requires input tokens, explicit output image count, and a disjoint output text/thinking-token count; all can be observed zero. Aggregate output tokens are ignored in image mode to avoid double charging. The producer must correctly measure billed image counts/resolution and disjoint usage according to the selected agreement. Mixed resolutions per attempt, unsupported additional meters and unresolved billing tiers must not be mapped to a supported profile.
- Price estimates use checked unsigned 128-bit arithmetic, one half-up rounding to USD microdollars per attempt. The subtotal sums rounded attempts; provider rounding can differ. Overflow is an error, not a zero.
- Unknown identities, usage, profile/rate, or validity are explicitly unknown, including failed attempts. No inferred billability, missing-as-zero, or provider-invoice reconciliation. The engine includes failure and confirmed-retry known subtotals; those may overlap and are not additive. It verifies scoped identity and retry ordering, not causation.

## Runtime requirements and storage

OTLP attempt attributes `aiseeu.pricing_profile`, `aiseeu.usage.image_resolution`, `aiseeu.usage.output_images`, `aiseeu.usage.output_text_tokens` are optional; profile is required to price. See [receiver contract](OTLP_RECEIVER.md). SQLite schema v2 stores the four fields. When opening an existing same-scope v1 database with the receiver, v1 migrates transactionally; existing rows retain null fields, so no retrospective inferred price. Stop older receiver binaries and back up first; no downgrade. The `cost estimate` command requires v2 and opens read-only, never creates or migrates a database. No estimates are persisted or change replay identity.

The CLI prints deterministic project/revision totals, cost coverage, unknown reasons, failure and confirmed-retry subtotals and groups by provider/model/profile/resolution. It uses all data in the bounded store, not a selectable report period. It does not establish actual margin, quality, cache prices, discounts, tiered rates, reasoning costs unless captured in the correct disjoint meter, taxes, fees, currency conversion, or guaranteed savings. Use only reviewed profiles that map all relevant cost components. Historical v1 rows without explicit profile remain unknown.

Next: validate actual Gemini pilot usage/price mappings on approved Archmazing data, source scanning and runtime correlation. Billing reconciliation remains a later release.
