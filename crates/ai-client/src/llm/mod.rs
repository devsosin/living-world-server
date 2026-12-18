//! llmapi(소유자 crate, D-116)를 감싸는 얇은 어댑터: 모드에 맞는 `LlmClient` 를 만들고, 호출을 계측에 잇는다.
//! 계층 ↔ 등급: World = 최상위(`Tier::World`), Chief = 그 다음(`Tier::Chief`), 개별·NPC = 소형(`Tier::Npc`).
//! 키는 환경변수에서만 읽고(`Router::from_config` 의 조회 함수) 값은 어디에도 남기지 않는다.

mod mock;
mod skip;

use std::path::PathBuf;
use std::sync::Arc;

use living_world_protocol::{AiLayer, AiMode, ProviderAuth};
use llmapi::{
    FallbackNote, LlmClient, LlmError, Meter, MeteredClient, MockClient, Mode, Outcome, PriceTable,
    Provider, RecordReplayClient, ReplayMode, Router, RouterConfig, Tier, TierStatus, UsageRecord,
};
use thiserror::Error;

use crate::config::{AiConfig, DEFAULT_TIER_ROUTING};
use crate::llm::skip::AuthSkipClient;
use crate::telemetry::{AiTelemetry, CallRecord};
use crate::usage::row_of;

pub use mock::{MockBehavior, MockLlm};

/// 출력 상한에 더하는 생각(reasoning) 몫. 생각 토큰도 출력 상한에 들어가서, 작은 상한이면 생각만 하다 빈 응답으로 끝난다 (실호출 비교에서 확인).
pub const THINKING_HEADROOM_TOKENS: u32 = 1500;

/// llmapi `LlmError::kind` 의 인증 실패 이름 (401/403).
const AUTH_KIND: &str = "auth";

