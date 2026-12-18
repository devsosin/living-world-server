use std::sync::Arc;

use living_world_ai_client::{AiConfig, AiTelemetry, LlmError, MockBehavior, MockLlm};
use living_world_domain::faction::Diplomacy;
use living_world_protocol::AiMode;
use living_world_storage::{DocRecord, MemoryStorage};
use serde_json::{Value, json};

use super::*;

const START: u64 = 63_189_600;
const ORCS: &str = "redfang_orcs";
/// 위험도가 낮은 세력 (영토 위험 40): 위기가 아니라 게임 주기마다 한 번만 묻는다. 오크는 위험 80 이라 늘 위기다.
const KING: &str = "arden_kingdom";

fn gateway(behavior: MockBehavior) -> AiGateway {
    let config = AiConfig {
        mode: AiMode::Mock,
        ..AiConfig::default()
    };
    AiGateway::new(
        Some(Arc::new(MockLlm::new(behavior))),
        config.clone(),
        AiTelemetry::from_config(&config),
    )
}

fn doc<T: serde::Serialize>(key: &str, value: &T) -> DocRecord {
    DocRecord {
        key: key.to_owned(),
        tag: String::new(),
        doc: serde_json::to_value(value).unwrap(),
    }
}

async fn world(game_time: u64, war: bool) -> MemoryStorage {
    let mut fixed = static_world().unwrap();
    if war {
        for faction in &mut fixed.factions {
            if faction.id.0 == ORCS {
                faction.diplomacy[0].state = Diplomacy::War;
            }
        }
    }
    let storage = MemoryStorage::new();
    let saved = PersistedWorld {
        last_seq: 0,
        state_version: 100,
        game_time,
        time_scale: 6.0,
        clock_running: true,
        saved_at_ms: 0,
        state: json!({}),
        jobs: vec![],
        roamers: vec![],
        factions: fixed.factions.iter().map(|f| doc(&f.id.0, f)).collect(),
        territories: fixed
            .territories
            .iter()
            .map(|t| doc(&t.region.0, t))
            .collect(),
        incidents: vec![],
        characters: vec![],
    };
    storage.commit("dev", &[], &saved).await.unwrap();
    storage
}

async fn claimed(storage: &MemoryStorage) -> Option<Value> {
    storage
        .claim("dev", "engine", 100, 0)
        .await
        .unwrap()
        .map(|command| json!({"kind": command.kind, "payload": command.payload}))
}

fn on(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

#[tokio::test]
async fn only_enabled_factions_are_asked_and_the_default_asks_nobody() {
    let storage = world(START, false).await;
    let gw = gateway(MockBehavior::Valid);
    let mut memory = ChiefMemory::default();
    let none = propose_chiefs(&gw, &storage, &storage, "dev", &[], &mut memory, 0)
        .await
        .unwrap();
    assert_eq!(none, ChiefPass::default());
    assert!(claimed(&storage).await.is_none());
    let pass = propose_chiefs(&gw, &storage, &storage, "dev", &on(&[ORCS]), &mut memory, 0)
        .await
        .unwrap();
    assert_eq!(pass.submitted, 1);
    let command = claimed(&storage).await.unwrap();
    assert_eq!(command["kind"], "proposal");
    assert_eq!(command["payload"]["proposer"], ORCS);
    assert_eq!(command["payload"]["based_on_version"], 100);
}

#[tokio::test]
async fn a_period_is_asked_once_unless_there_is_a_crisis_and_the_floor_is_respected() {
    let storage = world(START, false).await;
    let gw = gateway(MockBehavior::Valid);
    let mut memory = ChiefMemory::default();
    let enabled = on(&[KING]);
    macro_rules! ask {
        ($now:expr) => {
            propose_chiefs(&gw, &storage, &storage, "dev", &enabled, &mut memory, $now)
        };
    }
    assert_eq!(ask!(0).await.unwrap().submitted, 1);
    // 하한(60초) 전에는 묻지도, 폴백으로 세지도 않는다.
    let early = ask!(30_000).await.unwrap();
    assert_eq!((early.submitted, early.fell_back), (0, 0));
    // 하한 뒤에도 같은 게임 주기에는 다시 묻지 않는다.
    assert_eq!(ask!(61_000).await.unwrap().submitted, 0);
    assert_eq!(
        gw.telemetry().status().by_layer[&AiLayer::Chief].fallbacks,
        0
    );
    // 새 게임 주기가 열리면 하한 뒤에 묻는다.
    let later = world(START + PERIOD_SECONDS, false).await;
    let mut again = ChiefMemory::default();
    again
        .periods
        .insert(ORCS.to_owned(), START / PERIOD_SECONDS);
    let pass = propose_chiefs(&gw, &later, &later, "dev", &enabled, &mut again, 122_000)
        .await
        .unwrap();
    assert_eq!(pass.submitted, 1);
}

#[tokio::test]
async fn a_crisis_asks_again_within_the_same_period() {
    let storage = world(START, true).await;
    let gw = gateway(MockBehavior::Valid);
    let mut memory = ChiefMemory::default();
    let enabled = on(&[ORCS]);
    for now_ms in [0, 61_000] {
        let pass = propose_chiefs(
            &gw,
            &storage,
            &storage,
            "dev",
            &enabled,
            &mut memory,
            now_ms,
        )
        .await
        .unwrap();
        assert_eq!(pass.submitted, 1, "전쟁 중에는 주기 안에서도 다시 묻는다");
    }
}

#[tokio::test]
async fn off_or_failing_ai_submits_nothing_so_the_policy_decides_the_tick() {
    let storage = world(START, false).await;
    let enabled = on(&[ORCS]);
    let off = AiGateway::new(None, AiConfig::default(), AiTelemetry::default());
    let pass = propose_chiefs(
        &off,
        &storage,
        &storage,
        "dev",
        &enabled,
        &mut ChiefMemory::default(),
        0,
    )
    .await
    .unwrap();
    assert_eq!(pass, ChiefPass::default());
    for behavior in [MockBehavior::Malformed, MockBehavior::Fail(auth_error())] {
        let gw = gateway(behavior);
        let pass = propose_chiefs(
            &gw,
            &storage,
            &storage,
            "dev",
            &enabled,
            &mut ChiefMemory::default(),
            0,
        )
        .await
        .unwrap();
        assert_eq!((pass.submitted, pass.fell_back), (0, 1));
    }
    assert!(claimed(&storage).await.is_none());
}

fn auth_error() -> LlmError {
    LlmError::Auth("x".into())
}

#[tokio::test]
async fn factions_take_turns_under_the_layer_floor() {
    let storage = world(START, false).await;
    let gw = gateway(MockBehavior::Valid);
    let mut memory = ChiefMemory::default();
    let enabled = on(&[ORCS, "arden_kingdom"]);
    for now_ms in [0, 61_000] {
        propose_chiefs(
            &gw,
            &storage,
            &storage,
            "dev",
            &enabled,
            &mut memory,
            now_ms,
        )
        .await
        .unwrap();
    }
    let first = claimed(&storage).await.unwrap();
    let second = claimed(&storage).await.unwrap();
    assert_eq!(first["payload"]["proposer"], ORCS);
    assert_eq!(second["payload"]["proposer"], "arden_kingdom");
}
