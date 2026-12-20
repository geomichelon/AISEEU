# Azure / Microsoft Foundry billing (experimental)

The Community candidate accepts a private Microsoft Customer Agreement (MCA) **Cost and usage details (actual)** CSV selected by the customer. It compares aggregate charge evidence for one Cognitive Services account with existing read-only project/revision OpenTelemetry estimates. It does not query Azure, invoke models or provision resources.

## Owner workflow

1. In Azure Cost Management, export **Cost and usage details (actual)**, not amortized cost, for the intended subscription. Download a single complete and current CSV delivery covering the window. If exports are partitioned, review and combine the parts from exactly one delivery (one header); never concatenate repeated export snapshots. The CSV has no guaranteed row identity for safe deduplication. Storage and export infrastructure can incur customer costs.
2. Use a reviewed MCA CSV with the following field names (case-insensitive): ResourceId, SubscriptionId, Date, MeterId, ChargeType, PricingModel, PublisherType, CostInBillingCurrency, BillingCurrency, CostAllocationRuleName. Extra fields are discarded. This initial adapter accepts ISO date values YYYY-MM-DD only; transform other date formats explicitly and verify the meaning of the date before use. This is a daily charge window, not an event time. A UTF-8 BOM is supported. EA, legacy PAYG, FOCUS and amortized schemas are not supported.
3. Choose the exact ARM resource ID of the Foundry/Azure OpenAI Cognitive Services account; matching is case-insensitive. Review the resource, date semantics and billing population. In particular, charges for marketplace models can be recorded outside that resource. From a source checkout, run:

   ```bash
   RESOURCE="/subscriptions/00000000-0000-0000-0000-000000000001/resourceGroups/fixture/providers/Microsoft.CognitiveServices/accounts/pilot"
   python3 scripts/normalize_azure_billing.py --file private-actual.csv \
     --output private-azure.json --resource "$RESOURCE" \
     --start 2026-01-01 --end 2026-02-01 --snapshot-date 2026-02-03 \
     --confirm-actual-cost
   ```

   Start is inclusive; end is exclusive. Snapshot date is the owner-declared UTC extraction date (not a provider authentication or freshness guarantee). The output is created exclusively, never overwritten. Limits: 64 MiB raw CSV, 200,000 rows, 10,000 groups.
4. Collect OTel evidence with provider `azure.ai.openai` or `azure.ai.inference` and correct model identifiers. Use a reviewed time-valid USD pricing catalog and the same project/revision, selected resource workload and time window.

   ```bash
   aiseeu billing reconcile-azure --file private-azure.json \
     --resource "$RESOURCE" --provider azure.ai.openai \
     --project pilot --revision rev-1 \
     --db .aiseeu/pilot.sqlite --catalog private-pricing.catalog
   ```

   All IDs and paths are illustrative. The comparison is suppressed by default. Add `--confirm-comparable-scope` only if the owner confirms the resource's selected cost population exactly matches the project's provider observations, including all billable activity, pricing basis, timezone and scope. The tool cannot verify that assertion.

## Evidence contract

* The selected actual-cost total and a separate literal Usage subtotal are signed millionths of billing currency, before credits/taxes according to MCA semantics. Decimal costs are aggregated before rounding to nearest millionth per group (ties away from zero); summing rounded groups may differ slightly from rounding the full source total.
* Groups preserve meter ID, charge type, pricing model, publisher type and source/negative/allocated row counts. Blank optional labels fall back to unknown. No model identity is inferred from meters. Empty matching population, mixed currency, malformed selected rows and duplicate projected groups fail closed.
* Local OTel counts, priced attempts, known estimates and catalog provenance are independent. Only USD, Microsoft OnDemand Usage-only rows with meter IDs, no negative or allocated rows, owner-confirmed equivalence and complete known-price coverage are eligible for a difference. Marketplace, purchase, refund, reservation, unknown pricing or publisher data are retained in totals but the difference is not emitted.
* Other resources, unassigned and out-of-window costs are excluded; selected costs are not a final invoice. The adapter cannot prove completeness, distinguish all first-party services on a shared resource, identify provisioned model deployments or authenticate the source. No per-call actual billing, savings, currency conversion or net/amortized cost is claimed.
* The raw export may include sensitive metadata. The projection strips unrelated columns including tags; account resource and billing meter identifiers remain private. Keep exports, projection, database and real identifiers out of Git. Local read-only reconciliation does not mutate the evidence store.

References: [MCA schema](https://learn.microsoft.com/en-us/azure/cost-management-billing/dataset-schema/cost-usage-details-mca), [Cost Management exports](https://learn.microsoft.com/en-us/azure/cost-management-billing/costs/tutorial-export-acm-data), [Foundry billing concepts](https://learn.microsoft.com/en-us/azure/foundry/concepts/billing-concepts), [OTel provider attributes](https://opentelemetry.io/docs/specs/semconv/registry/attributes/gen-ai/).

Verification: synthetic offline and Rust read-only smoke tests are wired into CI. A real export, direct Azure Monitor and Cost Management access, resource/deployment model attribution and aggregate MCP exposure remain separate acceptance gates.