/// 클라이언트를 만들 수 없을 때. 메시지에 키 값은 없다.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BuildError {
    #[error("LLM 설정을 읽지 못했다: {0}")]
    Llm(#[from] LlmError),
    #[error("{mode:?} 모드에 필요한 설정이 없다: {missing}")]
    Missing { mode: AiMode, missing: &'static str },
    /// 재생 폴더가 없다: 녹화를 안 했거나 경로가 틀렸다. 빈 채로 돌지 않고 시작에서 막는다.
    #[error("재생 폴더가 없다: {0} (LLM_REPLAY_DIR 확인, 녹화 방법은 docs/ai-record-replay.md)")]
    ReplayDirMissing(PathBuf),
}

/// 호출 하나가 끝날 때마다 계측(`AiTelemetry`)에 성공 호출을 남기는 llmapi 계량 출구.
#[derive(Debug)]
struct TelemetrySink(AiTelemetry);

impl TelemetrySink {
    /// 호출 기록에서 공급자별 인증 결과를 읽어 남기고, 폴백을 탔으면 공급자 이름만 로그로 남긴다 (키·본문 없음).
    fn note_auth(&self, record: &UsageRecord) {
        let rejected = |provider: Option<Provider>| {
            if let Some(provider) = provider {
                self.0
                    .record_auth(provider.as_str(), ProviderAuth::Rejected);
            }
        };
        match (&record.outcome, &record.fallback) {
            (Outcome::Ok, note) => {
                if let Some(provider) = record.provider {
                    self.0.record_auth(provider.as_str(), ProviderAuth::Ok);
                }
                if let Some(note) = note {
                    if note.primary_error == AUTH_KIND {
                        rejected(note.primary_provider);
                    }
                    log_provider_fallback(layer_of(record.tier), note);
                }
            }
            (Outcome::Error(_), Some(note)) => {
                if note.primary_error == AUTH_KIND {
                    rejected(note.primary_provider);
                }
                if note.fallback_error == Some(AUTH_KIND) {
                    rejected(note.fallback_provider);
                }
                log_provider_fallback(layer_of(record.tier), note);
            }
            (Outcome::Error(kind), None) => {
                if *kind == AUTH_KIND {
                    rejected(record.provider);
                }
            }
        }
    }
}

impl Meter for TelemetrySink {
    fn record(&self, record: &UsageRecord) {
        self.0.record_usage(row_of(record));
        self.note_auth(record);
        if record.outcome == Outcome::Ok {
            self.0.record_call(
                layer_of(record.tier),
                CallRecord {
                    tokens_in: u64::from(record.usage.input_tokens),
                    tokens_out: u64::from(record.usage.output_tokens),
                    latency_ms: u64::try_from(record.latency.as_millis()).unwrap_or(u64::MAX),
                },
            );
        }
    }
}

/// 주 공급자가 실패해 폴백 공급자가 맡았다는 사실을 남긴다: 공급자·오류 분류 이름만.
fn log_provider_fallback(layer: AiLayer, note: &FallbackNote) {
    let name = |provider: Option<Provider>| provider.map_or("?", Provider::as_str);
    tracing::warn!(
        ?layer,
        primary = name(note.primary_provider),
        primary_error = note.primary_error,
        fallback = name(note.fallback_provider),
        fallback_error = note.fallback_error.unwrap_or("none"),
        "AI 공급자 폴백 (주 공급자 실패 → 폴백 공급자)"
    );
}

pub(crate) fn layer_of(tier: Tier) -> AiLayer {
    match tier {
        Tier::World => AiLayer::World,
        Tier::Chief => AiLayer::Chief,
        Tier::Npc => AiLayer::Individual,
    }
}

/// 계층이 쓰는 모델 등급.
pub fn tier_of(layer: AiLayer) -> Tier {
    match layer {
        AiLayer::World => Tier::World,
        AiLayer::Chief => Tier::Chief,
        AiLayer::Individual => Tier::Npc,
    }
}

/// 설정한 모드의 클라이언트 (`off` 는 `None`). `mock`·`replay` 는 실호출을 하지 않는다.
///
/// # Errors
/// 라우팅 파일을 읽지 못했거나 모드에 필요한 설정이 없을 때.
pub fn build_client(
    config: &AiConfig,
    lookup: impl Fn(&str) -> Option<String>,
    telemetry: &AiTelemetry,
) -> Result<Option<Arc<dyn LlmClient>>, BuildError> {
    let sink: Arc<dyn Meter> = Arc::new(TelemetrySink(telemetry.clone()));
    let prices = match &config.price_table {
        Some(path) => PriceTable::from_file(path)?,
        None => PriceTable::new(),
    };
    let client: Arc<dyn LlmClient> = match config.mode {
        AiMode::Off => return Ok(None),
        AiMode::Mock => Arc::new(
            MeteredClient::new(MockLlm::new(MockBehavior::Valid), Mode::Mock, prices)
                .with_sink(sink),
        ),
        AiMode::Replay => {
            let dir = config.replay_dir.clone().ok_or(BuildError::Missing {
                mode: AiMode::Replay,
                missing: "LLM_REPLAY_DIR",
            })?;
            if !dir.is_dir() {
                return Err(BuildError::ReplayDirMissing(dir));
            }
            // 안쪽 클라이언트는 쓰이지 않는다: 녹화가 없으면 `NoRecording` 으로 실패할 뿐 네트워크로 가지 않는다.
            let mut replay = RecordReplayClient::new(MockClient::new(), dir, ReplayMode::Replay);
            // 녹화 때 공급자·모델이 해시에 들어갔다: 라우팅(파일·환경변수)을 지정했으면 같은 대상을 걸어야 같은 스냅샷을 찾는다 (키는 필요 없다).
            if config.llm_config.is_some() || config.env_routing {
                let router = Arc::new(router(config, &lookup, false)?);
                replay = replay.with_target(move |tier| router.configured_target(tier));
            }
            Arc::new(MeteredClient::new(replay, Mode::Replay, prices).with_sink(sink))
        }
        AiMode::Live | AiMode::Record => {
            let router = Arc::new(router(config, &lookup, true)?);
            let hint = Arc::clone(&router);
            // 키가 거부된 공급자는 쿨다운 동안 건너뛰고 폴백으로 바로 간다.
            let router = Arc::new(AuthSkipClient::new(router, &lookup, telemetry.clone())?);
            if config.mode == AiMode::Live {
                Arc::new(
                    MeteredClient::new(router, Mode::Live, prices)
                        .with_target_hint(move |tier| hint.target(tier))
                        .with_sink(sink),
                )
            } else {
                let dir = config.replay_dir.clone().ok_or(BuildError::Missing {
                    mode: AiMode::Record,
                    missing: "LLM_REPLAY_DIR",
                })?;
                let target = Arc::clone(&hint);
                let record = RecordReplayClient::new(router, dir, ReplayMode::Record)
                    .with_target(move |tier| target.configured_target(tier));
                Arc::new(
                    MeteredClient::new(record, Mode::Live, prices)
                        .with_target_hint(move |tier| hint.target(tier))
                        .with_sink(sink),
                )
            }
        }
    };
    Ok(Some(client))
}

/// 라우팅 파일(없으면 환경변수만) + `LLM_<등급>_*` 환경변수 덮어쓰기로 라우터를 만든다 (키가 없는 공급자는 그 등급이 못 쓰는 상태가 된다).
fn router(
    config: &AiConfig,
    lookup: &impl Fn(&str) -> Option<String>,
    log_unavailable: bool,
) -> Result<Router, BuildError> {
    let mut routing = match &config.llm_config {
        Some(path) => RouterConfig::from_file(path)?,
        None => RouterConfig::default(),
    };
    // 파일이 없으면 `LLM_<등급>_PROVIDER`·`_MODEL` 환경변수로 등급을 정하고 (D-171), 환경변수도 없는 등급은 기본 라우팅을 쓴다.
    let with_defaults = |name: &str| {
        lookup(name).or_else(|| {
            config
                .llm_config
                .is_none()
                .then(|| default_routing_value(name, lookup))
                .flatten()
        })
    };
    routing.apply_env(with_defaults)?;
    let router = Router::from_config(routing, with_defaults)?;
    if log_unavailable {
        log_unavailable_tiers(&router);
    }
    Ok(router)
}

/// 기본 라우팅 값: `LLM_<등급>_PROVIDER`·`_MODEL`·`_THINKING_MODE` 이름이고 그 등급을 환경변수로 정하지 않았을 때만 있다.
fn default_routing_value(name: &str, lookup: &impl Fn(&str) -> Option<String>) -> Option<String> {
    DEFAULT_TIER_ROUTING.iter().find_map(|routing| {
        let key = |field: &str| format!("LLM_{}_{field}", routing.tier);
        if lookup(&key("PROVIDER")).is_some() || lookup(&key("MODEL")).is_some() {
            return None;
        }
        [
            ("PROVIDER", routing.provider),
            ("MODEL", routing.model),
            ("THINKING_MODE", routing.thinking_mode),
            ("FALLBACK_PROVIDER", routing.fallback_provider),
            ("FALLBACK_MODEL", routing.fallback_model),
        ]
        .iter()
        .find(|(field, _)| key(field) == name)
        .map(|(_, value)| (*value).to_owned())
    })
}

/// 쓸 수 없는 등급을 한 줄씩 알린다 (키가 없는 공급자 등). 이유에 키 값은 없다. 그 등급은 템플릿으로 내려간다.
fn log_unavailable_tiers(router: &Router) {
    for (tier, status) in router.statuses() {
        if let TierStatus::Unavailable { reason } = status {
            tracing::warn!(%tier, %reason, "AI 등급을 쓸 수 없다 (그 계층은 규칙·템플릿으로 내려간다)");
        }
    }
}

#[cfg(test)]
mod tests;
