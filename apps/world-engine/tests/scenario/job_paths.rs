//! PHASE 2 직업 획득 경로 시나리오 (SRV-175 #309, design/21 "직업 획득 경로", D-113). AI 없이:
//! 교관 NPC 대화 → 직업 선택, 알림("전직이 가능합니다") → 전직, 이벤트 직업(경비 대장의 순찰 → 파수꾼).
//! 제안은 시간으로 사라지지 않고 직업을 바꿔 요건을 잃을 때만 철회된다. 재시작 뒤에도 같고 같은 제안을 다시 알리지 않으며,
//! 같은 선택을 되풀이해도 한 번만 적용되고, 같은 시드는 같은 이벤트 열을 낸다.
//!
//! 요건(검 숙련 3단계 + `power_strike`)은 실제 규칙을 쓴다: 숙련 진행도만 요건 직전 값으로 미리 두고 전투로 채운다.
#![allow(clippy::unwrap_used)]

use std::future::Future;
use std::sync::Arc;

use axum::http::StatusCode;
use living_world_domain::character::{Job, WeaponProficiency};
use living_world_domain::ids::SkillId;
use living_world_domain::item::WeaponType;
use living_world_storage::{MemoryStorage, WorldStorage};
use serde_json::{Value, json};
use tokio::runtime::Builder;
use world_engine::world::WorldState;

use super::play::Play;

const SEED: u64 = 21;
const ALMOST: u32 = 24;
const BATTLE_LIMIT: usize = 12;
const ARRIVAL_STEPS: usize = 400;
/// 도착한 뒤 조우 전투가 시작되는지 보려고 더 흘리는 걸음 수.
const ARRIVAL_SETTLE_STEPS: usize = 10;

fn prepare(state: &mut WorldState) {
    state.character.weapon_proficiency.push(WeaponProficiency {
        weapon_type: WeaponType::Sword,
        counter: ALMOST,
    });
    state.character.discover_skill(SkillId::new("power_strike"));
}

