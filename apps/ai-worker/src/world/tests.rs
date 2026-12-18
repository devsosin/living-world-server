use std::sync::Arc;

use living_world_ai_client::{AiConfig, AiTelemetry, LlmError, MockBehavior, MockLlm};
use living_world_domain::event::SPAWNABLE_TEMPLATES;
use living_world_protocol::AiMode;
use living_world_storage::{MemoryStorage, PersistedWorld};
use serde_json::{Value, json};

use super::*;

const START: u64 = 63_189_600;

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

async fn world(game_time: u64) -> MemoryStorage {
    let fixed = static_world().unwrap();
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

#[tokio::test]
async fn a_new_game_day_asks_once_and_submits_a_world_proposal() {
    let storage = world(START).await;
    let gw = gateway(MockBehavior::Valid);
    let mut memory = WorldMemory::default();
    let first = propose_world(&gw, &storage, &storage, "dev", &mut memory, 0)
        .await
        .unwrap();
    assert_eq!(first.submitted, 1);
    let command = claimed(&storage).await.unwrap();
    assert_eq!(command["kind"], "proposal");
    assert_eq!(command["payload"]["layer"], "world");
    assert_eq!(command["payload"]["proposer"], "world");
    // 같은 날은 하한(300초) 뒤에도 다시 묻지 않는다.
    let again = propose_world(&gw, &storage, &storage, "dev", &mut memory, 301_000)
        .await
        .unwrap();
    assert_eq!(again, WorldPass::default());
    // 하루가 지나면 하한 뒤에 다시 묻는다.
    let next = world(START + DAY_SECONDS).await;
    let pass = propose_world(&gw, &next, &next, "dev", &mut memory, 602_000)
        .await
        .unwrap();
    assert_eq!(pass.submitted, 1);
}

#[tokio::test]
async fn the_brief_offers_only_templates_and_regions_the_rules_allow() {
    let fixed = static_world().unwrap();
    let ctx = SpawnContext {
        now: GameTime(START),
        regions: &fixed.map.regions,
        territories: &fixed.territories,
        factions: &fixed.factions,
        events: &[],
    };
    let brief = world_brief(&ctx);
    assert!(!brief.options.is_empty());
    for option in &brief.options {
        assert!(SPAWNABLE_TEMPLATES.contains(&option.template.as_str()));
        assert!(!option.regions.is_empty());
    }
    // 저레벨 시작 지역(위험 1)에는 적대 사건 선택지가 없다.
    let hostile = brief
        .options
        .iter()
        .find(|option| option.template == "monster_surge");
    assert!(hostile.is_none_or(|option| !option.regions.contains(&"arden_kingdom".to_owned())));
}

#[tokio::test]
async fn off_or_failing_ai_submits_nothing_and_rules_keep_starting_events() {
    let storage = world(START).await;
    let off = AiGateway::new(None, AiConfig::default(), AiTelemetry::default());
    let pass = propose_world(
        &off,
        &storage,
        &storage,
        "dev",
        &mut WorldMemory::default(),
        0,
    )
    .await
    .unwrap();
    assert_eq!(pass, WorldPass::default());
    for behavior in [
        MockBehavior::Malformed,
        MockBehavior::Fail(LlmError::Auth("x".into())),
    ] {
        let gw = gateway(behavior);
        let pass = propose_world(
            &gw,
            &storage,
            &storage,
            "dev",
            &mut WorldMemory::default(),
            0,
        )
        .await
        .unwrap();
        assert_eq!((pass.submitted, pass.fell_back), (0, 1));
    }
    assert!(claimed(&storage).await.is_none());
}
