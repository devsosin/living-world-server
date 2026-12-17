//! 포획 몬스터 성장 시나리오 (SRV-110, design/26): 부대의 늑대가 전투에서 이겨 레벨 업하고 고유 스킬을 얻는다 →
//! 급식(하루 한 번) → 일일 정산(식량·유대감) → 저장했다 되살려도 같은 상태. 같은 시드는 같은 이벤트 열을 낸다.
//!
//! 이 시나리오가 다루지 않는 가장자리(플레이어 레벨 상한 소멸·다중 레벨 업·쓰러진 몬스터 무지급·같은 전투 ID 중복 정산·
//! 식량 부족 거절)는 `usecase/tests/monsters.rs`·`feed.rs` 단위 시험이 닫는다.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use axum::http::StatusCode;
use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::character::exp_for_level;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::unit::{Unit, UnitGrowth, UnitKind, UnitStatus};
use living_world_storage::{MemoryStorage, WorldStorage};
use serde_json::{Value, json};
use tokio::runtime::Builder;
use world_engine::world::WorldState;

use super::play::Play;

const WOLF: u64 = 900;
const FOOD: u32 = 20;
/// 게임 하루가 넘는 실제 시간 (60 배속, 25 게임 시간).
const OVER_A_DAY_MS: u64 = 1_500_000;

/// 레벨 2 에서 레벨 3(고유 스킬 해금) 직전까지 경험치를 모은 부대의 늑대 한 마리.
fn prepare(state: &mut WorldState) {
    let species = state
        .catalog
        .species(&MonsterSpeciesId::new("wolf"))
        .cloned()
        .unwrap();
    state.character.food = FOOD;
    state
        .army
        .try_add(Unit {
            id: EntityId(WOLF),
            name: "늑대".into(),
            kind: UnitKind::CapturedMonster {
                species: species.id.clone(),
            },
            // 방어를 높여 전투에서 쓰러지지 않게 한다 (쓰러지면 경험치가 없다, 레벨 업 때 종 성장표로 다시 계산된다).
            stats: Attributes {
                defense: 60,
                ..species.stats
            },
            hp: species.stats.max_hp,
            status: UnitStatus::Ready,
            growth: UnitGrowth {
                level: Some(2),
                xp: Some(exp_for_level(3) - 1),
                ..UnitGrowth::fresh()
            },
            upkeep: Default::default(),
            sheet: Default::default(),
        })
        .unwrap();
    state.last_entity = state.last_entity.max(WOLF);
}

fn wolf(snapshot: &Value) -> Value {
    snapshot["army"]["units"]
        .as_array()
        .unwrap()
        .iter()
        .find(|unit| unit["id"] == WOLF)
        .cloned()
        .unwrap()
}

/// 이벤트 열에서 종류 순서만 뽑는다 (`kinds` 에 든 것만).
fn order(play: &Play, kinds: &[&str]) -> Vec<String> {
    play.event_log
        .iter()
        .filter_map(|e| e["kind"].as_str())
        .filter(|kind| kinds.contains(kind))
        .map(str::to_owned)
        .collect()
}

fn feed(id: u64) -> Value {
    json!({"action_id": "feed_unit", "target_id": id.to_string()})
}

