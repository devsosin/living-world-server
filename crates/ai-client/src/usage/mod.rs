//! AI 사용량 계량 (SRV-177, D-118): llmapi 호출 기록을 (날짜, 계층, 공급자, 모델, 모드)별 일 합계로 쌓는다.
//! 쌓은 합계는 호출 경로 밖의 태스크가 저장소로 내보낸다(`AiTelemetry::drain_usage`): 호출 경로는 막히지 않는다.
//! 날짜는 UTC 실제 날짜다 (서버 시간 배속과 무관). 비용은 호출 당시의 단가로 계산한 값이다.
//! 키·프롬프트 본문은 담지 않는다.

use std::collections::BTreeMap;
use std::mem;
use std::time::{SystemTime, UNIX_EPOCH};

use living_world_protocol::{AiLayer, AiMode, AiUsageRow, UsageTotals};
use llmapi::{Mode, Outcome, UsageRecord};

use crate::llm::layer_of;

const SECS_PER_DAY: u64 = 86_400;

/// 일 합계 한 칸의 키: (날짜, 계층, 공급자, 모델, 모드).
type Key = (String, AiLayer, String, String, String);

/// 쌓인 합계: `pending` 은 아직 저장소로 못 내보낸 것, `daily` 는 이 프로세스가 본 계층·날짜별 누계.
#[derive(Debug, Default)]
pub(crate) struct Ledger {
    pending: BTreeMap<Key, UsageTotals>,
    daily: BTreeMap<(String, AiLayer), UsageTotals>,
}

impl Ledger {
    pub(crate) fn add(&mut self, row: AiUsageRow) {
        self.daily
            .entry((row.day.clone(), row.layer))
            .or_default()
            .add(&row.totals);
        let key = (row.day, row.layer, row.provider, row.model, row.mode);
        self.pending.entry(key).or_default().add(&row.totals);
    }

    /// 아직 내보내지 않은 행을 모두 꺼낸다 (누계 `daily` 는 그대로).
    pub(crate) fn drain(&mut self) -> Vec<AiUsageRow> {
        mem::take(&mut self.pending)
            .into_iter()
            .map(|((day, layer, provider, model, mode), totals)| AiUsageRow {
                day,
                layer,
                provider,
                model,
                mode,
                totals,
            })
            .collect()
    }

    /// 내보내기에 실패한 행을 되돌린다 (누계에는 이미 들어 있으므로 다시 더하지 않는다).
    pub(crate) fn restore(&mut self, rows: Vec<AiUsageRow>) {
        for row in rows {
            let key = (row.day, row.layer, row.provider, row.model, row.mode);
            self.pending.entry(key).or_default().add(&row.totals);
        }
    }

    /// 계층의 `day` 하루 합계.
    pub(crate) fn day_total(&self, day: &str, layer: AiLayer) -> UsageTotals {
        self.daily
            .get(&(day.to_owned(), layer))
            .copied()
            .unwrap_or_default()
    }

    /// 이 프로세스가 쌓은 실호출 비용 전체 (micro-USD, 모든 계층·날짜).
    pub(crate) fn cost_micro_usd(&self) -> u64 {
        self.daily
            .values()
            .map(|totals| totals.cost_micro_usd)
            .sum()
    }

    /// 계층의 `month`(`YYYY-MM`) 한 달 합계.
    pub(crate) fn month_total(&self, month: &str, layer: AiLayer) -> UsageTotals {
        let mut total = UsageTotals::default();
        for ((day, candidate), totals) in &self.daily {
            if *candidate == layer && day.starts_with(month) {
                total.add(totals);
            }
        }
        total
    }
}

/// llmapi 호출 기록 하나를 일 합계 행으로 바꾼다. `replay`·`mock` 은 비용 0 이고 `simulated_calls` 로 센다.
pub(crate) fn row_of(record: &UsageRecord) -> AiUsageRow {
    let mut totals = UsageTotals {
        calls: 1,
        tokens_in: u64::from(record.usage.input_tokens),
        tokens_out: u64::from(record.usage.output_tokens),
        latency_ms_sum: millis(record),
        latency_ms_max: millis(record),
        ..UsageTotals::default()
    };
    if record.outcome != Outcome::Ok {
        totals.errors = 1;
    }
    match (record.mode, record.cost_micro_usd) {
        (Mode::Live, Some(cost)) => totals.cost_micro_usd = cost,
        (Mode::Live, None) => totals.unpriced_calls = 1,
        _ => totals.simulated_calls = 1,
    }
    AiUsageRow {
        day: day_of(record.at_unix_secs),
        layer: layer_of(record.tier),
        provider: record
            .provider
            .map_or_else(String::new, |provider| provider.as_str().to_owned()),
        model: record
            .model
            .as_ref()
            .map_or_else(String::new, |model| model.as_str().to_owned()),
        mode: mode_name(record.mode).to_owned(),
        totals,
    }
}

/// 폴백 한 번을 세는 행 (공급자·모델을 모른다).
pub(crate) fn fallback_row(layer: AiLayer, mode: AiMode, at_unix_secs: u64) -> AiUsageRow {
    AiUsageRow {
        day: day_of(at_unix_secs),
        layer,
        provider: String::new(),
        model: String::new(),
        mode: ai_mode_name(mode).to_owned(),
        totals: UsageTotals {
            fallbacks: 1,
            ..UsageTotals::default()
        },
    }
}

fn millis(record: &UsageRecord) -> u64 {
    u64::try_from(record.latency.as_millis()).unwrap_or(u64::MAX)
}

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Live => "live",
        Mode::Replay => "replay",
        Mode::Mock => "mock",
    }
}

fn ai_mode_name(mode: AiMode) -> &'static str {
    match mode {
        AiMode::Replay => "replay",
        AiMode::Mock | AiMode::Off => "mock",
        AiMode::Live | AiMode::Record => "live",
    }
}

/// 지금(UTC 초).
pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// 유닉스 초 → `YYYY-MM-DD` (UTC).
pub fn day_of(unix_secs: u64) -> String {
    let (year, month, day) = civil_from_days(i64::try_from(unix_secs / SECS_PER_DAY).unwrap_or(0));
    format!("{year:04}-{month:02}-{day:02}")
}

/// `YYYY-MM-DD` → `YYYY-MM`.
pub fn month_of(day: &str) -> &str {
    day.get(..7).unwrap_or(day)
}

/// 월의 첫날과 마지막 날 (`YYYY-MM` → (`YYYY-MM-01`, `YYYY-MM-31`)): 날짜 문자열 비교용 범위라 31 로 고정해도 된다.
pub fn month_range(month: &str) -> (String, String) {
    (format!("{month}-01"), format!("{month}-31"))
}

/// 1970-01-01 부터의 일수 → (년, 월, 일). Howard Hinnant 의 civil_from_days.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = u32::try_from(doy - (153 * mp + 2) / 5 + 1).unwrap_or(1);
    let month = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).unwrap_or(1);
    (year + i64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests;
