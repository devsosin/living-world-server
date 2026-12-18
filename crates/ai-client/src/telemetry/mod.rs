//! AI 계측: 계층별 호출 수·토큰·p95 지연·폴백 수와 차단기·예산 상태 (`GET /api/ai/status`, 스냅샷 `ai`).
//! 공급자 이름·인증 결과만 담고 키 값은 담지 않는다. 호출 기록은 #123 의 호출 경로가 남긴다.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use living_world_protocol::{
    AiBudget, AiLayer, AiMode, AiStatus, AiUsageRow, AiView, Breaker, LayerStats, ProviderAuth,
};
use tokio::time::Instant;

use crate::config::AiConfig;
use crate::usage::{Ledger, day_of, fallback_row, month_of, now_unix_secs};

/// 키 거부 쿨다운 기본값 (설정 없이 만든 계측용): `AiConfig` 기본값과 같다.
const DEFAULT_AUTH_COOLDOWN: Duration = Duration::from_secs(600);

/// p95 계산에 쓰는 최근 지연 표본 수 (계층별).
const LATENCY_WINDOW: usize = 200;

/// 호출 하나의 계측 값. `mock`·`replay` 도 토큰은 센다(비용만 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallRecord {
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub latency_ms: u64,
}

/// 공유 계측 손잡이 (복제하면 같은 값을 본다).
#[derive(Debug, Clone)]
pub struct AiTelemetry {
    mode: AiMode,
    budget_limit: u64,
    auth_cooldown: Duration,
    inner: Arc<Mutex<Inner>>,
}

impl AiTelemetry {
    pub fn new(mode: AiMode, budget_limit: u64) -> AiTelemetry {
        AiTelemetry {
            mode,
            budget_limit,
            auth_cooldown: DEFAULT_AUTH_COOLDOWN,
            inner: Arc::new(Mutex::new(Inner::default())),
        }
    }

    /// 실제로 쓰는 모드와 총 토큰 예산으로 만든다.
    pub fn from_config(config: &AiConfig) -> AiTelemetry {
        AiTelemetry::new(config.mode, config.budget.total)
            .with_auth_cooldown(config.limits.auth_cooldown)
    }

    /// 키가 거부된 공급자를 건너뛰는 시간을 정한다.
    pub fn with_auth_cooldown(mut self, cooldown: Duration) -> AiTelemetry {
        self.auth_cooldown = cooldown;
        self
    }

    pub fn mode(&self) -> AiMode {
        self.mode
    }

    /// 공급자별 키가 있는지 (이름 → 있음) 를 상태에 싣는다. 값은 담지 않는다.
    pub fn set_providers(&self, providers: BTreeMap<String, bool>) {
        self.lock().providers = providers;
    }

    /// 공급자 호출의 인증 결과를 남긴다: 통과면 `ok` (건너뛰기도 풀린다), 401/403 이면 `rejected` 와 함께 쿨다운이 새로 시작한다.
    pub fn record_auth(&self, provider: &str, auth: ProviderAuth) {
        let mut inner = self.lock();
        match auth {
            ProviderAuth::Rejected => {
                inner
                    .skip_until
                    .insert(provider.to_owned(), Instant::now() + self.auth_cooldown);
            }
            ProviderAuth::Ok => {
                inner.skip_until.remove(provider);
            }
            ProviderAuth::Unknown => {}
        }
        inner.auth.insert(provider.to_owned(), auth);
    }

    /// 거부된 공급자가 쿨다운 중이면 건너뛰어야 한다. 쿨다운이 끝나면 `false` 라서 다음 호출이 한 번 다시 시도한다 (그 결과로 풀리거나 새 쿨다운이 시작된다).
    pub fn should_skip(&self, provider: &str) -> bool {
        self.lock()
            .skip_until
            .get(provider)
            .is_some_and(|until| Instant::now() < *until)
    }

    /// 성공한 호출을 센다.
    pub fn record_call(&self, layer: AiLayer, call: CallRecord) {
        let mut inner = self.lock();
        let data = inner.layers.entry(layer).or_default();
        data.stats.calls += 1;
        data.stats.tokens_in += call.tokens_in;
        data.stats.tokens_out += call.tokens_out;
        if data.latencies.len() == LATENCY_WINDOW {
            data.latencies.pop_front();
        }
        data.latencies.push_back(call.latency_ms);
    }

    /// 규칙·템플릿으로 대신한 횟수를 센다 (호출 실패·차단·예산 소진·검증 거부 모두).
    pub fn record_fallback(&self, layer: AiLayer) {
        let mut inner = self.lock();
        inner.layers.entry(layer).or_default().stats.fallbacks += 1;
        inner
            .ledger
            .add(fallback_row(layer, self.mode, now_unix_secs()));
    }

    /// 호출 하나의 사용량(실패·재생·모의 포함)을 일 합계에 쌓는다 (D-118).
    pub fn record_usage(&self, row: AiUsageRow) {
        self.lock().ledger.add(row);
    }

