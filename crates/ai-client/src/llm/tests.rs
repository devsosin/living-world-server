//! 클라이언트 만들기: 실호출 없는 모드(mock·replay)만 만들고, 키·설정이 없으면 만들지 않는다.

use std::path::PathBuf;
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
    for mode in [AiMode::Replay, AiMode::Live, AiMode::Record] {
        let result = build_client(&config(mode), |_| None, &telemetry);
        assert!(
            matches!(result, Err(BuildError::Missing { .. })),
            "{mode:?}"
        );
    }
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
