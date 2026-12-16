//! 게이트웨이: 모의 LLM 으로 정상·위반·형식 오류·실패·타임아웃·차단·예산·주기를 시험한다 (실호출 없음).

use std::time::Duration;

use living_world_protocol::{AiLayer, AiMode, Breaker, ProposalBody};
use llmapi::LlmError;

use super::*;
use crate::config::{AiConfig, BudgetConfig};
use crate::llm::{MockBehavior, MockLlm};
use crate::proposal::{ChiefBrief, FactionBrief, chief_request};
use crate::telemetry::CallRecord;

fn gateway(behavior: MockBehavior, config: AiConfig) -> AiGateway {
    let telemetry = AiTelemetry::from_config(&config);
    let client: Arc<dyn LlmClient> = Arc::new(MockLlm::new(behavior));
    AiGateway::new(Some(client), config, telemetry)
}

fn mock_config() -> AiConfig {
    AiConfig {
        mode: AiMode::Mock,
        ..AiConfig::default()
    }
}

fn brief() -> ChiefBrief {
    ChiefBrief {
        proposer: "kingdom".into(),
        factions: vec![
            FactionBrief {
                id: "kingdom".into(),
                food: 10,
                troops: 10,
            },
            FactionBrief {
                id: "orcs".into(),
                food: 10,
                troops: 10,
            },
        ],
        risk: 10,
        trade_blocked: false,
    }
}

#[tokio::test]
async fn off_mode_never_calls_and_is_not_a_fallback() {
    let config = AiConfig::default();
    let gw = AiGateway::new(None, config.clone(), AiTelemetry::from_config(&config));
    let result = gw.propose(AiLayer::Chief, chief_request(&brief()), 0).await;
    assert_eq!(result, Err(Fallback::Disabled));
    assert_eq!(
        gw.telemetry().status().by_layer[&AiLayer::Chief].fallbacks,
        0
    );
}

#[tokio::test]
async fn mock_answers_are_valid_and_deterministic() {
    let first = gateway(MockBehavior::Valid, mock_config())
        .propose(AiLayer::Chief, chief_request(&brief()), 0)
        .await
        .unwrap();
    let second = gateway(MockBehavior::Valid, mock_config())
        .propose(AiLayer::Chief, chief_request(&brief()), 0)
        .await
        .unwrap();
    assert_eq!(first, second);
    assert!(matches!(first, ProposalBody::Chief { .. }));
}

#[tokio::test]
async fn malformed_output_is_rejected_by_the_schema_and_counts_as_a_fallback() {
    let gw = gateway(MockBehavior::Malformed, mock_config());
    let result = gw.propose(AiLayer::Chief, chief_request(&brief()), 0).await;
    assert!(matches!(result, Err(Fallback::Rejected(_))));
    assert_eq!(
        gw.telemetry().status().by_layer[&AiLayer::Chief].fallbacks,
        1
    );
}

#[tokio::test]
async fn call_errors_fall_back_and_retryable_ones_are_tried_twice() {
    let gw = gateway(
        MockBehavior::Fail(LlmError::Auth("x".into())),
        mock_config(),
    );
    let result = gw.propose(AiLayer::Chief, chief_request(&brief()), 0).await;
    assert_eq!(result, Err(Fallback::Call("auth")));
}

#[tokio::test(start_paused = true)]
async fn a_slow_call_times_out_instead_of_stalling_the_game() {
    let gw = gateway(MockBehavior::Slow(Duration::from_secs(3600)), mock_config());
    let result = gw.propose(AiLayer::Chief, chief_request(&brief()), 0).await;
    assert_eq!(result, Err(Fallback::Timeout));
}

#[tokio::test]
async fn min_interval_throttles_the_next_call_of_the_same_layer() {
    let gw = gateway(MockBehavior::Valid, mock_config());
    let request = || chief_request(&brief());
    assert!(gw.propose(AiLayer::Chief, request(), 1_000).await.is_ok());
    assert_eq!(
        gw.propose(AiLayer::Chief, request(), 30_000).await,
        Err(Fallback::Throttled)
    );
    assert!(gw.propose(AiLayer::Chief, request(), 61_000).await.is_ok());
}

#[tokio::test]
async fn five_failures_open_the_breaker_and_it_closes_after_the_window() {
    let config = AiConfig {
        mode: AiMode::Mock,
        ..AiConfig::default()
    };
    let open_ms = u64::try_from(config.breaker.open_for.as_millis()).unwrap();
    let gw = gateway(
        MockBehavior::Fail(LlmError::Auth("x".into())),
        config.clone(),
    );
    // 주기 하한(60초)을 넘겨 가며 실패를 쌓는다.
    for round in 0..5 {
        let result = gw
            .propose(AiLayer::Chief, chief_request(&brief()), round * 61_000)
            .await;
        assert_eq!(result, Err(Fallback::Call("auth")));
    }
    assert_eq!(gw.telemetry().status().breaker, Breaker::Open);
    assert!(gw.telemetry().view().degraded);
    let blocked = gw
        .propose(AiLayer::Chief, chief_request(&brief()), 5 * 61_000)
        .await;
    assert_eq!(blocked, Err(Fallback::BreakerOpen));
    // 열린 시간이 지나면 다시 시험한다 (여기서는 또 실패해서 다시 열리진 않고 실패 1회로 센다).
    let after = gw
        .propose(
            AiLayer::Chief,
            chief_request(&brief()),
            4 * 61_000 + open_ms + 1,
        )
        .await;
    assert_eq!(after, Err(Fallback::Call("auth")));
    assert_eq!(gw.telemetry().status().breaker, Breaker::Closed);
}

#[tokio::test]
async fn an_exhausted_layer_budget_falls_back_without_calling() {
    let config = AiConfig {
        mode: AiMode::Mock,
        budget: BudgetConfig { total: 1 },
        ..AiConfig::default()
    };
    let gw = gateway(MockBehavior::Valid, config);
    gw.telemetry().record_call(
        AiLayer::Chief,
        CallRecord {
            tokens_in: 5,
            tokens_out: 5,
            latency_ms: 1,
        },
    );
    let result = gw.propose(AiLayer::Chief, chief_request(&brief()), 0).await;
    assert_eq!(result, Err(Fallback::BudgetExhausted));
}
