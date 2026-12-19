-- SPDX-License-Identifier: Apache-2.0
-- Replace only the table/view identifier with an owner-approved standard export.
-- Bind all four named parameters; do not interpolate untrusted values.
WITH amounts AS (
  SELECT
    sku.id AS sku,
    currency,
    CAST(cost AS NUMERIC) AS charge,
    COALESCE(
      (SELECT SUM(CAST(c.amount AS NUMERIC)) FROM UNNEST(credits) AS c),
      NUMERIC '0'
    ) AS credit
  FROM `YOUR_PROJECT.YOUR_DATASET.YOUR_APPROVED_VIEW`
  WHERE project.id = @cloud_project
    AND service.id = @service
    AND usage_start_time >= TIMESTAMP_MILLIS(@start_ms)
    AND usage_start_time < TIMESTAMP_MILLIS(@end_ms)
    AND cost_type = 'regular'
)
SELECT
  'aiseeu-bigquery-billing-v1' AS `schema`,
  @cloud_project AS cloud_project,
  @service AS service,
  currency,
  sku,
  CAST(@start_ms AS STRING) AS start_ms,
  CAST(@end_ms AS STRING) AS end_ms,
  CAST(UNIX_MILLIS(CURRENT_TIMESTAMP()) AS STRING) AS snapshot_ms,
  IF(COUNT(charge) = COUNT(*),
     CAST(CAST(ROUND(SUM(charge) * 1000000) AS INT64) AS STRING),
     NULL) AS before_credits_micros,
  CAST(CAST(ROUND(SUM(credit) * 1000000) AS INT64) AS STRING)
    AS credits_micros,
  CAST(COUNT(*) AS STRING) AS source_rows
FROM amounts
GROUP BY sku, currency
ORDER BY sku, currency;
