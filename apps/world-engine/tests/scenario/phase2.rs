//! PHASE 2 시나리오 (SRV-100): 개인 성장과 탐험 한 사이클을 실제 HTTP·이동·전투·이벤트 경로로 끝까지 돌린다.
//! 시작 무기 선택 → 흔적 조사 3회(체인 완주) → 던전 발견 → 입구까지 걷기 → 입장 → 전투·보물·휴식·보스 → 클리어 →
//! 정착지에서 판매·구매·장비 → 게임 하루 경과 정산(용병 급여) → 저장했다 되살리기. 같은 시드는 같은 이벤트 열을 낸다.
//!
//! **발견 경로 메모**: 흔적 체인 조사(`investigate_sign`)로 입구를 드러내는 현재 경로를 쓴다. 시간 경과 자동 발견·특수 행동
//! 후보 경로의 시나리오는 `usecase/tests/discovery_scenario.rs`(#230, SRV-139)가 맡는다.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use std::thread;

use axum::http::StatusCode;
use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::unit::{Unit, UnitGrowth, UnitKind, UnitStatus, UnitUpkeep};
use living_world_storage::{MemoryStorage, WorldStorage};
use serde_json::{Value, json};
use tokio::runtime::Builder;
use world_engine::world::WorldState;

use super::play::{BATTLE_REAL_MS, Play};

const SEED: u64 = 11;
const MERCENARY: u64 = 800;
const WAGE: u32 = 8;
/// 흔적 체인 지점 (`trail_mine`) 과 숨은 입구.
const TRAIL: [(&str, f64, f64); 3] = [
    ("tr_trail_mine_1", 28.0, 62.0),
    ("tr_trail_mine_2", 22.0, 58.0),
    ("tr_trail_mine_3", 19.0, 54.0),
];
const ENTRANCE: (f64, f64) = (18.0, 52.0);
const WALK_STEPS: usize = 4000;
const TRIP_LIMIT: usize = 6;

/// 조우가 없는 월드, 던전 전투를 이길 만큼 센 캐릭터, 급여를 받는 용병 한 명.
fn prepare(state: &mut WorldState) {
    // 시간 경과 자동 발견은 이 시나리오의 범위가 아니다(SRV-139): 체인이 이미 드러난 상태로 시작한다.
    for trail in state.catalog.trails.clone() {
        state.character.exploration.entry_mut(&trail.id).exposed = true;
    }
    for route in &mut state.map.routes {
        route.danger = 0;
    }
    for region in &mut state.map.regions {
        region.danger = 0;
    }
    for place in &mut state.map.locations {
        place.encounter_table = None;
    }
    state.character.stats = Attributes {
        max_hp: 600,
        attack: 60,
        defense: 40,
        ..state.character.stats
    };
    state.character.hp = 600;
    // 보스는 시험이 끝까지 가도록 약하게 둔다 (보스 전투 밸런스는 이 시험의 범위가 아니다).
    for species in state
        .catalog
        .species
        .iter_mut()
        .filter(|s| s.id.0 == "mine_overseer")
    {
        species.stats.max_hp = 60;
        species.stats.attack = 8;
    }
    state
        .army
        .try_add(Unit {
            id: EntityId(MERCENARY),
            name: "방패병".into(),
            kind: UnitKind::Mercenary,
            stats: Attributes {
                max_hp: 80,
                max_mp: 0,
                attack: 6,
                defense: 8,
                accuracy: 4,
                evasion: 2,
            },
            hp: 80,
            status: UnitStatus::Ready,
            growth: UnitGrowth::default(),
            upkeep: UnitUpkeep {
                morale: None,
                wage: Some(WAGE),
                hired_at: Some(0),
            },
            sheet: Default::default(),
        })
        .unwrap();
    state.last_entity = state.last_entity.max(MERCENARY);
}

async fn ok(play: &mut Play, body: Value) -> Value {
    let (status, reply) = play.act(body.clone()).await;
    assert_eq!(status, StatusCode::OK, "{body} → {reply}");
    play.drain_events();
    reply
}