    /// 아직 저장소로 내보내지 않은 일 합계를 꺼낸다 (내보내는 태스크가 주기적으로 부른다).
    pub fn drain_usage(&self) -> Vec<AiUsageRow> {
        self.lock().ledger.drain()
    }

    /// 내보내기에 실패한 행을 되돌려 다음에 다시 내보내게 한다.
    pub fn restore_usage(&self, rows: Vec<AiUsageRow>) {
        self.lock().ledger.restore(rows);
    }

    /// 이 프로세스가 쓴 실호출 비용 (micro-USD, 단가 파일로 계산한 값만). 비용 상한(`AI_BUDGET_USD`)이 본다.
    pub fn spent_micro_usd(&self) -> u64 {
        self.lock().ledger.cost_micro_usd()
    }

    /// 차단기 상태를 바꾼다 (차단기 로직은 호출 경로가 가진다).
    pub fn set_breaker(&self, breaker: Breaker) {
        self.lock().breaker_open = breaker == Breaker::Open;
    }

    /// 계층이 지금까지 쓴 토큰 (입력 + 출력).
    pub fn layer_tokens(&self, layer: AiLayer) -> u64 {
        self.lock()
            .layers
            .get(&layer)
            .map_or(0, |data| data.stats.tokens_in + data.stats.tokens_out)
    }

    /// 스냅샷 `ai`.
    pub fn view(&self) -> AiView {
        let inner = self.lock();
        AiView {
            mode: self.mode,
            degraded: inner.breaker_open || self.used(&inner) >= self.budget_limit,
        }
    }

    /// `GET /api/ai/status` 본문. 세 계층을 모두 싣는다.
    pub fn status(&self) -> AiStatus {
        let today = day_of(now_unix_secs());
        let inner = self.lock();
        let by_layer = AiLayer::ALL
            .into_iter()
            .map(|layer| {
                let stats = inner
                    .layers
                    .get(&layer)
                    .map_or_else(LayerStats::default, |data| LayerStats {
                        p95_ms: p95(&data.latencies),
                        ..data.stats
                    });
                let stats = LayerStats {
                    today: inner.ledger.day_total(&today, layer),
                    month: inner.ledger.month_total(month_of(&today), layer),
                    ..stats
                };
                (layer, stats)
            })
            .collect();
        AiStatus {
            mode: self.mode,
            breaker: if inner.breaker_open {
                Breaker::Open
            } else {
                Breaker::Closed
            },
            budget: AiBudget {
                used: self.used(&inner),
                limit: self.budget_limit,
            },
            by_layer,
            providers: inner.providers.clone(),
            provider_auth: provider_auth(&inner),
            provider_skip: provider_skip(&inner),
            worker: None,
        }
    }

    fn used(&self, inner: &Inner) -> u64 {
        inner
            .layers
            .values()
            .map(|data| data.stats.tokens_in + data.stats.tokens_out)
            .sum()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for AiTelemetry {
    /// AI 를 끈 기본 설정의 계측.
    fn default() -> AiTelemetry {
        AiTelemetry::from_config(&AiConfig::default())
    }
}

/// 키가 있다고 보고한 공급자와 인증 결과를 남긴 공급자 모두의 마지막 인증 결과 (호출한 적 없으면 `unknown`).
fn provider_auth(inner: &Inner) -> BTreeMap<String, ProviderAuth> {
    inner
        .providers
        .keys()
        .chain(inner.auth.keys())
        .map(|provider| {
            let auth = inner.auth.get(provider).copied().unwrap_or_default();
            (provider.clone(), auth)
        })
        .collect()
}

/// 쿨다운 중인 공급자의 다시 시도까지 남은 초 (올림, 끝난 것은 뺀다).
fn provider_skip(inner: &Inner) -> BTreeMap<String, u64> {
    let now = Instant::now();
    inner
        .skip_until
        .iter()
        .filter_map(|(provider, until)| {
            let left = until.checked_duration_since(now)?;
            Some((
                provider.clone(),
                left.as_secs() + u64::from(left.subsec_nanos() > 0),
            ))
        })
        .collect()
}

/// 최근 표본의 95 백분위 (표본이 없으면 0).
fn p95(latencies: &VecDeque<u64>) -> u64 {
    let mut sorted: Vec<u64> = latencies.iter().copied().collect();
    sorted.sort_unstable();
    let Some(last) = sorted.len().checked_sub(1) else {
        return 0;
    };
    // 가장 가까운 순위(nearest-rank): ceil(0.95 * n) 번째.
    let rank = (sorted.len() * 95).div_ceil(100).max(1) - 1;
    sorted[rank.min(last)]
}

#[derive(Debug, Default)]
struct Inner {
    breaker_open: bool,
    ledger: Ledger,
    layers: BTreeMap<AiLayer, LayerData>,
    providers: BTreeMap<String, bool>,
    auth: BTreeMap<String, ProviderAuth>,
    skip_until: BTreeMap<String, Instant>,
}

#[derive(Debug, Default)]
struct LayerData {
    stats: LayerStats,
    latencies: VecDeque<u64>,
}

#[cfg(test)]
mod tests;