fn offers(snapshot: &Value) -> Vec<String> {
    snapshot["class_offers"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|offer| offer["offer_id"].as_str().unwrap().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn kinds(play: &Play, kind: &str) -> Vec<Value> {
    play.event_log
        .iter()
        .filter(|event| event["kind"] == kind)
        .cloned()
        .collect()
}

async fn ok(play: &mut Play, body: Value) -> Value {
    let (status, reply) = play.act(body).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    play.drain_events();
    reply
}

async fn talk(play: &mut Play, npc: &str) -> String {
    ok(play, json!({"action_id": "talk_npc", "target_id": npc})).await;
    let snapshot = play.snapshot().await;
    snapshot["dialogue"]["dialogue_id"]
        .as_str()
        .expect("열린 대화")
        .to_owned()
}

async fn say(play: &mut Play, dialogue: &str, choice: &str) -> Value {
    ok(
        play,
        json!({"action_id": "dialogue_choose", "target_id": dialogue, "choice_id": choice}),
    )
    .await
}

fn choice_ids(snapshot: &Value) -> Vec<String> {
    snapshot["dialogue"]["choices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|choice| choice["choice_id"].as_str().unwrap().to_owned())
        .collect()
}

/// 전투로 나간 캐릭터를 성문으로 돌려보낸다 (NPC 는 장소에 서 있을 때만 말을 건다).
async fn back_to_gate(play: &mut Play) {
    let map = play.snapshot().await["map"].clone();
    let gate = map["locations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|place| place["id"] == "gate")
        .unwrap()["point"]
        .clone();
    ok(
        play,
        json!({"action_id": "move_to_point", "target": gate, "continue_after_battle": false}),
    )
    .await;
    let fought = play.count("battle_started");
    for _ in 0..ARRIVAL_STEPS {
        play.pass().await;
        let snapshot = play.snapshot().await;
        if snapshot["movement"].is_null()
            && snapshot["npcs_here"]
                .as_array()
                .is_some_and(|n| !n.is_empty())
        {
            // 도착 순간의 조우는 전투 시작 사건이 조금 늦게 온다(시드마다 다르다): 잠깐 기다렸다가 있으면 끝낸다.
            for _ in 0..ARRIVAL_SETTLE_STEPS {
                play.pass().await;
            }
            if play.count("battle_started") > fought {
                play.finish_battle().await;
            }
            return;
        }
    }
    panic!("성문에 돌아오지 못했다");
}

/// 교관 → 기본 직업, 제안은 시간으로 사라지지 않음, 재시작, 이벤트 직업 → 전직.
async fn trainer_and_event_job(seed: u64) -> (Vec<Value>, Value) {
    let storage: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    let mut play = Play::persisted(seed, Arc::clone(&storage), prepare).await;
    let start = play.snapshot().await;
    let npcs: Vec<&str> = start["npcs_here"]
        .as_array()
        .unwrap()
        .iter()
        .map(|npc| npc["npc_id"].as_str().unwrap())
        .collect();
    assert_eq!(npcs, ["class_instructor", "gate_captain", "gate_innkeeper"]);
    assert!(offers(&start).is_empty() && start["dialogue"].is_null());
    let weapon = start["character"]["starting_weapon_options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["item"] == "worn_sword")
        .map(|o| o["item"].clone())
        .unwrap();
    ok(
        &mut play,
        json!({"action_id": "choose_starting_weapon", "target_id": weapon}),
    )
    .await;

    // 1. 요건 전에는 교관이 직업 선택지를 보여 주지 않는다. 열린 대화는 스냅샷에 있고 닫으면 사라진다.
    let id = talk(&mut play, "class_instructor").await;
    say(&mut play, &id, "ask_offer").await;
    assert_eq!(choice_ids(&play.snapshot().await), ["back"]);
    ok(
        &mut play,
        json!({"action_id": "dialogue_end", "target_id": id}),
    )
    .await;
    assert!(play.snapshot().await["dialogue"].is_null());

    // 2. 전투로 검 숙련이 오르면 교관의 제안이 열리고 알림이 온다.
    let mut battles = 0;
    while offers(&play.snapshot().await).is_empty() {
        assert!(battles < BATTLE_LIMIT, "전투 {battles}번에도 제안이 없다");
        play.walk_into_battle().await;
        play.finish_battle().await;
        battles += 1;
    }
    assert_eq!(offers(&play.snapshot().await), ["offer_npc_warrior"]);
    let notices = kinds(&play, "class_offer_available");
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert_eq!(notices[0]["payload"]["source"], "npc");
    let snapshot = play.snapshot().await;
    assert_eq!(
        snapshot["class_offers"][0]["from_npc_id"],
        "class_instructor"
    );
    assert!(
        snapshot["available_actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "choose_class")
    );

    // 3. 제안은 시간으로 사라지지 않는다 (실제 1시간 = 게임 60시간).
    play.time.advance_ms(3_600_000);
    play.pass().await;
    assert_eq!(offers(&play.snapshot().await), ["offer_npc_warrior"]);
    assert!(kinds(&play, "class_offer_withdrawn").is_empty());

    // 4. 재시작해도 같은 제안이고 다시 알리지 않는다.
    let mut play = play.restart(seed, &storage).await;
    play.drain_events();
    assert_eq!(offers(&play.snapshot().await), ["offer_npc_warrior"]);
    assert!(kinds(&play, "class_offer_available").is_empty());
    back_to_gate(&mut play).await;

    // 5. 교관 대화로 고른다. 같은 선택을 되풀이해도 한 번만 적용된다.
    let id = talk(&mut play, "class_instructor").await;
    say(&mut play, &id, "ask_offer").await;
    assert_eq!(choice_ids(&play.snapshot().await), ["pick_warrior", "back"]);
    say(&mut play, &id, "pick_warrior").await;
    let again = play
        .act(json!({"action_id": "dialogue_choose", "target_id": id, "choice_id": "pick_warrior"}))
        .await;
    assert_eq!(again.0, StatusCode::OK, "{}", again.1);
    play.drain_events();
    assert_eq!(kinds(&play, "class_chosen").len(), 1);
    assert_eq!(play.count("dialogue_ended"), 1);
    let chosen = play.snapshot().await;
    assert_eq!(chosen["character"]["job"], "warrior");
    // 직업을 바꿔 요건을 잃은 제안만 철회된다.
    assert!(offers(&chosen).is_empty());
    assert_eq!(
        kinds(&play, "class_offer_withdrawn")[0]["payload"]["offer_id"],
        "offer_npc_warrior"
    );

    event_job(&mut play, &chosen).await;

    // 7. 저장했다 되살려도 같은 직업이고 제안이 없다.
    let play = play.restart(seed, &storage).await;
    let after = play.snapshot().await;
    assert_eq!(after["character"]["job"], "sentinel");
    assert!(offers(&after).is_empty());
    let summary = json!({
        "job": after["character"]["job"], "level": after["character"]["level"],
        "battles": battles, "state_version": after["state_version"],
    });
    let log = play
        .event_log
        .iter()
        .map(|event| event["kind"].clone())
        .collect::<Vec<_>>();
    (vec![json!(log)], summary)
}

/// 이벤트 직업: 경비 대장의 순찰을 맡으면 파수꾼 제안이 열리고, 전직하면 철회된다.
async fn event_job(play: &mut Play, chosen: &Value) {
    assert!(
        chosen["character"]["class_options"]
            .as_array()
            .is_none_or(|list| !list.iter().any(|o| o["job"] == "sentinel")),
        "이벤트 전에는 후보가 아니다"
    );
    let id = talk(play, "gate_captain").await;
    say(play, &id, "about_patrol").await;
    assert!(choice_ids(&play.snapshot().await).contains(&"accept_patrol".to_owned()));
    say(play, &id, "accept_patrol").await;
    assert_eq!(kinds(play, "npc_event_completed").len(), 1);
    let held = play.snapshot().await;
    assert_eq!(offers(&held), ["offer_event_sentinel"]);
    assert_eq!(held["class_offers"][0]["source"], "event");
    assert_eq!(held["class_offers"][0]["from_npc_id"], "gate_captain");
    // 이벤트를 다시 끝낼 수는 없다: 같은 NPC 의 수락 선택지는 더는 보이지 않는다.
    let id = talk(play, "gate_captain").await;
    say(play, &id, "about_patrol").await;
    assert_eq!(choice_ids(&play.snapshot().await), ["back", "bye"]);
    ok(play, json!({"action_id": "dialogue_end", "target_id": id})).await;
    // 전직 (평소 `advance_class` 와 같은 검증).
    ok(
        play,
        json!({"action_id": "advance_class", "target_id": "sentinel"}),
    )
    .await;
    let end = play.snapshot().await;
    assert_eq!(end["character"]["job"], "sentinel");
    assert!(offers(&end).is_empty());
    assert_eq!(kinds(play, "class_offer_withdrawn").len(), 2);
}

/// 후반 전직: 요건이 채워지면 자각·시스템 알림("전직이 가능합니다")이 오고 `advance_class` 로 전직한다.
async fn notice_then_advance(seed: u64) -> (Vec<Value>, Value) {
    let mut play = Play::with(seed, |state| {
        state.character.job = Job::Warrior;
        state.character.class_base = Some(Job::Warrior);
        state.character.discover_skill(SkillId::new("trade_sense"));
    })
    .await;
    assert!(offers(&play.snapshot().await).is_empty());
    // 요건을 채운 뒤의 첫 이벤트에서 제안이 열린다.
    ok(
        &mut play,
        json!({"action_id": "move_to_location", "target_id": "north_forest"}),
    )
    .await;
    let snapshot = play.snapshot().await;
    assert_eq!(offers(&snapshot), ["offer_realization_merchant"]);
    let notice = kinds(&play, "class_offer_available");
    assert_eq!(notice.len(), 1);
    assert_eq!(notice[0]["payload"]["source"], "realization");
    assert!(
        notice[0]["payload"]["text"]
            .as_str()
            .unwrap()
            .contains("전직이 가능합니다")
    );
    assert!(snapshot["dialogue"].is_null());
    ok(
        &mut play,
        json!({"action_id": "advance_class", "target_id": "merchant"}),
    )
    .await;
    let end = play.snapshot().await;
    assert_eq!(end["character"]["job"], "merchant");
    assert!(offers(&end).is_empty());
    assert_eq!(kinds(&play, "class_advanced").len(), 1);
    let log = play
        .event_log
        .iter()
        .map(|event| event["kind"].clone())
        .collect::<Vec<_>>();
    (
        vec![json!(log)],
        json!({"job": end["character"]["job"], "state_version": end["state_version"]}),
    )
}

fn run<F: Future>(future: F) -> F::Output {
    Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap()
        .block_on(future)
}

#[test]
#[cfg_attr(not(feature = "slow"), ignore = "slow: cargo test --features slow")]
fn the_trainer_npc_and_the_event_job_lead_to_a_class_and_replay_identically() {
    let first = run(trainer_and_event_job(SEED));
    let second = run(trainer_and_event_job(SEED));
    assert_eq!(first.1, second.1, "같은 시드는 같은 최종 상태");
    assert_eq!(first.0, second.0, "같은 이벤트 열");
}

#[test]
fn a_system_notice_opens_the_advance_and_replays_identically() {
    let first = run(notice_then_advance(SEED));
    let second = run(notice_then_advance(SEED));
    assert_eq!(first, second);
}

/// 이벤트 직업을 모험가가 바로 받는다 (SRV-174, 소유자 결정 2026-12-16): 기본 직업 없이 순찰만 끝내면 제안이 열리고,
/// 재시작해도 같은 제안이며, 전직하면 철회된다.
async fn adventurer_takes_event_job(seed: u64) -> Value {
    let storage: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    let mut play = Play::persisted(seed, Arc::clone(&storage), |_| {}).await;
    assert_eq!(play.snapshot().await["character"]["job"], "adventurer");
    let id = talk(&mut play, "gate_captain").await;
    say(&mut play, &id, "about_patrol").await;
    say(&mut play, &id, "accept_patrol").await;
    let held = play.snapshot().await;
    assert_eq!(held["character"]["job"], "adventurer");
    assert_eq!(offers(&held), ["offer_event_sentinel"]);
    let mut play = play.restart(seed, &storage).await;
    play.drain_events();
    assert_eq!(offers(&play.snapshot().await), ["offer_event_sentinel"]);
    assert!(kinds(&play, "class_offer_available").is_empty());
    ok(
        &mut play,
        json!({"action_id": "advance_class", "target_id": "sentinel"}),
    )
    .await;
    let end = play.snapshot().await;
    assert_eq!(end["character"]["job"], "sentinel");
    assert!(offers(&end).is_empty());
    json!({"job": end["character"]["job"], "state_version": end["state_version"]})
}

#[test]
fn an_adventurer_receives_the_event_job_directly_and_replays_identically() {
    let first = run(adventurer_takes_event_job(SEED));
    assert_eq!(first, run(adventurer_takes_event_job(SEED)));
}
