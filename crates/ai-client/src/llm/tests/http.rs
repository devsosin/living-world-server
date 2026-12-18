//! 실공급자 경로(live)를 로컬 모의 HTTP 서버로 시험한다: 키·네트워크 없이 429·5xx·타임아웃·형식 오류·거절·키 없음이
//! 게이트웨이의 폴백으로 이어지는지 본다. 가짜 키는 이 파일 안에만 있다.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use std::{env, fs, process};

use living_world_domain::world::static_world;
use living_world_protocol::{AiLayer, AiMode, ProposalBody, ProviderAuth};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::sleep;

use crate::config::{AiConfig, LimitConfig};
use crate::gateway::{AiGateway, Fallback};
use crate::llm::*;
use crate::proposal::{ChiefBrief, chief_brief, chief_request};

const FAKE_KEY: &str = "sk-fake-key-for-tests-only-123";

/// 순서대로 답을 돌려주는 모의 서버 (마지막 답은 반복). 받은 요청 수를 센다.
struct Server {
    url: String,
    hits: Arc<AtomicUsize>,
}

struct Reply {
    status: u16,
    body: String,
    delay: Duration,
}

impl Reply {
    fn new(status: u16, body: &str) -> Reply {
        Reply {
            status,
            body: body.to_owned(),
            delay: Duration::ZERO,
        }
    }
}

async fn serve(replies: Vec<Reply>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let hits = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&hits);
    let replies = Arc::new(replies);
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let n = counter.fetch_add(1, Ordering::SeqCst);
            let replies = Arc::clone(&replies);
            tokio::spawn(async move {
                read_request(&mut socket).await;
                let reply = &replies[n.min(replies.len() - 1)];
                sleep(reply.delay).await;
                let head = format!(
                    "HTTP/1.1 {} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    reply.status,
                    reply.body.len()
                );
                let _ = socket.write_all(head.as_bytes()).await;
                let _ = socket.write_all(reply.body.as_bytes()).await;
                let _ = socket.shutdown().await;
            });
        }
    });
    Server { url, hits }
}

/// 머리와 본문을 끝까지 읽는다 (읽지 않고 닫으면 클라이언트가 연결 오류를 본다).
async fn read_request(socket: &mut TcpStream) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let Ok(n) = socket.read(&mut chunk).await else {
            return;
        };
        if n == 0 {
            return;
        }
        buf.extend_from_slice(&chunk[..n]);
        let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") else {
            continue;
        };
        let head = String::from_utf8_lossy(&buf[..end]).to_lowercase();
        let len: usize = head
            .lines()
            .find_map(|line| line.strip_prefix("content-length:"))
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(0);
        if buf.len() >= end + 4 + len {
            return;
        }
    }
}

fn openai_body(text: &str) -> String {
    json!({
        "id": "resp_1", "object": "response", "status": "completed", "model": "chief-model",
        "output": [{"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": text}]}],
        "usage": {"input_tokens": 120, "output_tokens": 40, "total_tokens": 160}
    })
    .to_string()
}

fn refusal_body() -> String {
    json!({"status": "completed", "output": [{"type": "message", "content": [{"type": "refusal", "refusal": "cannot"}]}]})
        .to_string()
}

