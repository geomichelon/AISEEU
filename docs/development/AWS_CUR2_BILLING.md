# AWS CUR 2.0 / Amazon Bedrock (experimental)

This is an offline, read-only Community candidate. It joins owner-reviewed billing aggregates with the existing project/revision OTel estimates, not with raw prompts or individual provider requests. No AWS account access is required by AISeeU. It does not submit queries, create resources, invoke models or modify billing.

## Owner workflow

1. Configure AWS Data Exports CUR 2.0 and Athena using your own billing/IAM controls. Select one current, non-overlapping delivery per billing period; never query appended historical revisions together. Confirm the chosen usage account, export scope, completeness and timestamps. Athena and AWS storage may incur charges.
2. Review [the Athena template](../../examples/aws/cur2-bedrock.sql). Replace the placeholder table/view, 12-digit account, UTC start and exclusive end. Review partition pruning and cost before running. It selects both documented Bedrock product codes and groups unblended amounts by product, charge type, usage type, operation and currency. It rejects partial billing rows at either window boundary and missing costs. Do not use overlapping exports or refresh snapshots as additive evidence. Download the query result CSV privately.
3. From the source checkout, normalize it locally:

   ```bash
   python3 scripts/normalize_aws_billing.py --file private-cur.csv --output private-cur.json
   ```

4. Collect project OTel observations with provider `aws.bedrock`, correct model identifiers and a reviewed time-valid USD pricing catalog. Use the same project/revision and UTC window. For an owner-approved matching usage population:

   ```bash
   aiseeu billing reconcile-aws --file private-cur.json \
     --account 000000000001 --project pilot --revision rev-1 \
     --db .aiseeu/pilot.sqlite --catalog private-pricing.catalog
   ```

   Paths, account and scope are illustrative. The comparison is initially disabled; add `--confirm-comparable-scope` only after confirming that the provider bill covers exactly the same workload, account, region set, pricing basis and time window as the stored observations. The tool cannot prove that declaration. A catalog entry or telemetry span is not a bill.

## Output contract

* Signed unblended totals in millionths of the reported currency; separate subtotal for literal `Usage` and groups by product code, charge type, usage type and operation. A missing Usage group is unknown, not zero. Empty exports, mixed scope/currency, duplicate groups and crossing rows are rejected.
* Local estimate subtotal, observed attempts, priced attempts, unknown provider count and price catalog version/provenance.
* An illustrative difference is emitted only for USD, Usage-only rows, nonnegative Usage costs, positive attempts, complete known-cost coverage, no unknown provider rows and explicit owner confirmation. No difference is emitted for discounts, credits, refunds, taxes, other charges, non-USD or incomplete coverage.
* This is **not** a final invoice, net or amortized bill. Costs billed under other services or accounts, and adjustments outside the selected window, can be missing. A usage type is not a reliable model identifier. There is no per-attempt billed-cost allocation, savings claim or live CloudWatch ingestion. The existing OTel reports retain their independent runtime evidence and code correlation.
* Keep the CSV, JSON, local database and real account identifiers out of Git. The projection is customer-provided, not independently authenticated.

References: [AWS CUR 2.0 line-item dictionary](https://docs.aws.amazon.com/cur/latest/userguide/table-dictionary-cur2-line-item.html) and [AWS Bedrock Athena cost attribution](https://aws.amazon.com/blogs/machine-learning/part-2-amazon-bedrock-cost-attribution-with-amazon-athena-and-cudos/).

Verification: synthetic offline CSV and Rust read-only integration checks run in CI. Live AWS/Athena compatibility, billing completeness, IAM configuration, per-model CloudWatch metrics and aggregate billing evidence over MCP are separate acceptance gates.
