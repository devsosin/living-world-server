//! 직업 선택 시나리오 (SRV-100 #156, design/21): 시작 무기 선택 → 요건 미충족 거절 → 전투로 무기 숙련이 오름 →
//! 후보가 나타남 → 직업 선택(멱등) → 같은 직업 재선택 거절 → 저장했다 되살려도 같은 직업.
//! 같은 시드는 같은 이벤트 열·같은 최종 상태를 낸다.
//!
//! 요건(검 숙련 3단계 + `power_strike` 발견)은 실제 규칙을 쓴다. 시작 캐릭터는 둘 다 없어서, 시나리오는 숙련 진행도와
//! 스킬 발견만 요건 직전 값으로 미리 둔다(스킬 발견 조건 자체는 `skills` 단위 시험이 맡는다).
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use axum::http::StatusCode;
use living_world_domain::character::WeaponProficiency;
use living_world_domain::ids::SkillId;
use living_world_domain::item::WeaponType;
use living_world_storage::{MemoryStorage, WorldStorage};
use serde_json::{Value, json};
use tokio::runtime::Builder;
use world_engine::world::WorldState;

use super::play::Play;

const SEED: u64 = 13;
/// 검 숙련 3단계(횟수 30)보다 조금 모자란 시작 진행도.
const ALMOST: u32 = 24;
const BATTLE_LIMIT: usize = 12;

fn prepare(state: &mut WorldState) {
    state.character.weapon_proficiency.push(WeaponProficiency {
        weapon_type: WeaponType::Sword,
        counter: ALMOST,
    });
    state.character.discover_skill(SkillId::new("power_strike"));
}

fn options(snapshot: &Value) -> Vec<Value> {
    snapshot["character"]["class_options"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn choose(job: &str, key: &str, version: &Value) -> Value {
    json!({"action_id": "choose_class", "target_id": job, "idempotency_key": key, "expected_state_version": version})
}

async fn run(seed: u64) -> (Vec<Value>, Value) {
    let storage: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    let mut play = Play::persisted(seed, Arc::clone(&storage), prepare).await;
    let start = play.snapshot().await;
    assert_eq!(start["character"]["job"], "adventurer");
    assert!(options(&start).is_empty(), "요건 미충족이면 후보가 없다");

    // 1. 시작 무기 (직업은 정하지 않는다).
    let weapon = start["character"]["starting_weapon_options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["item"] == "worn_sword")
        .map(|o| o["item"].clone())
        .unwrap();
    let (status, reply) = play
        .act(json!({"action_id": "choose_starting_weapon", "target_id": weapon}))
        .await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    play.drain_events();
    assert_eq!(play.snapshot().await["character"]["job"], "adventurer");

    // 2. 요건을 채우기 전에는 요청이 거절된다 (요건 내용은 알리지 않는다).
    let (status, reply) = play
        .post(choose(
            "warrior",
            "job-early",
            &play.snapshot().await["state_version"],
        ))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{reply}");
    assert_eq!(reply["code"], "CLASS_REQUIREMENT_NOT_MET");

    // 3. 전투를 치르며 검 숙련이 오르면 후보가 나타난다.
    let mut battles = 0;
    while options(&play.snapshot().await).is_empty() {
        assert!(battles < BATTLE_LIMIT, "전투 {battles}번에도 후보가 없다");
        play.walk_into_battle().await;
        play.finish_battle().await;
        battles += 1;
    }
    let ready = play.snapshot().await;
    let candidates = options(&ready);
    assert_eq!(candidates.len(), 1, "{candidates:?}");
    assert_eq!(candidates[0]["job"], "warrior");
    assert!(
        ready["available_actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "choose_class")
    );
    // 후보가 아닌 직업은 여전히 거절된다.
    let (status, reply) = play
        .post(choose(
            "mage",
            "job-mage",
            &play.snapshot().await["state_version"],
        ))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{reply}");
    assert_eq!(reply["code"], "CLASS_REQUIREMENT_NOT_MET", "{reply}");

    // 4. 직업 선택. 같은 요청을 다시 보내면 첫 응답 그대로이고 두 번 적용되지 않는다.
    let level = ready["character"]["level"].clone();
    let pick = choose("warrior", "job-pick", &ready["state_version"]);
    let (status, first) = play.post(pick.clone()).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let (status, again) = play.post(pick).await;
    assert_eq!(status, StatusCode::OK, "{again}");
    assert_eq!(first, again, "같은 멱등 키는 첫 응답 그대로");
    play.drain_events();
    assert_eq!(play.count("class_chosen"), 1);
    let chosen = play.snapshot().await;
    assert_eq!(chosen["character"]["job"], "warrior");
    assert_eq!(
        chosen["character"]["level"], level,
        "직업 선택은 레벨을 바꾸지 않는다"
    );
    assert_eq!(chosen["state_version"], first["state_version"]);
    // 다른 키로 다시 고르면 거절 (한 번만 고른다).
    let (status, reply) = play
        .post(choose(
            "warrior",
            "job-again",
            &play.snapshot().await["state_version"],
        ))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{reply}");
    assert_eq!(reply["code"], "INVALID_ACTION");

    // 5. 저장했다 되살려도 같은 직업이다.
    let before_restart = play.snapshot().await;
    let play = play.restart(seed, &storage).await;
    let after = play.snapshot().await;
    for key in ["character", "state_version", "seq"] {
        assert_eq!(after[key], before_restart[key], "재시작 뒤 {key}");
    }
    assert_eq!(after["character"]["job"], "warrior");
    let summary = json!({
        "job": after["character"]["job"], "level": after["character"]["level"],
        "stats": after["character"]["stats"], "battles": battles,
        "state_version": after["state_version"], "seq": after["seq"],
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
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
fn a_character_picks_a_starting_weapon_earns_a_class_and_keeps_it_across_a_restart() {
    let first = replay(SEED);
    let second = replay(SEED);
    assert_eq!(first.1, second.1, "같은 시드는 같은 최종 상태");
    assert_eq!(first.0, second.0);
}
