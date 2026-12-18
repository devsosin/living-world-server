//! AI 게이트웨이: 호출 한 번의 정책(주기 하한·예산·차단기·타임아웃·재시도 1회)을 지키고, 실패는 폴백 사유로 돌려준다.
//! 게임은 AI 없이도 멈추지 않는다: 어떤 `Err` 든 호출한 쪽이 규칙·템플릿으로 계속한다 (`Err` 는 폴백 횟수에 센다).

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use living_world_protocol::{AiLayer, AiMode, Breaker, ProposalBody, RejectReason};
use llmapi::{LlmClient, LlmRequest};
use thiserror::Error;
use tokio::sync::Semaphore;
use tokio::time::timeout;

use crate::config::AiConfig;
use crate::dialogue::{DialogueBrief, parse_dialogue_lines};
use crate::proposal::parse_body;
use crate::quest::{QuestPick, parse_quest};
use crate::staging::parse_staging;
use crate::telemetry::AiTelemetry;

/// 재시도 횟수 (D-104 A: 1회). 재시도가 도움이 되는 오류(`is_retryable`)에만 한다.
const RETRIES: u32 = 1;

/// 호출하지 못했거나 쓸 수 없는 응답일 때의 사유. 모두 "규칙·템플릿으로 계속" 이라는 뜻이다.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Fallback {
    /// AI 가 꺼져 있다 (`off`) 또는 클라이언트가 없다. 폴백으로 세지 않는다.
    #[error("AI 가 꺼져 있다")]
    Disabled,
    /// 직전 호출과의 실시간 간격이 하한보다 짧다 (D-108).
    #[error("호출 주기 하한 전이다")]
    Throttled,
    /// 계층 토큰 예산이 바닥났다.
    #[error("토큰 예산이 바닥났다")]
    BudgetExhausted,
    /// 이 프로세스의 실호출 비용이 상한(`AI_BUDGET_USD`)에 닿았다.
    #[error("비용 상한에 닿았다")]
    SpendCapReached,
    /// 연속 실패로 서킷이 열려 있다.
    #[error("서킷 차단 중이다")]
    BreakerOpen,
    /// 동시 호출 상한에 걸렸다 (기다리지 않고 폴백한다).
    #[error("동시 호출 상한이다")]
    Busy,
    /// 호출이 실패했다 (오류 분류 이름만, 본문·키 없음).
    #[error("호출 실패: {0}")]
    Call(&'static str),
    /// 시간 안에 끝나지 않았다.
    #[error("타임아웃")]
    Timeout,
    /// 응답이 스키마와 맞지 않는다.
    #[error("응답이 거부됐다: {}", .0.code())]
    Rejected(RejectReason),
}

/// 호출 시각 장부와 차단기 상태 (프로세스 안).
#[derive(Debug, Default)]
struct State {
    last_call_ms: HashMap<AiLayer, u64>,
    failures: u32,
    open_until_ms: Option<u64>,
}

/// AI 호출 게이트웨이. 복제하면 같은 장부·계측을 본다.
#[derive(Clone)]
pub struct AiGateway {
    client: Option<Arc<dyn LlmClient>>,
    config: AiConfig,
    telemetry: AiTelemetry,
    state: Arc<Mutex<State>>,
    permits: Arc<Semaphore>,
}

impl AiGateway {
    /// `client` 가 `None` 이거나 모드가 `off` 면 모든 호출이 `Fallback::Disabled` 다.
    pub fn new(
        client: Option<Arc<dyn LlmClient>>,
        config: AiConfig,
        telemetry: AiTelemetry,
    ) -> AiGateway {
        let config_permits = config.limits.max_concurrent.max(1);
        AiGateway {
            client,
            config,
            telemetry,
            state: Arc::new(Mutex::new(State::default())),
            permits: Arc::new(Semaphore::new(config_permits)),
        }
    }

    pub fn telemetry(&self) -> &AiTelemetry {
        &self.telemetry
    }

    /// 제안 하나를 요청한다. `now_ms` 는 실제 시각(호출한 쪽이 준다). 응답은 스키마로 파싱한 본문까지만 돌려주고,
    /// 규칙 검증과 확정은 호출한 쪽(엔진)의 몫이다.
    ///
    /// # Errors
    /// 호출하지 못했거나 응답을 쓸 수 없을 때의 `Fallback`. 규칙·템플릿으로 계속하면 된다.
    pub async fn propose(
        &self,
        layer: AiLayer,
        request: LlmRequest,
        now_ms: u64,
    ) -> Result<ProposalBody, Fallback> {
        let text = self.ask(layer, request, now_ms).await?;
        self.accept(layer, parse_body(layer, &text))
    }

