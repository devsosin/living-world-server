use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use living_world_ai_client::{AiConfig, AiTelemetry, CallRecord, day_of, month_of, now_unix_secs};
use living_world_domain::time::GameTime;
use living_world_protocol::{AiLayer, AiMode, AiStatus, AiUsageRow, Breaker, UsageTotals};
use living_world_storage::{AiUsageStore, MemoryAiUsage};
use serde_json::Value;
use tower::ServiceExt;

use crate::app::{AppState, router};
use crate::clock::FrozenClock;
use crate::world::DEV_WORLD_ID;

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
    get_from(app, path, Some("127.0.0.1:5000"), None).await
}

/// 접속 주소(`None` 이면 모름)와 `Authorization` 값을 정해서 부른다.
async fn get_from(
    app: AppState,
    path: &str,
    peer: Option<&str>,
    auth: Option<&str>,
) -> (StatusCode, Value) {
    let mut request = Request::get(path);
    if let Some(auth) = auth {
        request = request.header("authorization", auth);
    }
    let mut request = request.body(Body::empty()).unwrap();
    if let Some(peer) = peer {
        let addr: SocketAddr = peer.parse().unwrap();
        request.extensions_mut().insert(ConnectInfo(addr));
    }
    let response = router(app).oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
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

fn row(day: &str, layer: AiLayer, cost: u64) -> AiUsageRow {
    AiUsageRow {
        day: day.into(),
        layer,
        provider: "openai".into(),
        model: "m".into(),
        mode: "live".into(),
        totals: UsageTotals {
            calls: 1,
            cost_micro_usd: cost,
            ..UsageTotals::default()
        },
    }
}

#[tokio::test]
async fn stored_usage_feeds_status_and_the_monthly_summary() {
    let store = Arc::new(MemoryAiUsage::new());
    let today = day_of(now_unix_secs());
    let month = month_of(&today).to_owned();
    let first = format!("{month}-01");
    store
        .add_ai_usage(
            DEV_WORLD_ID,
            &[
                row(&today, AiLayer::Chief, 700),
                row(&first, AiLayer::Chief, 300),
                row("2020-01-05", AiLayer::Chief, 999),
            ],
        )
        .await
        .unwrap();
    let state = app(AiMode::Live).await.with_ai_usage(store);
    let (_, body) = get(state.clone(), "/api/ai/status").await;
    let chief = &body["by_layer"]["chief"];
    // 오늘이 1일이면 두 행이 같은 날이다.
    let same_day = today == first;
    assert_eq!(
        chief["today"]["cost_micro_usd"],
        if same_day { 1000 } else { 700 }
    );
    assert_eq!(chief["month"]["cost_micro_usd"], 1000);
    assert_eq!(body["by_layer"]["world"]["month"]["calls"], 0);
    let (status, summary) = get(state.clone(), "/api/ai/usage").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(summary["month"], month.as_str());
    assert_eq!(summary["by_layer"]["chief"]["cost_micro_usd"], 1000);
    assert_eq!(summary["rows"].as_array().unwrap().len(), 1);
    let (_, old) = get(state.clone(), "/api/ai/usage?month=2020-01").await;
    assert_eq!(old["by_layer"]["chief"]["cost_micro_usd"], 999);
    let (bad, _) = get(state, "/api/ai/usage?month=2020-13").await;
    assert_eq!(bad, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn usage_and_proposals_only_answer_loopback_when_no_token_is_set() {
    for path in ["/api/ai/usage", "/api/ai/proposals"] {
        let (status, _) = get_from(app(AiMode::Off).await, path, Some("10.0.0.5:1"), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path} 바깥 접속");
        let (status, _) = get_from(app(AiMode::Off).await, path, None, None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{path} 주소 모름");
        let (status, _) = get_from(app(AiMode::Off).await, path, Some("[::1]:1"), None).await;
        assert_eq!(status, StatusCode::OK, "{path} 루프백");
    }
    let (status, _) = get_from(
        app(AiMode::Off).await,
        "/api/ai/status",
        Some("10.0.0.5:1"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "status 는 열려 있다");
}

#[tokio::test]
async fn usage_and_proposals_need_the_bearer_token_when_one_is_set() {
    let mut state = app(AiMode::Off).await;
    state.set_admin_token(Some("s3cret".into()));
    for path in ["/api/ai/usage", "/api/ai/proposals"] {
        let remote = Some("10.0.0.5:1");
        let (status, _) = get_from(state.clone(), path, remote, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, _) = get_from(state.clone(), path, remote, Some("Bearer wrong!")).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        let (status, _) = get_from(state.clone(), path, remote, Some("Bearer s3cret")).await;
        assert_eq!(status, StatusCode::OK);
    }
}

fn worker_status(breaker: Breaker, used: u64) -> AiStatus {
    let telemetry = AiTelemetry::from_config(&AiConfig {
        mode: AiMode::Live,
        ..AiConfig::default()
    });
    telemetry.record_call(
        AiLayer::Individual,
        CallRecord {
            tokens_in: used,
            tokens_out: 0,
            latency_ms: 90,
        },
    );
    telemetry.set_breaker(breaker);
    telemetry.status()
}

#[tokio::test]
async fn a_fresh_worker_report_shows_its_open_breaker_and_budget_and_a_stale_one_is_only_marked() {
    use living_world_storage::{AiWorkerStatusStore, MemoryAiWorkerStatus};

    let store = Arc::new(MemoryAiWorkerStatus::new());
    let now_ms = now_unix_secs() * 1000;
    store
        .put_ai_worker_status(DEV_WORLD_ID, now_ms, &worker_status(Breaker::Open, 500))
        .await
        .unwrap();
    let state = app(AiMode::Live).await.with_ai_worker_status(store.clone());
    let (_, body) = get(state.clone(), "/api/ai/status").await;
    assert_eq!(body["breaker"], "open");
    assert_eq!(body["budget"]["used"], 500);
    assert_eq!(body["by_layer"]["individual"]["calls"], 1);
    assert_eq!(body["by_layer"]["individual"]["p95_ms"], 90);
    assert_eq!(body["worker"]["stale"], false);

    // 오래된 보고: 값은 합치지 않고 낡았다고만 표시한다.
    store
        .put_ai_worker_status(
            DEV_WORLD_ID,
            now_ms - 120_000,
            &worker_status(Breaker::Open, 500),
        )
        .await
        .unwrap();
    let (_, body) = get(state, "/api/ai/status").await;
    assert_eq!(body["breaker"], "closed");
    assert_eq!(body["budget"]["used"], 0);
    assert_eq!(body["worker"]["stale"], true);
}

#[tokio::test]
async fn without_a_worker_report_the_status_has_no_worker_field() {
    let (_, body) = get(app(AiMode::Live).await, "/api/ai/status").await;
    assert!(body.get("worker").is_none());
}
