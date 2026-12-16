use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use living_world_ai_client::{AiConfig, AiTelemetry, CallRecord};
use living_world_domain::time::GameTime;
use living_world_protocol::{AiLayer, AiMode, AiStatus, Breaker};
use serde_json::Value;
use tower::ServiceExt;

use crate::app::{AppState, router};
use crate::clock::FrozenClock;

async fn app(mode: AiMode) -> AppState {
    let clock = Arc::new(FrozenClock::new(GameTime(0)));
    let mut app = AppState::playable(clock, Some(1)).unwrap();
    let config = AiConfig {
        mode,
        ..AiConfig::default()
    };
    app.set_ai(AiTelemetry::from_config(&config)).await.unwrap();
    app
}

async fn get(app: AppState, path: &str) -> (StatusCode, Value) {
    let response = router(app)
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn status_defaults_to_off_with_all_layers_and_no_secrets() {
    let (status, body) = get(app(AiMode::Off).await, "/api/ai/status").await;
    assert_eq!(status, StatusCode::OK);
    let parsed: AiStatus = serde_json::from_value(body.clone()).unwrap();
    assert_eq!(parsed.mode, AiMode::Off);
    assert_eq!(parsed.breaker, Breaker::Closed);
    assert_eq!(parsed.by_layer.len(), 3);
    let text = body.to_string();
    for forbidden in ["key", "provider", "api"] {
        assert!(!text.contains(forbidden), "{forbidden} 가 응답에 있다");
    }
}

#[tokio::test]
async fn status_is_reachable_without_the_api_prefix_too() {
    let (status, _) = get(app(AiMode::Mock).await, "/ai/status").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn snapshot_ai_matches_the_configured_mode() {
    for (mode, name) in [(AiMode::Off, "off"), (AiMode::Replay, "replay")] {
        let (status, body) = get(app(mode).await, "/api/worlds/dev/snapshot").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["ai"]["mode"], name);
        assert_eq!(body["ai"]["degraded"], false);
    }
}

#[tokio::test]
async fn recorded_calls_show_up_in_status() {
    let state = app(AiMode::Mock).await;
    state.ai().record_call(
        AiLayer::World,
        CallRecord {
            tokens_in: 10,
            tokens_out: 5,
            latency_ms: 30,
        },
    );
    let (_, body) = get(state, "/api/ai/status").await;
    assert_eq!(body["by_layer"]["world"]["calls"], 1);
    assert_eq!(body["budget"]["used"], 15);
}

#[tokio::test]
async fn proposals_lists_recorded_decisions_read_only() {
    use living_world_protocol::{DecisionSource, ProposalDecided};

    let state = app(AiMode::Mock).await;
    let (_, empty) = get(state.clone(), "/api/ai/proposals").await;
    assert_eq!(empty["recent"].as_array().unwrap().len(), 0);
    state
        .world("dev")
        .unwrap()
        .run(|world| {
            world.proposals.push(ProposalDecided {
                layer: AiLayer::World,
                proposer: "world".into(),
                accepted: true,
                reject_reason: None,
                source: DecisionSource::Ai,
            });
        })
        .await
        .unwrap();
    let (status, body) = get(state, "/api/ai/proposals").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["recent"][0]["accepted"], true);
}