    /// 사건 연출 서술 하나를 요청한다 (`Individual` 계층의 예산·타임아웃, SRV-71). `template` 은 서버가 확정한 사실 문장이고,
    /// 응답은 그 사실을 바꾸지 않은 문장만 돌려준다. 어떤 `Err` 든 템플릿 서술이 그대로 남는다.
    ///
    /// # Errors
    /// 호출하지 못했거나 응답을 쓸 수 없을 때의 `Fallback`.
    pub async fn stage(
        &self,
        request: LlmRequest,
        template: &str,
        now_ms: u64,
    ) -> Result<String, Fallback> {
        let layer = AiLayer::Individual;
        let text = self.ask(layer, request, now_ms).await?;
        self.accept(layer, parse_staging(template, &text))
    }

    /// NPC 대화의 이어지는 대사 줄들을 **한 번의 호출**로 요청한다 (`Individual` 계층, SRV-348). `brief.lines` 는 서버 템플릿 줄들이고,
    /// 돌려주는 줄은 같은 길이이며 검사(길이·새 숫자·말해도 되는 글 밖의 장소)에 걸린 줄은 `None`(그 줄은 템플릿 유지)이다.
    ///
    /// # Errors
    /// 호출하지 못했거나 응답을 쓸 수 없을 때(줄 수 불일치·모든 줄 거절)의 `Fallback`.
    pub async fn stage_lines(
        &self,
        request: LlmRequest,
        brief: &DialogueBrief,
        now_ms: u64,
    ) -> Result<Vec<Option<String>>, Fallback> {
        let layer = AiLayer::Individual;
        let text = self.ask(layer, request, now_ms).await?;
        self.accept(layer, parse_dialogue_lines(brief, &text))
    }

    /// NPC 의뢰 제안 하나를 요청한다 (`Individual` 계층, SRV-178). `allowed` 는 서버가 조건을 통과시킨 템플릿 ID 후보이고, 응답은
    /// 그 안의 템플릿과 사실(숫자)을 바꾸지 않은 문구만 돌려준다. 어떤 `Err` 든 서버가 표의 첫 후보와 템플릿 문구로 제안한다.
    ///
    /// # Errors
    /// 호출하지 못했거나 응답을 쓸 수 없을 때의 `Fallback`.
    pub async fn quest(
        &self,
        request: LlmRequest,
        allowed: &[String],
        now_ms: u64,
    ) -> Result<QuestPick, Fallback> {
        let layer = AiLayer::Individual;
        let text = self.ask(layer, request, now_ms).await?;
        self.accept(layer, parse_quest(allowed, &text))
    }

    /// 계층의 실시간 주기 하한이 지났는가 (호출하지 않고 본다: 구동하는 쪽이 하한 전에는 부르지도, 폴백으로 세지도 않으려고).
    pub fn is_due(&self, layer: AiLayer, now_ms: u64) -> bool {
        let floor = u64::try_from(self.config.min_interval(layer).as_millis()).unwrap_or(u64::MAX);
        self.lock()
            .last_call_ms
            .get(&layer)
            .is_none_or(|last| now_ms.saturating_sub(*last) >= floor)
    }

    /// 호출 하나: 꺼짐 확인 → 허용(차단기·예산·주기) → 타임아웃·재시도 호출. 호출 실패는 차단기에 센다.
    async fn ask(
        &self,
        layer: AiLayer,
        request: LlmRequest,
        now_ms: u64,
    ) -> Result<String, Fallback> {
        let Some(client) = self
            .client
            .as_ref()
            .filter(|_| self.config.mode != AiMode::Off && self.config.tier_enabled(layer))
        else {
            return Err(Fallback::Disabled);
        };
        // 상한이 차 있으면 기다리지 않고 폴백한다 (주기 하한 장부도 건드리지 않는다).
        let Ok(_permit) = self.permits.clone().try_acquire_owned() else {
            return Err(self.fell_back(layer, Fallback::Busy));
        };
        self.admit(layer, now_ms)?;
        match self.call(client.as_ref(), layer, request).await {
            Ok(text) => Ok(text),
            Err(fallback) => {
                self.failed(now_ms);
                Err(self.fell_back(layer, fallback))
            }
        }
    }

