//! 키가 거부(401/403)된 주 공급자를 쿨다운 동안 건너뛰고 등급의 폴백 공급자로 바로 가는 래퍼.
//! llmapi `Router` 는 호출마다 주 공급자를 먼저 치므로, 거부된 동안은 폴백만 가진 두 번째 라우터로 보낸다.

use std::sync::Arc;

use living_world_protocol::AiLayer;
use llmapi::{LlmClient, LlmError, LlmRequest, LlmResponse, Router, RouterConfig, Tier};

use super::layer_of;
use crate::telemetry::AiTelemetry;

/// 평소에는 `primary` 라우터가 답하고, 그 등급의 주 공급자가 쿨다운 중이면 `fallbacks` 라우터가 답한다.
#[derive(Debug)]
pub(super) struct AuthSkipClient {
    primary: Arc<Router>,
    fallbacks: Router,
    telemetry: AiTelemetry,
}

impl AuthSkipClient {
    /// 폴백 전용 라우터를 만든다 (키 조회는 주 라우터와 같다).
    pub(super) fn new(
        primary: Arc<Router>,
        lookup: impl Fn(&str) -> Option<String>,
        telemetry: AiTelemetry,
    ) -> Result<AuthSkipClient, LlmError> {
        let fallbacks = Router::from_config(promote_fallbacks(primary.config()), lookup)?;
        Ok(AuthSkipClient {
            primary,
            fallbacks,
            telemetry,
        })
    }

    /// 이 등급의 주 공급자가 쿨다운 중이고 폴백이 쓸 수 있으면 `true`.
    fn skips(&self, tier: Tier) -> bool {
        let Some(config) = self.primary.config().tiers.get(&tier) else {
            return false;
        };
        self.telemetry.should_skip(config.provider.as_str()) && self.fallbacks.is_available(tier)
    }
}

#[async_trait::async_trait]
impl LlmClient for AuthSkipClient {
    async fn complete(&self, req: LlmRequest) -> Result<LlmResponse, LlmError> {
        if self.skips(req.tier) {
            log_skip(layer_of(req.tier));
            return self.fallbacks.complete(req).await;
        }
        self.primary.complete(req).await
    }
}

/// 주 공급자 대신 폴백 공급자를 주 공급자로 삼은 라우터 설정. 폴백이 없는 등급은 뺀다 (그 등급은 건너뛸 곳이 없다).
fn promote_fallbacks(config: &RouterConfig) -> RouterConfig {
    let mut promoted = RouterConfig {
        providers: config.providers.clone(),
        ..RouterConfig::default()
    };
    for (tier, tier_config) in &config.tiers {
        let Some(fallback) = &tier_config.fallback else {
            continue;
        };
        let mut next = tier_config.clone();
        next.provider = fallback.provider;
        next.model = fallback.model.clone();
        next.thinking_mode = fallback.thinking_mode;
        next.fallback = None;
        promoted.tiers.insert(*tier, next);
    }
    promoted
}

fn log_skip(layer: AiLayer) {
    tracing::debug!(
        ?layer,
        "공급자 키가 거부돼 쿨다운 중: 주 공급자를 건너뛰고 폴백으로 간다"
    );
}
