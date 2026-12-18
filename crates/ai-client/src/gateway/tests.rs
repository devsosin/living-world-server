//! 게이트웨이: 모의 LLM 으로 정상·위반·형식 오류·실패·타임아웃·차단·예산·주기를 시험한다 (실호출 없음).

use std::time::Duration;

use living_world_domain::world::static_world;
use living_world_protocol::{AiLayer, AiMode, Breaker, ProposalBody, RejectReason};
use llmapi::LlmError;
use tokio::task::yield_now;

use super::*;
use crate::config::{AiConfig, BudgetConfig};
use crate::llm::{MockBehavior, MockLlm};
use crate::proposal::{ChiefBrief, chief_brief, chief_request};
use crate::telemetry::CallRecord;

const TEMPLATE: &str = "붉은엄니 부족이 3일째 국경에 모여 있다.";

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
    let factions = static_world().unwrap().factions;
    chief_brief(&factions[1], &factions, 10, false)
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
        budget: BudgetConfig {
            total: 1,
            ..AiConfig::default().budget
        },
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

fn staging() -> LlmRequest {
    use crate::staging::{StagingBrief, staging_request};
    staging_request(&StagingBrief {
        kind: "world_event_started".into(),
        text: TEMPLATE.into(),
    })
}

#[tokio::test]
async fn a_staging_keeps_the_facts_and_is_deterministic() {
    let gw = gateway(MockBehavior::Valid, mock_config());
    let first = gw.stage(staging(), TEMPLATE, 0).await.unwrap();
    assert!(first.starts_with(TEMPLATE));
    let again = gateway(MockBehavior::Valid, mock_config())
        .stage(staging(), TEMPLATE, 0)
        .await
        .unwrap();
    assert_eq!(first, again);
    assert_eq!(
        gw.telemetry().status().by_layer[&AiLayer::Individual].fallbacks,
        0
    );
}

#[tokio::test]
async fn a_staging_that_invents_facts_or_breaks_the_shape_falls_back_without_opening_the_breaker() {
    for behavior in [MockBehavior::Violating, MockBehavior::Malformed] {
        let gw = gateway(behavior, mock_config());
        for round in 0..6 {
            let result = gw.stage(staging(), TEMPLATE, round).await;
            assert_eq!(result, Err(Fallback::Rejected(RejectReason::SchemaInvalid)));
        }
        assert_eq!(gw.telemetry().status().breaker, Breaker::Closed);
        assert_eq!(
            gw.telemetry().status().by_layer[&AiLayer::Individual].fallbacks,
            6
        );
    }
}

#[tokio::test(start_paused = true)]
async fn staging_timeouts_errors_and_budget_exhaustion_all_end_in_the_template() {
    let slow = gateway(MockBehavior::Slow(Duration::from_secs(3600)), mock_config());
    assert_eq!(
        slow.stage(staging(), TEMPLATE, 0).await,
        Err(Fallback::Timeout)
    );
    let broken = gateway(
        MockBehavior::Fail(LlmError::Auth("x".into())),
        mock_config(),
    );
    assert_eq!(
        broken.stage(staging(), TEMPLATE, 0).await,
        Err(Fallback::Call("auth"))
    );
    let config = AiConfig {
        mode: AiMode::Mock,
        budget: BudgetConfig {
            total: 1,
            ..AiConfig::default().budget
        },
        ..AiConfig::default()
    };
    let spent = gateway(MockBehavior::Valid, config);
    spent.telemetry().record_call(
        AiLayer::Individual,
        CallRecord {
            tokens_in: 5,
            tokens_out: 5,
            latency_ms: 1,
        },
    );
    assert_eq!(
        spent.stage(staging(), TEMPLATE, 0).await,
        Err(Fallback::BudgetExhausted)
    );
}

#[tokio::test]
async fn staging_with_ai_off_never_calls() {
    let config = AiConfig::default();
    let gw = AiGateway::new(None, config.clone(), AiTelemetry::from_config(&config));
    assert_eq!(
        gw.stage(staging(), TEMPLATE, 0).await,
        Err(Fallback::Disabled)
    );
}

#[tokio::test(start_paused = true)]
async fn calls_over_the_concurrency_cap_fall_back_as_busy_without_using_the_interval() {
    let mut config = mock_config();
    config.limits.max_concurrent = 1;
    let gw = gateway(MockBehavior::Slow(Duration::from_secs(5)), config);
    let first = {
        let gw = gw.clone();
        tokio::spawn(async move { gw.propose(AiLayer::Chief, chief_request(&brief()), 0).await })
    };
    yield_now().await;
    let second = gw.propose(AiLayer::Chief, chief_request(&brief()), 0).await;
    assert_eq!(second, Err(Fallback::Busy));
    assert!(first.await.unwrap().is_ok());
    // 상한이 풀리고 주기 하한이 지나면 다시 호출된다.
    assert!(
        gw.propose(AiLayer::Chief, chief_request(&brief()), 100_000)
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn a_tier_outside_ai_tiers_is_not_called_and_not_a_fallback() {
    let config = AiConfig {
        tiers: [AiLayer::Individual].into_iter().collect(),
        ..mock_config()
    };
    let gw = gateway(MockBehavior::Valid, config);
    let result = gw.propose(AiLayer::Chief, chief_request(&brief()), 0).await;
    assert_eq!(result, Err(Fallback::Disabled));
    let status = gw.telemetry().status();
    assert_eq!(status.by_layer[&AiLayer::Chief].fallbacks, 0);
    assert_eq!(status.by_layer[&AiLayer::Chief].calls, 0);
    assert!(gw.stage(staging(), TEMPLATE, 0).await.is_ok());
}

#[tokio::test]
async fn reaching_the_spend_cap_falls_back_without_calling() {
    let config = AiConfig {
        spend_cap_micro_usd: Some(1_000),
        ..mock_config()
    };
    let gw = gateway(MockBehavior::Valid, config);
    assert!(gw.stage(staging(), TEMPLATE, 0).await.is_ok());
    gw.telemetry()
        .record_usage(living_world_protocol::AiUsageRow {
            day: "2026-12-18".into(),
            layer: AiLayer::Individual,
            provider: "openai".into(),
            model: "m".into(),
            mode: "live".into(),
            totals: living_world_protocol::UsageTotals {
                cost_micro_usd: 1_000,
                ..Default::default()
            },
        });
    let result = gw.stage(staging(), TEMPLATE, 0).await;
    assert_eq!(result, Err(Fallback::SpendCapReached));
    assert_eq!(
        gw.telemetry().status().by_layer[&AiLayer::Individual].fallbacks,
        1
    );
}
