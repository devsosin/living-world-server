//! AI 사용량 일별 집계 쿼리 (SRV-177): 같은 키는 더하고, 지연 최댓값만 큰 쪽을 남긴다.

use living_world_protocol::{AiLayer, AiUsageRow, UsageTotals};
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row, query};

use super::numbers::{from_db, to_db};
use crate::error::StorageError;

pub(super) async fn add(
    pool: &PgPool,
    world_id: &str,
    rows: &[AiUsageRow],
) -> Result<(), StorageError> {
    let mut tx = pool.begin().await?;
    for row in rows {
        let t = &row.totals;
        query(
            "INSERT INTO ai_usage_daily (world_id, day, layer, provider, model, mode, calls, errors, \
             fallbacks, tokens_in, tokens_out, cost_micro_usd, unpriced_calls, simulated_calls, \
             latency_ms_sum, latency_ms_max) \
             VALUES ($1, $2::date, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16) \
             ON CONFLICT (world_id, day, layer, provider, model, mode) DO UPDATE SET \
               calls = ai_usage_daily.calls + EXCLUDED.calls, \
               errors = ai_usage_daily.errors + EXCLUDED.errors, \
               fallbacks = ai_usage_daily.fallbacks + EXCLUDED.fallbacks, \
               tokens_in = ai_usage_daily.tokens_in + EXCLUDED.tokens_in, \
               tokens_out = ai_usage_daily.tokens_out + EXCLUDED.tokens_out, \
               cost_micro_usd = ai_usage_daily.cost_micro_usd + EXCLUDED.cost_micro_usd, \
               unpriced_calls = ai_usage_daily.unpriced_calls + EXCLUDED.unpriced_calls, \
               simulated_calls = ai_usage_daily.simulated_calls + EXCLUDED.simulated_calls, \
               latency_ms_sum = ai_usage_daily.latency_ms_sum + EXCLUDED.latency_ms_sum, \
               latency_ms_max = GREATEST(ai_usage_daily.latency_ms_max, EXCLUDED.latency_ms_max)",
        )
        .bind(world_id)
        .bind(&row.day)
        .bind(layer_name(row.layer))
        .bind(&row.provider)
        .bind(&row.model)
        .bind(&row.mode)
        .bind(to_db(t.calls)?)
        .bind(to_db(t.errors)?)
        .bind(to_db(t.fallbacks)?)
        .bind(to_db(t.tokens_in)?)
        .bind(to_db(t.tokens_out)?)
        .bind(to_db(t.cost_micro_usd)?)
        .bind(to_db(t.unpriced_calls)?)
        .bind(to_db(t.simulated_calls)?)
        .bind(to_db(t.latency_ms_sum)?)
        .bind(to_db(t.latency_ms_max)?)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub(super) async fn range(
    pool: &PgPool,
    world_id: &str,
    from_day: &str,
    to_day: &str,
) -> Result<Vec<AiUsageRow>, StorageError> {
    let rows = query(
        "SELECT to_char(day, 'YYYY-MM-DD') AS day, layer, provider, model, mode, calls, errors, \
         fallbacks, tokens_in, tokens_out, cost_micro_usd, unpriced_calls, simulated_calls, \
         latency_ms_sum, latency_ms_max \
         FROM ai_usage_daily WHERE world_id = $1 AND day >= $2::date AND day <= $3::date \
         ORDER BY day, layer, provider, model, mode",
    )
    .bind(world_id)
    .bind(from_day)
    .bind(to_day)
    .fetch_all(pool)
    .await?;
    rows.iter().map(read).collect()
}

fn read(row: &PgRow) -> Result<AiUsageRow, StorageError> {
    let layer: String = row.try_get("layer")?;
    let layer = serde_json::from_value::<AiLayer>(serde_json::Value::String(layer))
        .map_err(|error| StorageError::Corrupt(error.to_string()))?;
    let n = |column: &str| -> Result<u64, StorageError> { from_db(row.try_get(column)?) };
    Ok(AiUsageRow {
        day: row.try_get("day")?,
        layer,
        provider: row.try_get("provider")?,
        model: row.try_get("model")?,
        mode: row.try_get("mode")?,
        totals: UsageTotals {
            calls: n("calls")?,
            errors: n("errors")?,
            fallbacks: n("fallbacks")?,
            tokens_in: n("tokens_in")?,
            tokens_out: n("tokens_out")?,
            cost_micro_usd: n("cost_micro_usd")?,
            unpriced_calls: n("unpriced_calls")?,
            simulated_calls: n("simulated_calls")?,
            latency_ms_sum: n("latency_ms_sum")?,
            latency_ms_max: n("latency_ms_max")?,
        },
    })
}

fn layer_name(layer: AiLayer) -> &'static str {
    match layer {
        AiLayer::World => "world",
        AiLayer::Chief => "chief",
        AiLayer::Individual => "individual",
    }
}