    /// 파싱·검증 결과를 맞아들인다. 쓸 수 없으면 폴백으로 센다 (호출 자체는 성공이라 차단기는 건드리지 않는다).
    fn accept<T>(&self, layer: AiLayer, parsed: Result<T, RejectReason>) -> Result<T, Fallback> {
        match parsed {
            Ok(value) => {
                self.succeeded();
                Ok(value)
            }
            Err(reason) => Err(self.fell_back(layer, Fallback::Rejected(reason))),
        }
    }

    /// 호출해도 되는지: 차단기 → 예산 → 주기 하한 순으로 본다. 통과하면 호출 시각을 남긴다.
    fn admit(&self, layer: AiLayer, now_ms: u64) -> Result<(), Fallback> {
        let mut state = self.lock();
        if let Some(until) = state.open_until_ms {
            if now_ms < until {
                drop(state);
                return Err(self.fell_back(layer, Fallback::BreakerOpen));
            }
            // 열린 시간이 지났다: 반쯤 열어 한 번 시험한다 (실패하면 다시 열린다).
            state.open_until_ms = None;
            self.telemetry.set_breaker(Breaker::Closed);
        }
        if let Some(cap) = self.config.spend_cap_micro_usd
            && self.telemetry.spent_micro_usd() >= cap
        {
            drop(state);
            return Err(self.fell_back(layer, Fallback::SpendCapReached));
        }
        let used = self.telemetry.layer_tokens(layer);
        if used >= self.config.budget.layer_limit(layer) {
            drop(state);
            return Err(self.fell_back(layer, Fallback::BudgetExhausted));
        }
        let floor = u64::try_from(self.config.min_interval(layer).as_millis()).unwrap_or(u64::MAX);
        if let Some(last) = state.last_call_ms.get(&layer)
            && now_ms.saturating_sub(*last) < floor
        {
            drop(state);
            return Err(self.fell_back(layer, Fallback::Throttled));
        }
        state.last_call_ms.insert(layer, now_ms);
        Ok(())
    }

    /// 타임아웃을 걸고 한 번, 재시도할 만한 오류면 한 번 더 부른다.
    async fn call(
        &self,
        client: &dyn LlmClient,
        layer: AiLayer,
        request: LlmRequest,
    ) -> Result<String, Fallback> {
        let limit = self.config.timeout(layer);
        let request = request.timeout(limit);
        let mut attempts = 0;
        loop {
            attempts += 1;
            // 클라이언트 자체 타임아웃보다 조금 더 기다린 바깥 한도 (클라이언트가 멈춰도 게임은 안 멈춘다).
            let outcome = timeout(
                limit + Duration::from_secs(1),
                client.complete(request.clone()),
            )
            .await;
            match outcome {
                Err(_) if attempts > RETRIES => return Err(Fallback::Timeout),
                Ok(Err(error)) if attempts > RETRIES || !error.is_retryable() => {
                    return Err(Fallback::Call(error.kind()));
                }
                Ok(Ok(response)) => return Ok(response.text),
                _ => {}
            }
        }
    }

    fn succeeded(&self) {
        let mut state = self.lock();
        state.failures = 0;
    }

    fn failed(&self, now_ms: u64) {
        let mut state = self.lock();
        state.failures += 1;
        if state.failures >= self.config.breaker.max_failures {
            let open_ms =
                u64::try_from(self.config.breaker.open_for.as_millis()).unwrap_or(u64::MAX);
            state.open_until_ms = Some(now_ms.saturating_add(open_ms));
            state.failures = 0;
            self.telemetry.set_breaker(Breaker::Open);
            tracing::warn!("AI 연속 실패로 서킷을 연다 (규칙·템플릿으로 계속한다)");
        }
    }

    /// 폴백으로 센다 (꺼진 것은 세지 않는다).
    fn fell_back(&self, layer: AiLayer, fallback: Fallback) -> Fallback {
        if fallback != Fallback::Disabled {
            self.telemetry.record_fallback(layer);
            tracing::info!(?layer, %fallback, "AI 폴백 (오류 분류 이름만, 본문·키 없음)");
        }
        fallback
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl fmt::Debug for AiGateway {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AiGateway")
            .field("mode", &self.config.mode)
            .field("has_client", &self.client.is_some())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
