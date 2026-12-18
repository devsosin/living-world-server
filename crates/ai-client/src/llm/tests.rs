//! 클라이언트 만들기: 실호출 없는 모드(mock·replay)만 만들고, 키·설정이 없으면 만들지 않는다.

mod http;

use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs, process};

use living_world_domain::world::static_world;
use living_world_protocol::{AiLayer, AiMode};
use llmapi::{LlmClient, LlmError, Usage};

use super::*;
use crate::proposal::{ChiefBrief, chief_brief, chief_request};

fn config(mode: AiMode) -> AiConfig {
    AiConfig {
        mode,
        ..AiConfig::default()
    }
}

fn brief() -> ChiefBrief {
    let factions = static_world().unwrap().factions;
    chief_brief(&factions[0], &factions, 0, false)
}

#[test]
fn tiers_follow_the_design() {
    assert_eq!(tier_of(AiLayer::World), Tier::World);
    assert_eq!(tier_of(AiLayer::Chief), Tier::Chief);
    assert_eq!(tier_of(AiLayer::Individual), Tier::Npc);
}

#[test]
fn off_builds_no_client() {
    let telemetry = AiTelemetry::default();
    assert!(
        build_client(&config(AiMode::Off), |_| None, &telemetry)
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn mock_client_answers_and_meters_into_telemetry() {
    let telemetry = AiTelemetry::from_config(&config(AiMode::Mock));
    let client = build_client(&config(AiMode::Mock), |_| None, &telemetry)
        .unwrap()
        .unwrap();
    let response = client.complete(chief_request(&brief())).await.unwrap();
    assert!(!response.text.is_empty());
    let chief = telemetry.status().by_layer[&AiLayer::Chief];
    assert_eq!(chief.calls, 1);
    assert!(chief.tokens_in > 0);
}

#[tokio::test]
async fn replay_without_a_recording_fails_and_never_reaches_the_network() {
    let dir = env::temp_dir().join(format!("lw-ai-replay-{}", process::id()));
    fs::create_dir_all(&dir).unwrap();
    let cfg = AiConfig {
        mode: AiMode::Replay,
        replay_dir: Some(dir.clone()),
        ..AiConfig::default()
    };
    let telemetry = AiTelemetry::from_config(&cfg);
    let client = build_client(&cfg, |_| None, &telemetry).unwrap().unwrap();
    let error = client.complete(chief_request(&brief())).await.unwrap_err();
    assert!(matches!(error, LlmError::NoRecording(_)), "{error}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn replay_and_live_need_their_settings() {
    let telemetry = AiTelemetry::default();
    for mode in [AiMode::Replay, AiMode::Record] {
        let result = build_client(&config(mode), |_| None, &telemetry);
        assert!(
            matches!(result, Err(BuildError::Missing { .. })),
            "{mode:?}"
        );
    }
    // 라우팅이 없어도 기본 라우팅으로 만들어진다 (키가 없으면 등급이 못 쓰는 상태일 뿐).
    assert!(build_client(&config(AiMode::Live), |_| None, &telemetry).is_ok());
    let missing_file = AiConfig {
        mode: AiMode::Live,
        llm_config: Some(PathBuf::from("/nonexistent/llm.toml")),
        ..AiConfig::default()
    };
    assert!(matches!(
        build_client(&missing_file, |_| None, &telemetry),
        Err(BuildError::Llm(_))
    ));
}

#[test]
fn default_routing_is_opus_opus_haiku_with_level_thinking() {
    let none = |_: &str| None;
    let get = |name: &str| default_routing_value(name, &none);
    assert_eq!(get("LLM_WORLD_MODEL").as_deref(), Some("claude-opus-5-5"));
    assert_eq!(get("LLM_CHIEF_MODEL").as_deref(), Some("claude-opus-5-5"));
    assert_eq!(get("LLM_NPC_MODEL").as_deref(), Some("claude-haiku-5-5"));
    for tier in ["WORLD", "CHIEF", "NPC"] {
        assert_eq!(
            get(&format!("LLM_{tier}_PROVIDER")).as_deref(),
            Some("anthropic")
        );
        assert_eq!(
            get(&format!("LLM_{tier}_THINKING_MODE")).as_deref(),
            Some("level")
        );
    }
    assert_eq!(get("LLM_WORLD_TIMEOUT_SECS"), None);
}

#[test]
fn an_environment_set_tier_drops_its_default_but_keeps_the_others() {
    let env = |name: &str| (name == "LLM_NPC_PROVIDER").then(|| "openai".to_owned());
    let get = |name: &str| default_routing_value(name, &env);
    assert_eq!(get("LLM_NPC_MODEL"), None);
    assert_eq!(get("LLM_NPC_THINKING_MODE"), None);
    assert_eq!(get("LLM_WORLD_MODEL").as_deref(), Some("claude-opus-5-5"));
}

#[tokio::test]
async fn a_recording_made_with_the_mock_replays_the_same_answer() {
    let dir = env::temp_dir().join(format!("lw-ai-record-{}", process::id()));
    fs::create_dir_all(&dir).unwrap();
    // 녹화 쪽도 모의 LLM 이 안쪽이라 실호출은 없다.
    let recorder = RecordReplayClient::new(
        MockLlm::new(MockBehavior::Valid),
        dir.clone(),
        ReplayMode::Record,
    );
    let recorded = recorder.complete(chief_request(&brief())).await.unwrap();
    let cfg = AiConfig {
        mode: AiMode::Replay,
        replay_dir: Some(dir.clone()),
        ..AiConfig::default()
    };
    let client = build_client(&cfg, |_| None, &AiTelemetry::from_config(&cfg))
        .unwrap()
        .unwrap();
    let replayed = client.complete(chief_request(&brief())).await.unwrap();
    assert_eq!(replayed.text, recorded.text);
    fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn price_file_prices_live_calls_but_a_bad_file_fails_the_build() {
    let dir = env::temp_dir().join(format!("lw-ai-price-{}", process::id()));
    fs::create_dir_all(&dir).unwrap();
    let bad = AiConfig {
        mode: AiMode::Mock,
        price_table: Some(dir.join("missing.toml")),
        ..AiConfig::default()
    };
    assert!(matches!(
        build_client(&bad, |_| None, &AiTelemetry::default()),
        Err(BuildError::Llm(_))
    ));
    let file = dir.join("prices.toml");
    fs::write(
        &file,
        "[models.m]\ninput_micro_usd_per_mtok = 1\noutput_micro_usd_per_mtok = 2\n",
    )
    .unwrap();
    let good = AiConfig {
        mode: AiMode::Mock,
        price_table: Some(file),
        ..AiConfig::default()
    };
    let telemetry = AiTelemetry::from_config(&good);
    let client = build_client(&good, |_| None, &telemetry).unwrap().unwrap();
    client.complete(chief_request(&brief())).await.unwrap();
    // 모의 호출은 비용 0 이고 모의 호출로 센다.
    let today = telemetry.status().by_layer[&AiLayer::Chief].today;
    assert_eq!(
        (today.calls, today.simulated_calls, today.cost_micro_usd),
        (1, 1, 0)
    );
    assert!(today.tokens_in > 0);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn replay_with_a_missing_directory_fails_at_build() {
    let cfg = AiConfig {
        mode: AiMode::Replay,
        replay_dir: Some(PathBuf::from("/nonexistent/lw-ai-snapshots")),
        ..AiConfig::default()
    };
    let result = build_client(&cfg, |_| None, &AiTelemetry::from_config(&cfg));
    assert!(matches!(result, Err(BuildError::ReplayDirMissing(_))));
}

#[tokio::test]
async fn snapshots_hold_no_key_values() {
    const FAKE_KEY: &str = "sk-test-not-a-real-key-123456";
    let dir = env::temp_dir().join(format!("lw-ai-nokey-{}", process::id()));
    fs::create_dir_all(&dir).unwrap();
    let recorder = RecordReplayClient::new(
        MockLlm::new(MockBehavior::Valid),
        dir.clone(),
        ReplayMode::Record,
    );
    recorder.complete(chief_request(&brief())).await.unwrap();
    let files = walk(&dir);
    assert!(!files.is_empty());
    for file in files {
        let body = fs::read_to_string(&file).unwrap().to_lowercase();
        assert!(!body.contains(FAKE_KEY) && !body.contains("authorization"));
    }
    fs::remove_dir_all(dir).unwrap();
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out
}

#[test]
fn default_routing_falls_back_to_openai_per_tier_and_never_names_gemini() {
    let none = |_: &str| None;
    let get = |name: &str| default_routing_value(name, &none);
    for (tier, model) in [
        ("WORLD", "gpt-6.3-astra"),
        ("CHIEF", "gpt-6.2-sol"),
        ("NPC", "gpt-6-luna"),
    ] {
        assert_eq!(
            get(&format!("LLM_{tier}_FALLBACK_PROVIDER")).as_deref(),
            Some("openai")
        );
        assert_eq!(
            get(&format!("LLM_{tier}_FALLBACK_MODEL")).as_deref(),
            Some(model)
        );
    }
    for tier in DEFAULT_TIER_ROUTING {
        assert_ne!(tier.provider, "gemini");
        assert_ne!(tier.fallback_provider, "gemini");
    }
}

#[test]
fn the_default_routing_builds_a_valid_router_and_a_missing_anthropic_key_uses_the_fallback() {
    let cfg = config(AiMode::Live);
    let only_openai = |name: &str| (name == "OPENAI_API_KEY").then(|| "fake-not-a-secret".into());
    let with_openai = router(&cfg, &only_openai, false).unwrap();
    for tier in Tier::ALL {
        assert!(
            with_openai.is_available(tier),
            "{tier} 는 폴백으로 쓸 수 있어야 한다"
        );
    }
    let (provider, _) = with_openai.target(Tier::Npc).unwrap();
    assert_eq!(provider.as_str(), "openai");
    let (provider, model) = with_openai.configured_fallback(Tier::World).unwrap();
    assert_eq!(
        (provider.as_str(), model.as_str()),
        ("openai", "gpt-6.3-astra")
    );
    // 키가 아무것도 없으면 쓸 수 없다 (템플릿으로 내려간다).
    let none = router(&cfg, &|_: &str| None, false).unwrap();
    assert!(!none.is_available(Tier::World));
}

fn usage_record(
    outcome: Outcome,
    provider: Option<Provider>,
    fallback: Option<FallbackNote>,
) -> UsageRecord {
    UsageRecord {
        tier: Tier::Npc,
        provider,
        model: None,
        prompt_version: None,
        prompt_hash: String::new(),
        usage: Usage::default(),
        cost_micro_usd: Some(0),
        estimated_live_cost_micro_usd: None,
        latency: Duration::ZERO,
        outcome,
        mode: Mode::Live,
        at_unix_secs: 0,
        fallback,
    }
}

fn auth_of(telemetry: &AiTelemetry) -> Vec<(String, ProviderAuth)> {
    telemetry.status().provider_auth.into_iter().collect()
}

#[test]
fn an_auth_rejection_is_reported_per_provider_and_a_later_success_clears_it() {
    let telemetry = AiTelemetry::default();
    let sink = TelemetrySink(telemetry.clone());
    telemetry.set_providers([("anthropic".to_owned(), true), ("openai".to_owned(), true)].into());
    assert_eq!(
        auth_of(&telemetry),
        [
            ("anthropic".to_owned(), ProviderAuth::Unknown),
            ("openai".to_owned(), ProviderAuth::Unknown)
        ]
    );
    // 주 공급자가 401 → 폴백(OpenAI)이 답했다.
    let note = FallbackNote {
        primary_provider: Some(Provider::Anthropic),
        primary_model: None,
        primary_error: "auth",
        fallback_provider: Some(Provider::OpenAi),
        fallback_model: None,
        fallback_error: None,
    };
    sink.record(&usage_record(
        Outcome::Ok,
        Some(Provider::OpenAi),
        Some(note),
    ));
    assert_eq!(
        auth_of(&telemetry),
        [
            ("anthropic".to_owned(), ProviderAuth::Rejected),
            ("openai".to_owned(), ProviderAuth::Ok)
        ]
    );
    // 일시 오류로 폴백한 경우는 인증 결과를 바꾸지 않는다.
    let transient = FallbackNote {
        primary_error: "timeout",
        ..FallbackNote {
            primary_provider: Some(Provider::Anthropic),
            primary_model: None,
            primary_error: "",
            fallback_provider: Some(Provider::OpenAi),
            fallback_model: None,
            fallback_error: None,
        }
    };
    sink.record(&usage_record(
        Outcome::Ok,
        Some(Provider::OpenAi),
        Some(transient),
    ));
    assert_eq!(auth_of(&telemetry)[0].1, ProviderAuth::Rejected);
    // 키를 새로 넣어 Anthropic 이 답하면 ok 로 돌아온다.
    sink.record(&usage_record(Outcome::Ok, Some(Provider::Anthropic), None));
    assert_eq!(auth_of(&telemetry)[0].1, ProviderAuth::Ok);
    // 폴백 없이 401 로 실패해도 거부로 보인다.
    sink.record(&usage_record(
        Outcome::Error("auth"),
        Some(Provider::Anthropic),
        None,
    ));
    assert_eq!(auth_of(&telemetry)[0].1, ProviderAuth::Rejected);
}
