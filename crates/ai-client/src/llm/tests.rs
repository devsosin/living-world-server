//! 클라이언트 만들기: 실호출 없는 모드(mock·replay)만 만들고, 키·설정이 없으면 만들지 않는다.

mod http;

use std::path::{Path, PathBuf};
use std::{env, fs, process};

use living_world_domain::world::static_world;
use living_world_protocol::{AiLayer, AiMode};
use llmapi::{LlmClient, LlmError};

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