/// Chief 한 계층만 OpenAI(모의 서버)로 보내는 라우팅 파일을 쓰고 live 게이트웨이를 만든다.
fn live_gateway(url: &str, key: Option<&str>, tag: &str) -> (AiGateway, AiTelemetry) {
    let dir = env::temp_dir().join(format!("lw-ai-http-{}-{tag}", process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("llm.toml");
    fs::write(
        &file,
        format!(
            "[tiers.chief]\nprovider = \"openai\"\nmodel = \"chief-model\"\n\n[providers.openai]\nbase_url = \"{url}\"\n"
        ),
    )
    .unwrap();
    let config = AiConfig {
        mode: AiMode::Live,
        llm_config: Some(file),
        limits: LimitConfig {
            timeout_strategic: Duration::from_millis(300),
            ..AiConfig::default().limits
        },
        ..AiConfig::default()
    };
    let key = key.map(str::to_owned);
    let lookup = move |name: &str| (name == "OPENAI_API_KEY").then(|| key.clone()).flatten();
    let telemetry = AiTelemetry::from_config(&config);
    let client = build_client(&config, lookup, &telemetry).unwrap();
    fs::remove_dir_all(dir).unwrap();
    (AiGateway::new(client, config, telemetry.clone()), telemetry)
}

fn brief() -> ChiefBrief {
    let factions = static_world().unwrap().factions;
    chief_brief(&factions[0], &factions, 0, false)
}

async fn valid_text() -> String {
    MockLlm::new(MockBehavior::Valid)
        .complete(chief_request(&brief()))
        .await
        .unwrap()
        .text
}

async fn propose(gateway: &AiGateway) -> Result<ProposalBody, Fallback> {
    gateway
        .propose(AiLayer::Chief, chief_request(&brief()), 0)
        .await
}

#[tokio::test]
async fn a_good_reply_is_accepted_and_metered() {
    let server = serve(vec![Reply::new(200, &openai_body(&valid_text().await))]).await;
    let (gateway, telemetry) = live_gateway(&server.url, Some(FAKE_KEY), "ok");
    assert!(propose(&gateway).await.is_ok());
    let chief = telemetry.status().by_layer[&AiLayer::Chief];
    assert_eq!(
        (chief.calls, chief.tokens_in, chief.tokens_out),
        (1, 120, 40)
    );
}

#[tokio::test]
async fn rate_limit_is_retried_once_then_falls_back() {
    let server = serve(vec![Reply::new(
        429,
        r#"{"error":{"message":"slow down"}}"#,
    )])
    .await;
    let (gateway, _) = live_gateway(&server.url, Some(FAKE_KEY), "429");
    assert_eq!(propose(&gateway).await, Err(Fallback::Call("rate_limited")));
    assert_eq!(server.hits.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_server_error_then_a_good_reply_recovers_on_the_retry() {
    let server = serve(vec![
        Reply::new(503, r#"{"error":{"message":"down"}}"#),
        Reply::new(200, &openai_body(&valid_text().await)),
    ])
    .await;
    let (gateway, _) = live_gateway(&server.url, Some(FAKE_KEY), "5xx");
    assert!(propose(&gateway).await.is_ok());
    assert_eq!(server.hits.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_persistent_server_error_falls_back() {
    let server = serve(vec![Reply::new(500, r#"{"error":{"message":"boom"}}"#)]).await;
    let (gateway, telemetry) = live_gateway(&server.url, Some(FAKE_KEY), "500");
    assert_eq!(propose(&gateway).await, Err(Fallback::Call("server")));
    assert_eq!(telemetry.status().by_layer[&AiLayer::Chief].fallbacks, 1);
}

#[tokio::test]
async fn a_bad_key_is_not_retried() {
    let server = serve(vec![Reply::new(401, r#"{"error":{"message":"bad key"}}"#)]).await;
    let (gateway, _) = live_gateway(&server.url, Some(FAKE_KEY), "401");
    assert_eq!(propose(&gateway).await, Err(Fallback::Call("auth")));
    assert_eq!(server.hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_slow_reply_times_out_and_falls_back() {
    let slow = Reply {
        delay: Duration::from_secs(5),
        ..Reply::new(200, &openai_body("{}"))
    };
    let server = serve(vec![slow]).await;
    let (gateway, _) = live_gateway(&server.url, Some(FAKE_KEY), "slow");
    let result = propose(&gateway).await;
    assert!(
        matches!(result, Err(Fallback::Timeout | Fallback::Call("timeout"))),
        "{result:?}"
    );
}

#[tokio::test]
async fn malformed_model_output_is_rejected_not_committed() {
    let server = serve(vec![Reply::new(200, &openai_body("이건 JSON 이 아니다"))]).await;
    let (gateway, _) = live_gateway(&server.url, Some(FAKE_KEY), "malformed");
    assert!(matches!(
        propose(&gateway).await,
        Err(Fallback::Rejected(_))
    ));
}

#[tokio::test]
async fn a_refusal_falls_back() {
    let server = serve(vec![Reply::new(200, &refusal_body())]).await;
    let (gateway, _) = live_gateway(&server.url, Some(FAKE_KEY), "refusal");
    assert_eq!(propose(&gateway).await, Err(Fallback::Call("refused")));
}

#[tokio::test]
async fn a_missing_key_makes_the_tier_unavailable_without_any_request() {
    let server = serve(vec![Reply::new(200, &openai_body("{}"))]).await;
    let (gateway, _) = live_gateway(&server.url, None, "nokey");
    assert_eq!(propose(&gateway).await, Err(Fallback::Call("unavailable")));
    assert_eq!(server.hits.load(Ordering::SeqCst), 0);
}

#[test]
fn env_only_routing_builds_without_a_file_and_needs_a_model() {
    let lookup = |name: &str| match name {
        "OPENAI_API_KEY" => Some(FAKE_KEY.to_owned()),
        "LLM_CHIEF_PROVIDER" => Some("openai".to_owned()),
        "LLM_CHIEF_MODEL" => Some("chief-model".to_owned()),
        _ => None,
    };
    let config = AiConfig {
        mode: AiMode::Live,
        env_routing: true,
        ..AiConfig::default()
    };
    let telemetry = AiTelemetry::from_config(&config);
    assert!(build_client(&config, lookup, &telemetry).unwrap().is_some());
    // 공급자만 있고 모델이 없으면 시작에서 막는다.
    let no_model = |name: &str| match name {
        "OPENAI_API_KEY" => Some(FAKE_KEY.to_owned()),
        "LLM_CHIEF_PROVIDER" => Some("openai".to_owned()),
        _ => None,
    };
    assert!(build_client(&config, no_model, &telemetry).is_err());
}

#[tokio::test]
async fn a_real_adapter_call_in_record_mode_replays_without_the_network() {
    let text = valid_text().await;
    let server = serve(vec![Reply::new(200, &openai_body(&text))]).await;
    let dir = env::temp_dir().join(format!("lw-ai-http-{}-record", process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("llm.toml");
    fs::write(
        &file,
        format!(
            "[tiers.chief]\nprovider = \"openai\"\nmodel = \"chief-model\"\n\n[providers.openai]\nbase_url = \"{}\"\n",
            server.url
        ),
    )
    .unwrap();
    let snapshots = dir.join("snapshots");
    fs::create_dir_all(&snapshots).unwrap();
    let record = AiConfig {
        mode: AiMode::Record,
        llm_config: Some(file),
        replay_dir: Some(snapshots.clone()),
        ..AiConfig::default()
    };
    let lookup = |name: &str| (name == "OPENAI_API_KEY").then(|| FAKE_KEY.to_owned());
    let telemetry = AiTelemetry::from_config(&record);
    let client = build_client(&record, lookup, &telemetry).unwrap().unwrap();
    let recorded = client.complete(chief_request(&brief())).await.unwrap();
    assert_eq!(server.hits.load(Ordering::SeqCst), 1);

    // 재생은 키도 서버도 없이 같은 답을 준다.
    let replay = AiConfig {
        mode: AiMode::Replay,
        replay_dir: Some(snapshots),
        env_routing: true,
        ..AiConfig::default()
    };
    let routing = |name: &str| match name {
        "LLM_CHIEF_PROVIDER" => Some("openai".to_owned()),
        "LLM_CHIEF_MODEL" => Some("chief-model".to_owned()),
        _ => None,
    };
    let client = build_client(&replay, routing, &AiTelemetry::from_config(&replay))
        .unwrap()
        .unwrap();
    let replayed = client.complete(chief_request(&brief())).await.unwrap();
    assert_eq!(replayed.text, recorded.text);
    assert_eq!(server.hits.load(Ordering::SeqCst), 1);
    for entry in walk_files(&dir) {
        let body = fs::read_to_string(&entry).unwrap_or_default();
        assert!(
            !body.contains(FAKE_KEY),
            "{} holds the key",
            entry.display()
        );
    }
    fs::remove_dir_all(dir).unwrap();
}

fn walk_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk_files(&path));
        } else {
            out.push(path);
        }
    }
    out
}

fn anthropic_body(text: &str) -> String {
    json!({
        "stop_reason": "end_turn",
        "content": [{"type": "text", "text": text}],
        "usage": {"input_tokens": 100, "output_tokens": 30}
    })
    .to_string()
}

/// Chief 등급: 주 = Anthropic(모의 서버 `primary`), 폴백 = OpenAI(모의 서버 `backup`). 쿨다운은 짧게 둔다.
fn skip_client(
    primary: &str,
    backup: &str,
    cooldown: Duration,
    tag: &str,
) -> (Arc<dyn LlmClient>, AiTelemetry) {
    let dir = env::temp_dir().join(format!("lw-ai-http-{}-{tag}", process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("llm.toml");
    fs::write(
        &file,
        format!(
            "[tiers.chief]\nprovider = \"anthropic\"\nmodel = \"primary-model\"\n\n[tiers.chief.fallback]\nprovider = \"openai\"\nmodel = \"backup-model\"\n\n[providers.anthropic]\nbase_url = \"{primary}\"\n\n[providers.openai]\nbase_url = \"{backup}\"\n"
        ),
    )
    .unwrap();
    let config = AiConfig {
        mode: AiMode::Live,
        llm_config: Some(file),
        limits: LimitConfig {
            auth_cooldown: cooldown,
            ..AiConfig::default().limits
        },
        ..AiConfig::default()
    };
    let lookup = |name: &str| {
        matches!(name, "OPENAI_API_KEY" | "ANTHROPIC_API_KEY").then(|| FAKE_KEY.to_owned())
    };
    let telemetry = AiTelemetry::from_config(&config);
    let client = build_client(&config, lookup, &telemetry).unwrap().unwrap();
    fs::remove_dir_all(dir).unwrap();
    (client, telemetry)
}

async fn chief(client: &Arc<dyn LlmClient>) -> Result<llmapi::LlmResponse, llmapi::LlmError> {
    client.complete(chief_request(&brief())).await
}

fn hits(server: &Server) -> usize {
    server.hits.load(Ordering::SeqCst)
}

#[tokio::test]
async fn a_rejected_primary_is_skipped_for_the_cooldown_then_retried_once() {
    let text = valid_text().await;
    let primary = serve(vec![
        Reply::new(401, r#"{"error":{"message":"bad key"}}"#),
        Reply::new(401, r#"{"error":{"message":"bad key"}}"#),
    ])
    .await;
    let backup = serve(vec![Reply::new(200, &openai_body(&text))]).await;
    let (client, telemetry) = skip_client(
        &primary.url,
        &backup.url,
        Duration::from_millis(600),
        "skip",
    );

    // 첫 호출: 주 공급자가 401 → 폴백이 답한다. 쿨다운이 시작되고 상태에 건너뛰기가 보인다.
    assert!(chief(&client).await.is_ok());
    assert_eq!((hits(&primary), hits(&backup)), (1, 1));
    let status = telemetry.status();
    assert_eq!(status.provider_auth["anthropic"], ProviderAuth::Rejected);
    assert!(status.provider_skip["anthropic"] >= 1);
    assert!(!status.provider_skip.contains_key("openai"));

    // 쿨다운 동안: 주 공급자에는 요청이 가지 않고 폴백으로 바로 간다.
    assert!(chief(&client).await.is_ok());
    assert!(chief(&client).await.is_ok());
    assert_eq!((hits(&primary), hits(&backup)), (1, 3));

    // 쿨다운이 끝나면 한 번 다시 시도하고, 또 거부되면 쿨다운이 새로 시작한다.
    sleep(Duration::from_millis(700)).await;
    assert!(chief(&client).await.is_ok());
    assert_eq!((hits(&primary), hits(&backup)), (2, 4));
    assert!(chief(&client).await.is_ok());
    assert_eq!((hits(&primary), hits(&backup)), (2, 5));
    assert!(telemetry.status().provider_skip.contains_key("anthropic"));
}

#[tokio::test]
async fn a_primary_that_passes_after_the_cooldown_stops_being_skipped() {
    let text = valid_text().await;
    let primary = serve(vec![
        Reply::new(403, r#"{"error":{"message":"forbidden"}}"#),
        Reply::new(200, &anthropic_body(&text)),
    ])
    .await;
    let backup = serve(vec![Reply::new(200, &openai_body(&text))]).await;
    let (client, telemetry) = skip_client(
        &primary.url,
        &backup.url,
        Duration::from_millis(400),
        "recover",
    );

    assert!(chief(&client).await.is_ok());
    assert_eq!((hits(&primary), hits(&backup)), (1, 1));
    sleep(Duration::from_millis(500)).await;
    // 다시 시도한 호출이 통과하면 건너뛰기가 풀린다.
    assert!(chief(&client).await.is_ok());
    assert_eq!((hits(&primary), hits(&backup)), (2, 1));
    let status = telemetry.status();
    assert_eq!(status.provider_auth["anthropic"], ProviderAuth::Ok);
    assert!(status.provider_skip.is_empty());
    assert!(chief(&client).await.is_ok());
    assert_eq!((hits(&primary), hits(&backup)), (3, 1));
}

#[tokio::test]
async fn a_tier_without_a_fallback_still_calls_its_rejected_provider() {
    let primary = serve(vec![Reply::new(401, r#"{"error":{"message":"bad key"}}"#)]).await;
    let dir = env::temp_dir().join(format!("lw-ai-http-{}-nofb", process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("llm.toml");
    fs::write(
        &file,
        format!(
            "[tiers.chief]\nprovider = \"anthropic\"\nmodel = \"primary-model\"\n\n[providers.anthropic]\nbase_url = \"{}\"\n",
            primary.url
        ),
    )
    .unwrap();
    let config = AiConfig {
        mode: AiMode::Live,
        llm_config: Some(file),
        ..AiConfig::default()
    };
    let lookup = |name: &str| (name == "ANTHROPIC_API_KEY").then(|| FAKE_KEY.to_owned());
    let telemetry = AiTelemetry::from_config(&config);
    let client = build_client(&config, lookup, &telemetry).unwrap().unwrap();
    fs::remove_dir_all(dir).unwrap();
    assert!(chief(&client).await.is_err());
    assert!(chief(&client).await.is_err());
    // 건너뛸 폴백이 없으니 매번 호출한다 (거부 상태는 그대로 보인다).
    assert_eq!(hits(&primary), 2);
}
