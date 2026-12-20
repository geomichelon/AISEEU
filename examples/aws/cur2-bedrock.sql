-- SPDX-License-Identifier: Apache-2.0
-- Owner-run Athena engine 3 template; replace the reviewed snapshot/view,
-- usage ACCOUNT and UTC START/END (whole seconds) before execution.
-- Select one current CUR delivery per billing period, not appended revisions.
WITH params AS (
    SELECT '000000000000' AS account,
           TIMESTAMP '2026-01-01 00:00:00' AS window_start,
           TIMESTAMP '2026-02-01 00:00:00' AS window_end
),
selected AS (
    SELECT c.*, p.account, p.window_start, p.window_end
    FROM reviewed_cur2_snapshot c CROSS JOIN params p
    WHERE c.line_item_usage_account_id = p.account
      AND c.line_item_product_code IN ('AmazonBedrock', 'AmazonBedrockService')
      AND (
          (c.line_item_usage_start_date >= p.window_start
           AND c.line_item_usage_start_date < p.window_end)
          OR (c.line_item_usage_start_date < p.window_start
              AND c.line_item_usage_end_date > p.window_start)
      )
)
SELECT account, 'bedrock' AS service,
       CAST(to_unixtime(window_start AT TIME ZONE 'UTC') * 1000 AS BIGINT) AS start_ms,
       CAST(to_unixtime(window_end AT TIME ZONE 'UTC') * 1000 AS BIGINT) AS end_ms,
       CAST(to_unixtime(current_timestamp) * 1000 AS BIGINT) AS snapshot_ms,
       line_item_currency_code AS currency,
       line_item_product_code AS product_code,
       line_item_line_item_type AS charge_type,
       line_item_usage_type AS usage_type,
       line_item_operation AS operation,
       CASE WHEN count(line_item_unblended_cost) = count(*)
            THEN CAST(round(sum(CAST(line_item_unblended_cost AS DECIMAL(38,9))) * 1000000) AS BIGINT)
       END AS unblended_micros,
       count(*) AS source_rows,
       count_if(line_item_usage_end_date IS NULL
                OR line_item_usage_start_date < window_start
                OR line_item_usage_end_date > window_end
                OR line_item_usage_end_date < line_item_usage_start_date) AS cross_boundary_rows
FROM selected
GROUP BY account, window_start, window_end, line_item_currency_code,
         line_item_product_code, line_item_line_item_type,
         line_item_usage_type, line_item_operation