/// 한 판을 돌리고 (이벤트 열, 마지막 상태 요약) 을 돌려준다.
async fn run(seed: u64) -> (Vec<Value>, Value) {
    let storage: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    let mut play = Play::persisted(seed, Arc::clone(&storage), prepare).await;
    let start = play.snapshot().await;
    let before = wolf(&start);
    assert_eq!(
        (before["level"].clone(), before["bond"].clone()),
        (json!(2), json!(20))
    );
    assert!(before.get("skills").is_none(), "레벨 2 는 고유 스킬이 없다");

    // 1. 전투에서 이긴다 → 경험치 → 레벨 업 → 스킬 해금 → 유대감 (이 순서, 전투 한 번에 한 번).
    play.walk_into_battle().await;
    play.finish_battle().await;
    assert_eq!(
        play.last("battle_ended")["payload"]["result"]["type"],
        "victory"
    );
    assert_eq!(
        order(
            &play,
            &[
                "unit_xp_gained",
                "unit_level_up",
                "unit_skill_unlocked",
                "bond_changed"
            ]
        ),
        [
            "unit_xp_gained",
            "unit_level_up",
            "unit_skill_unlocked",
            "bond_changed"
        ]
    );
    let up = play.last("unit_level_up")["payload"].clone();
    assert_eq!((up["from"].clone(), up["to"].clone()), (json!(2), json!(3)));
    assert_eq!(up["new_skills"], json!(["pack_hunt"]));
    let grown = wolf(&play.snapshot().await);
    assert_eq!(grown["level"], 3);
    assert_eq!(grown["skills"], json!(["pack_hunt"]));
    assert!(grown["stats"]["max_hp"].as_u64() > before["stats"]["max_hp"].as_u64());
    assert!(grown["bond"].as_u64() > before["bond"].as_u64());

    // 2. 급식은 하루 한 번: 먹이면 식량 1·유대감 +3, 같은 날 또 먹이면 거절, 같은 요청은 첫 응답 그대로.
    let food = |snapshot: &Value| snapshot["character"]["food"].as_u64().unwrap();
    let fed_from = play.snapshot().await;
    let (status, first) = play.act(feed(WOLF)).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let fed = play.snapshot().await;
    assert_eq!(food(&fed), food(&fed_from) - 1);
    assert_eq!(
        wolf(&fed)["bond"].as_u64().unwrap(),
        grown["bond"].as_u64().unwrap() + 3
    );
    let (status, again) = play.act(feed(WOLF)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{again}");
    assert_eq!(again["code"], "INVALID_ACTION");
    assert_eq!(
        food(&play.snapshot().await),
        food(&fed),
        "거절은 식량을 쓰지 않는다"
    );

    // 3. 게임 하루가 지나면 일일 정산이 식량을 쓰고 유대감을 올린다 (정산은 하루에 한 번씩).
    play.time.advance_ms(OVER_A_DAY_MS);
    let settled = play.snapshot().await;
    play.pass().await;
    assert!(play.count("upkeep_settled") >= 1, "{:?}", play.event_log);
    assert!(food(&settled) < food(&fed));
    let fed_reason = play
        .event_log
        .iter()
        .filter(|e| e["kind"] == "bond_changed")
        .any(|e| e["payload"]["reason"] == "fed");
    assert!(fed_reason, "정산이 먹인 유대감 증가를 남긴다");
    // 새 날이 되었으니 다시 먹일 수 있다.
    let (status, next_day) = play.act(feed(WOLF)).await;
    assert_eq!(status, StatusCode::OK, "{next_day}");

    // 4. 저장했다 되살려도 같은 상태다. 옛 요청을 다시 보내도 두 번 적용되지 않는다(상태 버전이 낡아 거절).
    let before_restart = play.snapshot().await;
    let stale = json!({"action_id": "feed_unit", "target_id": WOLF.to_string(),
        "expected_state_version": fed["state_version"].clone(), "idempotency_key": "scenario-old"});
    let play = play.restart(seed, &storage).await;
    let after_restart = play.snapshot().await;
    for key in ["army", "character", "state_version", "seq", "pending_tamed"] {
        assert_eq!(after_restart[key], before_restart[key], "재시작 뒤 {key}");
    }
    assert_eq!(wolf(&after_restart)["skills"], json!(["pack_hunt"]));
    let (status, reply) = play.post(stale).await;
    assert_eq!(status, StatusCode::CONFLICT, "{reply}");
    assert_eq!(
        play.snapshot().await["character"]["food"],
        after_restart["character"]["food"]
    );

    let summary = json!({
        "wolf": wolf(&after_restart), "food": after_restart["character"]["food"],
        "state_version": after_restart["state_version"], "seq": after_restart["seq"],
    });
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
fn a_tamed_wolf_levels_up_unlocks_its_skill_is_fed_settled_and_survives_a_restart() {
    let first = replay(7);
    let second = replay(7);
    assert_eq!(first.1, second.1, "같은 시드는 같은 최종 상태");
    // 재시작 뒤 이벤트 열에는 복원된 이후의 이벤트만 있다. 앞 구간은 `run` 안에서 단계별로 확인했다.
    assert_eq!(first.0, second.0);
}
