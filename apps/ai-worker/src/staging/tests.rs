use std::sync::Arc;

use living_world_ai_client::{AiConfig, AiGateway, AiTelemetry, LlmError, MockBehavior, MockLlm};
use living_world_domain::world::static_world;
use living_world_protocol::{AiMode, EventBody, StateVersion, WorldEvent};
use living_world_storage::{CharacterEvent, MemoryStorage, PersistedWorld};
use serde_json::json;

use super::*;
use crate::dialogue::DialogueMemory;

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

/// 시험 월드의 기본 캐릭터 (이야기 흐름의 주인).
const CHARACTER: u64 = 1;

/// 시험 월드의 이야기 흐름.
fn story() -> Story<'static> {
    Story {
        world_id: "dev",
        character: CHARACTER,
    }
}

/// 이벤트들을 기본 캐릭터의 기록으로 묶는다.
fn own(events: &[WorldEvent]) -> Vec<CharacterEvent> {
    events
        .iter()
        .map(|event| CharacterEvent {
            character_id: CHARACTER,
            event: event.clone(),
        })
        .collect()
}

fn event(seq: u64, text: &str, body: EventBody) -> WorldEvent {
    WorldEvent {
        seq: EventSeq(seq),
        state_version: StateVersion(seq),
        text: text.to_owned(),
        staging: None,
        body,
    }
}

fn started(seq: u64) -> WorldEvent {
    event(
        seq,
        "붉은엄니 부족이 3일째 국경에 모여 있다.",
        serde_json::from_value(json!({
            "kind": "world_event_started",
            "payload": {
                "event": {
                    "id": "evt_1", "template": "orc_dispute", "state": "active",
                    "region_id": "gray_borderlands", "factions": [], "title": "국경 분쟁",
                    "deadline_game_seconds": 0, "progress": 0.0, "my_contribution": null
                }
            }
        }))
        .unwrap(),
    )
}

fn plain(seq: u64) -> WorldEvent {
    event(
        seq,
        "이동을 마쳤다.",
        EventBody::MoveCompleted {
            location: None,
            point: None,
        },
    )
}

async fn stored(events: &[WorldEvent]) -> MemoryStorage {
    let storage = MemoryStorage::new();
    let last = events.last().map_or(0, |event| event.seq.0);
    let world = PersistedWorld {
        last_seq: last,
        state_version: last,
        game_time: 0,
        time_scale: 6.0,
        clock_running: true,
        saved_at_ms: 0,
        state: json!({}),
        jobs: vec![],
        roamers: vec![],
        factions: vec![],
        territories: vec![],
        incidents: vec![],
        characters: vec![],
    };
    storage.commit("dev", &own(events), &world).await.unwrap();
    storage
}

#[test]
fn only_major_event_kinds_are_staged() {
    assert_eq!(
        staged_kind(&started(1)).as_deref(),
        Some("world_event_started")
    );
    assert_eq!(staged_kind(&plain(2)), None);
}

