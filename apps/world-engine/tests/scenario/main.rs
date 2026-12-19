//! 시나리오 시험: 고정 시드 + 가짜 시계로 한 판을 끝까지 재현한다.
//! 부대 0명 솔로로 시작 → 이동 → 조우 → 입력 없는 자동 전투 → 다음 조우에서 스킬·테이밍 → 편입 →
//! 부대 유닛이 함께 싸우는 세 번째 전투. 같은 시드로 다시 돌리면 이벤트 열·프레임 열이 같아야 한다.
#![allow(clippy::unwrap_used)]

mod growth;
mod job;
mod job_paths;
mod phase2;
mod play;
mod training_window;

use std::sync::Arc;

use axum::http::StatusCode;
use living_world_domain::time::Position;
use living_world_storage::{BattleRecordStore, MemoryBattleRecords};
use serde_json::{Value, json};
use tokio::runtime::Builder;

use play::{BATTLE_REAL_MS, Play};

const SEED: u64 = 7;

/// 한 판을 끝까지 돌리고 (이벤트 열, 프레임 열, 마지막 스냅샷 요약) 을 돌려준다.
async fn play(seed: u64) -> (Vec<Value>, Vec<Value>, Value) {
    let mut play = Play::new(seed).await;
    let start = play.snapshot().await;
    assert_eq!(start["army"]["units"], json!([]), "솔로로 시작한다");

    // 첫 조우: 입력 없이 자동으로 끝난다. 월드 시계는 전투 중에도 멈추지 않는다 (D-188).
    play.walk_into_battle().await;
    let during = play.snapshot().await["clock"]["game_time_seconds"].clone();
    // 전투 한 판 분량(30초)의 실제 시간이 지나면 월드 시계도 그만큼 흐른다.
    play.time.advance_ms(BATTLE_REAL_MS);
    play.finish_battle().await;
    let after = play.snapshot().await;
    assert!(
        after["clock"]["game_time_seconds"].as_u64() > during.as_u64(),
        "전투 중에도 게임 시각이 흐른다"
    );
    assert_eq!(
        play.last("battle_ended")["payload"]["result"]["type"],
        "victory"
    );
    assert!(
        after["character"]["exp"].as_u64() > start["character"]["exp"].as_u64(),
        "{} / {}",
        play.last("battle_ended"),
        after["character"]
    );
    assert!(after["encounter"].is_null());

    // 둘째 조우: 스킬 → 다가가기 → 테이밍. 빈 부대에 자동 편입된다.
    play.walk_into_battle().await;
    play.fight_and_tame().await;
    let ended = play.last("battle_ended");
    let tries = play
        .frame_log
        .iter()
        .flat_map(|f| f["events"].as_array().cloned().unwrap_or_default())
        .filter(|e| e["type"] == "tame_attempted")
        .count();
    assert_eq!(
        ended["payload"]["tamed"].as_array().map(Vec::len),
        Some(1),
        "{ended} tries={tries}"
    );
    assert_eq!(play.count("unit_enlisted"), 1);
    let tamed = play.snapshot().await;
    assert_eq!(tamed["army"]["units"].as_array().unwrap().len(), 1);
    let friend = tamed["army"]["units"][0]["id"].clone();

    // 셋째 조우: 부대 유닛이 함께 싸운다.
    play.walk_into_battle().await;
    let units = play.last("battle_started")["payload"]["units"].clone();
    let allied: Vec<&Value> = units
        .as_array()
        .unwrap()
        .iter()
        .filter(|u| u["side"] == "allied")
        .collect();
    assert_eq!(allied.len(), 2, "플레이어 + 부대 유닛");
    assert!(allied.iter().any(|u| u["id"] == friend));
    play.finish_battle().await;
    let record = play.last("battle_ended")["payload"]["unit_records"].clone();
    assert!(record.as_array().unwrap().iter().any(|r| r["id"] == friend));

    let end = play.snapshot().await;
    let summary = json!({
        "character": end["character"], "army": end["army"], "pending": end["pending_tamed"],
        "state_version": end["state_version"], "seq": end["seq"], "clock": end["clock"]["game_time_seconds"],
    });
    (play.event_log, play.frame_log, summary)
}

/// 한 판을 자기 런타임(가짜 시간)에서 돌린다. 런타임마다 시계 눈금의 기준이 같아 반올림이 어긋나지 않는다.
fn replay(seed: u64) -> (Vec<Value>, Vec<Value>, Value) {
    Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(play(seed))
}