/// 이동을 시작해 닿을 때까지 시간을 흘린다. 길에서 조우가 나면 자동 전투를 끝내고 다시 걷는다.
async fn walk(play: &mut Play, x: f64, y: f64) {
    for _ in 0..TRIP_LIMIT {
        ok(
            play,
            json!({"action_id": "move_to_point", "target": {"x": x, "y": y}, "continue_after_battle": false}),
        )
        .await;
        for _ in 0..WALK_STEPS {
            play.pass().await;
            if play.snapshot().await["movement"].is_null() {
                break;
            }
        }
        let stopped = play.snapshot().await;
        if stopped["encounter"].is_null() {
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
    panic!("{x},{y} 에 닿지 못했다");
}

/// 조사 시간(게임 20 분 = 실제 20 초 = 100 걸음)이 끝날 때까지 흘린다.
async fn wait_investigation(play: &mut Play) {
    for _ in 0..105 {
        play.pass().await;
    }
}

/// 던전의 전투·보스 방이 시작되기를 기다렸다 끝까지 싸운다.
async fn fight_room(play: &mut Play, room: &str, nth: usize) {
    for _ in 0..80 {
        play.pass().await;
        if play.count("battle_started") >= nth {
            break;
        }
    }
    assert!(
        play.count("battle_started") >= nth,
        "{room}: 전투가 시작되지 않았다"
    );
    play.time.advance_ms(BATTLE_REAL_MS);
    play.finish_battle().await;
    assert_eq!(
        play.last("battle_ended")["payload"]["result"]["type"],
        "victory",
        "{room}"
    );
    assert_eq!(
        play.last("dungeon_room_resolved")["payload"],
        json!({"room": room, "result": "won"})
    );
}

async fn run(seed: u64) -> (Vec<Value>, Value) {
    let storage: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    let mut play = Play::persisted(seed, Arc::clone(&storage), prepare).await;
    let start = play.snapshot().await;
    assert_eq!(start["character"]["gold"], 120);

    // 1. 시작 무기를 고른다 (직업은 정하지 않는다).
    let weapons = start["character"]["starting_weapon_options"]
        .as_array()
        .unwrap();
    assert!(!weapons.is_empty(), "{}", start["character"]);
    let weapon = weapons[0]["item"].clone();
    ok(
        &mut play,
        json!({"action_id": "choose_starting_weapon", "target_id": weapon}),
    )
    .await;
    assert_eq!(play.count("starting_weapon_chosen"), 1);

    discover(&mut play).await;
    clear(&mut play).await;
    trade(&mut play).await;
    restarted(play, seed, &storage).await
}

/// 2. 체인 지점을 차례로 걸어가 조사한다.
async fn discover(play: &mut Play) {
    // 2. 체인 지점을 차례로 걸어가 조사한다. 3 번째에 숨은 입구가 드러난다.
    for (index, (id, x, y)) in TRAIL.iter().enumerate() {
        walk(play, *x, *y).await;
        ok(
            play,
            json!({"action_id": "investigate_sign", "target_id": id}),
        )
        .await;
        wait_investigation(play).await;
        assert_eq!(play.count("trail_progressed"), index + 1);
    }
    assert_eq!(play.count("place_discovered"), 1, "체인 완주로 입구 발견");
    let found = play.snapshot().await;
    assert_eq!(
        found["places"]["discovered_places"][0]["id"],
        "hidden_abandoned_mine"
    );
}

/// 3·4. 입구까지 걸어가 입장하고 방을 끝까지 지난다.
async fn clear(play: &mut Play) {
    // 3. 입구까지 걸어가 입장한다.
    walk(play, ENTRANCE.0, ENTRANCE.1).await;
    assert_eq!(
        play.snapshot().await["dungeon_entrances"][0]["dungeon_id"],
        "abandoned_mine"
    );
    let enter = json!({"action_id": "enter_dungeon", "target_id": "abandoned_mine",
        "expected_state_version": play.snapshot().await["state_version"].clone(), "idempotency_key": "enter-once"});
    let (status, reply) = play.post(enter.clone()).await;
    assert_eq!(status, StatusCode::OK, "{reply}");
    play.drain_events();
    let (status, again) = play.post(enter).await;
    assert_eq!(
        (status, again["action_job_id"].clone()),
        (StatusCode::OK, reply["action_job_id"].clone())
    );
    play.drain_events();
    assert_eq!(
        play.count("dungeon_entered"),
        1,
        "재전송은 두 번 입장하지 않는다"
    );

    // 4. 방을 지난다: 전투(1) → 보물(2) → 전투(4) → 휴식(5) → 보스(6).
    fight_room(play, "room_1", 1).await;
    ok(
        play,
        json!({"action_id": "choose_room", "target_id": "room_2"}),
    )
    .await;
    assert_eq!(
        play.count("dungeon_room_resolved"),
        2,
        "보물 방은 들어서면 끝난다"
    );
    ok(
        play,
        json!({"action_id": "choose_room", "target_id": "room_4"}),
    )
    .await;
    fight_room(play, "room_4", 2).await;
    ok(
        play,
        json!({"action_id": "choose_room", "target_id": "room_5"}),
    )
    .await;
    ok(play, json!({"action_id": "use_rest_room"})).await;
    ok(
        play,
        json!({"action_id": "choose_room", "target_id": "room_6"}),
    )
    .await;
    fight_room(play, "room_6", 3).await;
    play.drain_events();
    assert_eq!(play.count("dungeon_cleared"), 1);
    let cleared = play.snapshot().await;
    assert!(
        cleared["dungeon"].is_null(),
        "클리어하면 던전 상태가 끝난다"
    );
}

/// 5·6. 정착지에서 판다·산다·낀다, 게임 하루가 지나면 정산이 용병 급여를 낸다.
async fn trade(play: &mut Play) {
    // 5. 정착지에서 판다·산다·낀다.
    walk(play, 30.0, 70.0).await;
    let at_gate = play.snapshot().await;
    assert_eq!(at_gate["shop"]["shop_id"], "gate_shop");
    let gold_before = at_gate["character"]["gold"].as_u64().unwrap();
    ok(
        play,
        json!({"action_id": "sell_bulk", "filter": "materials"}),
    )
    .await;
    let sold = play.snapshot().await["character"]["gold"].as_u64().unwrap();
    assert!(sold > gold_before, "재료를 팔아 금화가 늘었다");
    ok(
        play,
        json!({"action_id": "buy_item", "target_id": "leather_armor", "count": 1}),
    )
    .await;
    ok(
        play,
        json!({"action_id": "equip_item", "target_id": "leather_armor"}),
    )
    .await;
    let geared = play.snapshot().await;
    assert_eq!(geared["character"]["equipment"]["armor"], "leather_armor");
    assert!(geared["character"]["gold"].as_u64().unwrap() < sold);

    // 6. 게임 하루가 지나면 정산이 용병 급여를 낸다.
    play.time.advance_ms(1_500_000);
    play.snapshot().await;
    play.pass().await;
    let upkeep = play.last("upkeep_settled")["payload"].clone();
    assert!(
        upkeep["wage_paid"].as_u64().unwrap() >= u64::from(WAGE),
        "{upkeep}"
    );
}

/// 7. 저장했다 되살려도 같은 월드다.
async fn restarted(play: Play, seed: u64, storage: &Arc<dyn WorldStorage>) -> (Vec<Value>, Value) {
    let before = play.snapshot().await;
    let play = play.restart(seed, storage).await;
    let after = play.snapshot().await;
    for key in [
        "army",
        "character",
        "state_version",
        "seq",
        "places",
        "dungeon_entrances",
    ] {
        assert_eq!(after[key], before[key], "재시작 뒤 {key}");
    }
    let summary = json!({
        "character": after["character"], "army": after["army"], "places": after["places"],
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
fn the_phase2_cycle_runs_from_trail_to_settlement_and_replays_identically() {
    // 두 판은 서로 다른 스레드(자기 런타임)에서 동시에 돌린다.
    let other = thread::spawn(|| replay(SEED));
    let first = replay(SEED);
    let second = other.join().unwrap();
    assert_eq!(first.1, second.1, "같은 시드는 같은 최종 상태");
    assert_eq!(first.0, second.0, "재시작 뒤 이벤트 열");
}