#[tokio::test]
async fn a_new_event_is_staged_once_and_the_cursor_moves_past_it() {
    let events = [plain(1), started(2), plain(3)];
    let storage = stored(&events).await;
    let gw = gateway(MockBehavior::Valid);
    let pass = stage_new_events(
        &gw,
        &storage,
        &storage,
        story(),
        EventSeq(0),
        &mut DialogueMemory::default(),
        0,
    )
    .await
    .unwrap();
    assert_eq!(
        pass,
        StagingPass {
            cursor: EventSeq(3),
            submitted: 1,
            fell_back: 0
        }
    );
    let command = storage
        .claim("dev", "engine", 100, 0)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(command.kind, "staging");
    assert_eq!(command.payload["event_seq"], 2);
    assert!(
        command.payload["text"]
            .as_str()
            .unwrap()
            .starts_with("붉은엄니 부족이 3일째")
    );
    // 같은 이벤트를 다시 훑어도 같은 키라 한 번만 들어간다.
    let again = stage_new_events(
        &gw,
        &storage,
        &storage,
        story(),
        EventSeq(0),
        &mut DialogueMemory::default(),
        0,
    )
    .await
    .unwrap();
    assert_eq!(again.submitted, 1);
    assert!(
        storage
            .claim("dev", "engine", 100, 0)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn off_or_failing_ai_submits_nothing_and_leaves_the_template() {
    let events = [started(1), started(2)];
    let storage = stored(&events).await;
    let off = AiGateway::new(None, AiConfig::default(), AiTelemetry::default());
    let pass = stage_new_events(
        &off,
        &storage,
        &storage,
        story(),
        EventSeq(0),
        &mut DialogueMemory::default(),
        0,
    )
    .await
    .unwrap();
    assert_eq!((pass.submitted, pass.fell_back), (0, 0));
    for behavior in [MockBehavior::Violating, MockBehavior::Malformed] {
        let gw = gateway(behavior);
        let pass = stage_new_events(
            &gw,
            &storage,
            &storage,
            story(),
            EventSeq(0),
            &mut DialogueMemory::default(),
            0,
        )
        .await
        .unwrap();
        assert_eq!((pass.submitted, pass.fell_back), (0, 2));
    }
    assert!(
        storage
            .claim("dev", "engine", 100, 0)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn one_pass_calls_the_ai_a_bounded_number_of_times() {
    let events: Vec<_> = (1..=12).map(started).collect();
    let storage = stored(&events).await;
    let gw = gateway(MockBehavior::Valid);
    let first = stage_new_events(
        &gw,
        &storage,
        &storage,
        story(),
        EventSeq(0),
        &mut DialogueMemory::default(),
        0,
    )
    .await
    .unwrap();
    assert_eq!((first.submitted, first.cursor), (MAX_PER_PASS, EventSeq(5)));
    let second = stage_new_events(
        &gw,
        &storage,
        &storage,
        story(),
        first.cursor,
        &mut DialogueMemory::default(),
        0,
    )
    .await
    .unwrap();
    assert_eq!(
        (second.submitted, second.cursor),
        (MAX_PER_PASS, EventSeq(10))
    );
}

fn npc_line(seq: u64, dialogue: &str, npc: &str) -> WorldEvent {
    event(
        seq,
        "경비 대장 브란: 성문은 내가 지킨다.",
        serde_json::from_value(json!({
            "kind": "dialogue_line",
            "payload": {
                "dialogue_id": dialogue, "npc_id": npc,
                "line": { "text": "성문은 내가 지킨다.", "source": "template" },
                "choices": []
            }
        }))
        .unwrap(),
    )
}

fn key_npcs() -> DialogueMemory {
    DialogueMemory::new(static_world().unwrap().npcs)
}

#[tokio::test]
async fn a_key_npc_line_is_restaged_with_the_dialogue_prompt_and_unknown_npcs_are_skipped() {
    let events = [
        npc_line(1, "dlg_1", "gate_captain"),
        npc_line(2, "dlg_2", "villager"),
    ];
    let storage = stored(&events).await;
    let gw = gateway(MockBehavior::Valid);
    let pass = stage_new_events(
        &gw,
        &storage,
        &storage,
        story(),
        EventSeq(0),
        &mut key_npcs(),
        0,
    )
    .await
    .unwrap();
    assert_eq!(
        (pass.submitted, pass.cursor),
        (2, EventSeq(2)),
        "대사 1건 + 의뢰 힌트 1건"
    );
    let command = storage
        .claim("dev", "engine", 100, 0)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(command.kind, "staging");
    assert_eq!(command.payload["event_seq"], 1);
    assert!(
        command.payload["text"]
            .as_str()
            .unwrap()
            .starts_with("성문은 내가 지킨다.")
    );
}

#[tokio::test]
async fn a_failing_or_inventing_ai_leaves_the_template_line() {
    let events = [npc_line(1, "dlg_1", "gate_captain")];
    let storage = stored(&events).await;
    for behavior in [MockBehavior::Violating, MockBehavior::Malformed] {
        let gw = gateway(behavior);
        let pass = stage_new_events(
            &gw,
            &storage,
            &storage,
            story(),
            EventSeq(0),
            &mut key_npcs(),
            0,
        )
        .await
        .unwrap();
        assert_eq!(pass.submitted, 0);
    }
    assert!(
        storage
            .claim("dev", "engine", 100, 0)
            .await
            .unwrap()
            .is_none()
    );
}

async fn kinds(storage: &MemoryStorage) -> Vec<(String, serde_json::Value)> {
    let mut found = Vec::new();
    while let Some(command) = storage.claim("dev", "engine", 100, 0).await.unwrap() {
        found.push((command.kind.clone(), command.payload.clone()));
        storage
            .complete(command.id, "engine", false, json!({}), 0)
            .await
            .unwrap();
    }
    found
}

#[tokio::test]
async fn a_new_talk_with_a_quest_giver_also_asks_the_ai_for_a_quest_hint() {
    // 같은 대화의 두 번째 줄은 새 대화가 아니라서 힌트를 다시 묻지 않는다.
    let events = [
        npc_line(1, "dlg_1", "gate_innkeeper"),
        npc_line(2, "dlg_1", "gate_innkeeper"),
    ];
    let storage = stored(&events).await;
    let gw = gateway(MockBehavior::Valid);
    let pass = stage_new_events(
        &gw,
        &storage,
        &storage,
        story(),
        EventSeq(0),
        &mut key_npcs(),
        0,
    )
    .await
    .unwrap();
    assert_eq!(pass.submitted, 3, "대사 2줄 + 의뢰 힌트 1건");
    let found = kinds(&storage).await;
    let offers: Vec<_> = found
        .iter()
        .filter(|(kind, _)| kind == "quest_offer")
        .collect();
    assert_eq!(offers.len(), 1);
    assert_eq!(offers[0].1["npc_id"], "gate_innkeeper");
    // 모의 AI 는 요청 내용(프롬프트 포함)으로 후보를 결정적으로 고른다: 어느 쪽이든 주점 주인이 맡길 수 있는 템플릿이다.
    let picked = offers[0].1["template_id"].as_str().unwrap();
    assert!(["errand_post", "farm_errand"].contains(&picked), "{picked}");
    assert!(offers[0].1.get("reward_gold").is_none() && offers[0].1.get("reward").is_none());
}

#[tokio::test]
async fn npcs_without_templates_and_failing_ai_submit_no_quest_hint() {
    let storage = stored(&[npc_line(1, "dlg_1", "redfang_scout_chief")]).await;
    let gw = gateway(MockBehavior::Valid);
    stage_new_events(
        &gw,
        &storage,
        &storage,
        story(),
        EventSeq(0),
        &mut key_npcs(),
        0,
    )
    .await
    .unwrap();
    assert!(
        kinds(&storage)
            .await
            .iter()
            .all(|(kind, _)| kind != "quest_offer")
    );
    let storage = stored(&[npc_line(1, "dlg_1", "gate_innkeeper")]).await;
    for behavior in [MockBehavior::Violating, MockBehavior::Malformed] {
        let gw = gateway(behavior);
        stage_new_events(
            &gw,
            &storage,
            &storage,
            story(),
            EventSeq(0),
            &mut key_npcs(),
            0,
        )
        .await
        .unwrap();
    }
    assert!(kinds(&storage).await.is_empty());
}

fn counted_gateway() -> (AiGateway, MockLlm) {
    let config = AiConfig {
        mode: AiMode::Mock,
        ..AiConfig::default()
    };
    let llm = MockLlm::new(MockBehavior::Valid);
    let gateway = AiGateway::new(
        Some(Arc::new(llm.clone())),
        config.clone(),
        AiTelemetry::from_config(&config),
    );
    (gateway, llm)
}

#[tokio::test]
async fn lines_of_one_dialogue_share_one_call_and_lines_past_the_cap_stay_template() {
    // 한 대화의 6줄: 한 번의 호출로 앞 4줄만 다시 말하고, 나머지 2줄은 템플릿 대사로 둔다 (SRV-348).
    let events: Vec<WorldEvent> = (1..=6)
        .map(|seq| npc_line(seq, "dlg_1", "redfang_scout_chief"))
        .collect();
    let storage = stored(&events).await;
    let (gw, llm) = counted_gateway();
    let mut memory = key_npcs();
    let pass = stage_new_events(
        &gw,
        &storage,
        &storage,
        story(),
        EventSeq(0),
        &mut memory,
        0,
    )
    .await
    .unwrap();
    assert_eq!((pass.submitted, pass.cursor), (4, EventSeq(6)));
    assert_eq!(llm.calls(), 1);
    let seqs: Vec<u64> = kinds(&storage)
        .await
        .iter()
        .map(|(_, payload)| payload["event_seq"].as_u64().unwrap())
        .collect();
    assert_eq!(seqs, vec![1, 2, 3, 4]);
    // 같은 대화의 나중 줄도 상한이 찼으면 부르지 않는다.
    let later = stored(&[npc_line(7, "dlg_1", "redfang_scout_chief")]).await;
    let pass = stage_new_events(&gw, &later, &later, story(), EventSeq(0), &mut memory, 0)
        .await
        .unwrap();
    assert_eq!(pass.submitted, 0);
    assert_eq!(llm.calls(), 1);
}

#[tokio::test]
async fn different_dialogues_are_separate_calls() {
    let events = [
        npc_line(1, "dlg_1", "redfang_scout_chief"),
        npc_line(2, "dlg_1", "redfang_scout_chief"),
        npc_line(3, "dlg_2", "redfang_scout_chief"),
    ];
    let storage = stored(&events).await;
    let (gw, llm) = counted_gateway();
    let pass = stage_new_events(
        &gw,
        &storage,
        &storage,
        story(),
        EventSeq(0),
        &mut key_npcs(),
        0,
    )
    .await
    .unwrap();
    assert_eq!(llm.calls(), 2);
    assert_eq!(pass.submitted, 3);
}

#[tokio::test]
async fn an_errored_or_disabled_ai_leaves_every_template_line_untouched() {
    let events = [npc_line(1, "dlg_1", "gate_captain")];
    let storage = stored(&events).await;
    let off = AiConfig {
        mode: AiMode::Off,
        ..AiConfig::default()
    };
    let disabled = AiGateway::new(None, off.clone(), AiTelemetry::from_config(&off));
    for gw in [
        gateway(MockBehavior::Fail(LlmError::Auth("x".into()))),
        disabled,
    ] {
        let pass = stage_new_events(
            &gw,
            &storage,
            &storage,
            story(),
            EventSeq(0),
            &mut key_npcs(),
            0,
        )
        .await
        .unwrap();
        assert_eq!(pass.submitted, 0);
    }
    assert!(
        storage
            .claim("dev", "engine", 100, 0)
            .await
            .unwrap()
            .is_none()
    );
}