#[test]
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
fn the_whole_game_replays_identically_from_the_same_seed() {
    let first = replay(SEED);
    let second = replay(SEED);
    assert!(
        first.0.len() > 10 && first.1.len() > 50,
        "{} {}",
        first.0.len(),
        first.1.len()
    );
    assert_eq!(first.0, second.0, "이벤트 열");
    // AI 가 꺼진 무인 진행: 모든 이벤트의 연출 서술은 서버 템플릿이다 (AI 장애 폴백과 같은 모양, SRV-71).
    assert!(
        first
            .0
            .iter()
            .all(|event| event["staging"]["source"] == "template"
                && event["staging"]["text"] == event["text"]),
        "AI 가 꺼져 있으면 연출 서술은 템플릿이다"
    );
    if let Some(at) = first.1.iter().zip(&second.1).position(|(a, b)| a != b) {
        panic!(
            "프레임 {at} 부터 다르다 ({} / {}): {} <> {}",
            first.1.len(),
            second.1.len(),
            first.1[at],
            second.1[at]
        );
    }
    assert_eq!(first.1, second.1, "프레임 열");
    assert_eq!(first.2, second.2, "마지막 상태");
}

/// 던전 입구에 서서 입장 → 첫 전투 방을 엔진의 실제 전투로 치른다.
async fn dungeon_room(seed: u64) -> (Vec<Value>, Value) {
    let mut play = Play::with(seed, |state| {
        let hidden = state.catalog.hidden_locations[0].clone();
        state.character.discovered_places.push(hidden.id.clone());
        state.character.position = Position::AtPoint {
            point: hidden.point,
        };
    })
    .await;
    let start = play.snapshot().await;
    let dungeon = start["dungeon_entrances"][0]["dungeon_id"].clone();
    let (status, reply) = play
        .act(json!({"action_id": "enter_dungeon", "target_id": dungeon}))
        .await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    for _ in 0..50 {
        play.pass().await;
        if play.count("battle_started") > 0 {
            break;
        }
    }
    assert_eq!(play.count("battle_started"), 1, "{:?}", play.event_log);
    let encounter = play.last("encounter_started")["payload"].clone();
    assert_eq!(encounter["source"], "dungeon");
    assert_eq!(encounter["dungeon_room"], "room_1");
    assert_eq!(
        play.last("battle_started")["payload"]["setting"]["terrain"],
        "dungeon"
    );
    play.time.advance_ms(BATTLE_REAL_MS);
    play.finish_battle().await;
    assert_eq!(
        play.last("battle_ended")["payload"]["result"]["type"],
        "victory"
    );
    assert_eq!(
        play.last("dungeon_room_resolved")["payload"],
        json!({"room": "room_1", "result": "won"})
    );
    let after = play.snapshot().await;
    assert_eq!(after["dungeon"]["cleared_rooms"], json!(["room_1"]));
    assert_eq!(
        after["dungeon"]["next_choices"].as_array().unwrap().len(),
        2
    );
    assert!(after["encounter"].is_null() && after["battle"].is_null());
    (play.event_log, after["dungeon"].clone())
}

#[test]
fn a_dungeon_combat_room_runs_through_the_engine_and_replays_identically() {
    let run = |seed| {
        Builder::new_current_thread()
            .enable_all()
            .start_paused(true)
            .build()
            .unwrap()
            .block_on(dungeon_room(seed))
    };
    assert_eq!(run(SEED), run(SEED));
}

/// 조우가 시작한 전투의 기록이, 월드를 만든 뒤에 바꿔 끼운 저장소에 쌓인다 (server#380).
#[tokio::test(start_paused = true)]
async fn encounter_battle_record_goes_to_the_swapped_store() {
    let records = Arc::new(MemoryBattleRecords::new());
    let mut play = Play::recording(SEED, records.clone()).await;
    play.walk_into_battle().await;
    play.time.advance_ms(BATTLE_REAL_MS);
    play.finish_battle().await;
    let ended = play.last("battle_ended");
    assert_eq!(ended["payload"]["replay_available"], true);
    let battle_id = ended["payload"]["battle_id"].as_u64().unwrap();
    let saved = records.battle_record("dev", battle_id).await.unwrap();
    assert!(
        saved.is_some(),
        "저장소에 전투 {battle_id} 기록이 있어야 한다"
    );
}
