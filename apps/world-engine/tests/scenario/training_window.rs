//! 수련 창 경계 시나리오 (SRV-457, design/35 D-153 A): 정문 훈련장에서 레벨 구간(1~20) 끝에 선 캐릭터가 허수아비를 쳐
//! 숨은 점수를 얻고, 전투에서 21 레벨이 되면 창이 레벨 구간으로 닫힌다 (`training_window_closed` 한 번).
//! 닫힌 뒤에는 같은 자리에서 아무리 쳐도 숨은 점수가 오르지 않고(보이는 수련 막대는 계속 찬다), 저장했다 되살려도 같다.
//! 엔진 단위 시험(`usecase/tests/stage.rs`·`hidden.rs`)이 맡던 경계를 실제 HTTP·전투·저장 경로로 한 번 더 닫는다.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use axum::http::StatusCode;
use living_world_domain::character::exp_for_level;
use living_world_domain::ids::LocationId;
use living_world_domain::time::Position;
use living_world_storage::{MemoryStorage, WorldStorage};
use serde_json::{Value, json};
use tokio::runtime::Builder;
use world_engine::world::WorldState;

use super::play::{BATTLE_REAL_MS, Play};

const SEED: u64 = 21;
/// 구간의 마지막 레벨 (`training_stages.json` 의 `level_max`).
const BAND_END: u32 = 20;
/// 숨은 점수 1점에 드는 근접 타격 수 (`hits_per_point`).
const HITS_PER_POINT: u32 = 25;
/// 허수아비 사이 실제 간격 (60 배속에서 최소 간격 0.5초 + 여유).
const STRIKE_GAP_MS: u64 = 600;
const GATE: (f64, f64) = (30.0, 70.0);
const WALK_STEPS: usize = 4000;
const TRIP_LIMIT: usize = 6;

/// 구간 끝 레벨, 다음 레벨까지 경험치 1 남은 캐릭터가 정문에 서 있다.
fn prepare(state: &mut WorldState) {
    state.character.level = BAND_END;
    state.character.exp = exp_for_level(BAND_END + 1) - 1;
    state.character.position = Position::AtNode {
        location: LocationId::new("gate"),
    };
}

async fn strike(play: &mut Play, times: u32) {
    for _ in 0..times {
        play.time.advance_ms(STRIKE_GAP_MS);
        let (status, reply) = play.act(json!({"action_id": "train_dummy"})).await;
        assert_eq!(status, StatusCode::OK, "{reply}");
    }
    play.drain_events();
}

async fn window(play: &Play) -> Value {
    play.snapshot().await["character"]["training_window"].clone()
}

/// 저장을 비우고 되살린 뒤 저장본에서 정문 단계의 숨은 점수를 읽는다.
async fn hidden_points(play: Play, storage: &Arc<dyn WorldStorage>) -> (Play, u64) {
    let play = play.restart(SEED, storage).await;
    let saved = storage.load("dev").await.unwrap().unwrap();
    let points = saved.characters[0].doc["character"]["hidden"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["stage"] == "kingdom"))
        .map_or(0, |row| row["points"].as_u64().unwrap());
    (play, points)
}

/// 정문으로 걸어 돌아간다. 길에서 조우가 나면 자동 전투를 끝내고 다시 걷는다.
async fn walk_back_to_gate(play: &mut Play) {
    for _ in 0..TRIP_LIMIT {
        let body = json!({"action_id": "move_to_point", "target": {"x": GATE.0, "y": GATE.1}, "continue_after_battle": false});
        let (status, reply) = play.act(body).await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        for _ in 0..WALK_STEPS {
            play.pass().await;
            if play.snapshot().await["movement"].is_null() {
                break;
            }
        }
        if play.snapshot().await["encounter"].is_null() {
            return;
        }
        let nth = play.count("battle_started") + 1;
        for _ in 0..80 {
            play.pass().await;
            if play.count("battle_started") >= nth {
                break;
            }
        }
        play.time.advance_ms(BATTLE_REAL_MS);
        play.finish_battle().await;
    }
    panic!("정문에 닿지 못했다");
}

async fn run(seed: u64) -> (Vec<Value>, Value) {
    let storage: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    let mut play = Play::persisted(seed, Arc::clone(&storage), prepare).await;

    // 1. 구간 안(20 레벨) 정문: 창이 열려 있고, 25타가 숨은 1점이다.
    let open = window(&play).await;
    assert_eq!(open["open"], true, "{open}");
    assert_eq!(open["level_range"], json!({"min": 1, "max": BAND_END}));
    assert_eq!(open["hidden_tier"], 0);
    strike(&mut play, HITS_PER_POINT).await;
    let (restarted, before) = hidden_points(play, &storage).await;
    play = restarted;
    assert_eq!(before, 1, "구간 안 25타는 숨은 1점");
    assert_eq!(window(&play).await["hidden_tier"], 1);

    // 2. 전투에서 이겨 21 레벨이 되면 창이 레벨 구간으로 닫혔다고 한 번 알린다.
    play.drain_events();
    play.event_log.clear();
    play.walk_into_battle().await;
    play.time.advance_ms(BATTLE_REAL_MS);
    play.finish_battle().await;
    assert_eq!(
        play.last("battle_ended")["payload"]["result"]["type"],
        "victory"
    );
    assert_eq!(play.snapshot().await["character"]["level"], BAND_END + 1);
    assert_eq!(play.count("training_window_closed"), 1);
    assert_eq!(
        play.last("training_window_closed")["payload"],
        json!({"stage_id": "kingdom", "reason": "level"})
    );

    // 3. 정문으로 돌아와도 창은 닫혀 있고, 아무리 쳐도 숨은 점수는 그대로다 (보이는 수련 막대는 찬다).
    walk_back_to_gate(&mut play).await;
    let shut = window(&play).await;
    assert_eq!(shut["open"], false, "{shut}");
    assert_eq!(shut["hidden_tier"], 1, "이미 얻은 점수는 남는다");
    strike(&mut play, 2 * HITS_PER_POINT).await;
    let (play, after) = hidden_points(play, &storage).await;
    assert_eq!(after, before, "닫힌 뒤 타격은 숨은 점수를 올리지 않는다");
    let summary = json!({"hidden_points": after, "window": window(&play).await});
    (play.event_log, summary)
}

fn replay(seed: u64) -> (Vec<Value>, Value) {
    Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(run(seed))
}

#[test]
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
fn the_window_closes_at_the_level_band_and_no_hidden_point_comes_after_and_replays_identically() {
    let first = replay(SEED);
    let second = replay(SEED);
    assert_eq!(first, second, "같은 시드는 같은 이벤트 열·최종 상태");
}
