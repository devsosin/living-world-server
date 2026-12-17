//! 다시 보기 기록 (SRV-151): 저장·소유 확인·API·재현.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use http_body_util::BodyExt;
use living_world_domain::EntityId;
use living_world_protocol::{
    BattleFrame, BattleRecordList, BattleReplay, REPLAY_FORMAT_VERSION, REPLAY_KEYFRAME_INTERVAL,
};
use living_world_rules::battle::constants::{LEGACY_RULE_VERSION, RULE_VERSION};

/// 더는 다시 돌릴 수 없는 옛 규칙 버전 (`REPLAYABLE_RULE_VERSIONS` 밖).
const UNSUPPORTED_RULE_VERSION: u32 = 15;
use living_world_storage::{
    BattleRecord, BattleRecordMeta, BattleRecordStore, MemoryBattleRecords, RetentionLimits,
    StorageError,
};
use tower::ServiceExt;

use super::fixture::{Captured, Rig, rig, setup_for};
use crate::app::router;
use crate::battle::record::Finished;
use crate::battle::record::codec::{
    SeedLog, decode_replay, decode_seed_log, encode_replay, encode_seed_log,
};
use crate::battle::record::save::save_within;
use crate::battle::record::verify::resimulate;
use crate::battle::{BattleReport, StartBattle, Verdict, verify, verify_stored};
use crate::world::DEV_WORLD_ID;

/// 틱별 유닛 상태 `(x, y, hp, mp, state)`: 슬롯 → 값.
type UnitSnapshot = HashMap<u32, (i32, i32, u32, u32, u8)>;

/// 저장이 늘 실패하는 저장소.
#[derive(Debug)]
struct Failing;

#[async_trait]
impl BattleRecordStore for Failing {
    async fn save_battle_record(
        &self,
        _: &str,
        _: &BattleRecord,
        _: RetentionLimits,
    ) -> Result<u32, StorageError> {
        Err(StorageError::Database("꺼짐".into()))
    }
    async fn list_battle_records(
        &self,
        _: &str,
        _: u64,
        _: Option<u64>,
        _: u32,
    ) -> Result<Vec<BattleRecordMeta>, StorageError> {
        Ok(Vec::new())
    }
    async fn battle_record(
        &self,
        _: &str,
        _: u64,
    ) -> Result<Option<(BattleRecordMeta, Vec<u8>)>, StorageError> {
        Ok(None)
    }
    async fn battle_seed_log(&self, _: &str, _: u64) -> Result<Option<Vec<u8>>, StorageError> {
        Ok(None)
    }
    async fn prune_battle_records(&self, _: i64) -> Result<u64, StorageError> {
        Ok(0)
    }
    async fn delete_character_battle_records(&self, _: &str, _: u64) -> Result<u64, StorageError> {
        Ok(0)
    }
}

/// 월드 캐릭터가 플레이어인 전투 하나를 끝까지 돌린다.
async fn play(rig: &mut Rig, seed: u64) -> (EntityId, BattleReport, Vec<BattleFrame>) {
    let player = EntityId(rig.world(|s| s.character.id.0).await);
    let captured: Captured = Captured::default();
    let slot = Arc::clone(&captured);
    let request = StartBattle::new(setup_for(player, seed)).on_end(Box::new(move |_, report| {
        *slot.lock().unwrap() = Some(report.clone());
    }));
    rig.app.start_battle(DEV_WORLD_ID, request).await.unwrap();
    // 방송 수신함이 넘치지 않게 조금씩 비운다.
    let mut frames = Vec::new();
    for _ in 0..16 {
        rig.ticks(10).await;
        frames.extend(rig.drain());
    }
    let report = captured
        .lock()
        .unwrap()
        .clone()
        .expect("전투가 끝나야 한다");
    (player, report, frames)
}

async fn get(rig: &Rig, path: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
    let response = router(rig.app.clone())
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes().to_vec();
    (parts.status, parts.headers, bytes)
}

/// 클라이언트가 하는 일: 키프레임 + 델타를 적용해 틱별 유닛 상태 `(x, y, hp, mp, state)` 를 복원한다.
fn restore(replay: &BattleReplay) -> Vec<UnitSnapshot> {
    let mut state = UnitSnapshot::new();
    for unit in &replay.keyframes[0].units {
        state.insert(unit.0, (unit.1, unit.2, unit.3, unit.4, unit.5));
    }
    let mut ticks = vec![state.clone()];
    for delta in &replay.deltas {
        for unit in &delta.units {
            state.insert(unit.0, (unit.1, unit.2, unit.3, unit.4, unit.5));
        }
        ticks.push(state.clone());
    }
    ticks
}

#[tokio::test(start_paused = true)]
async fn the_stored_record_restores_the_frame_sequence() {
    let mut rig = rig();
    let (player, report, frames) = play(&mut rig, 9).await;
    assert!(report.end.replay_available);
    let battle_id = report.end.battle_id.0;
    let (status, headers, bytes) = get(&rig, &format!("/api/battles/{battle_id}/replay")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["x-rule-version"], RULE_VERSION.to_string().as_str());
    assert_eq!(
        headers["x-format-version"],
        REPLAY_FORMAT_VERSION.to_string().as_str()
    );
    assert_eq!(headers["x-rule-outdated"], "false");
    let replay = decode_replay(&bytes).unwrap();
    assert_eq!(replay.start.battle_id, report.end.battle_id);
    assert_eq!(replay.deltas.len(), frames.len());
    // 키프레임은 틱 0 과 25틱마다.
    let key_ticks: Vec<u32> = replay.keyframes.iter().map(|k| k.tick).collect();
    assert_eq!(key_ticks[0], 0);
    assert!(
        key_ticks[1..]
            .iter()
            .all(|t| t % REPLAY_KEYFRAME_INTERVAL == 0)
    );
    // 델타를 적용한 상태가 원래 프레임 열과 같다.
    let restored = restore(&replay);
    let slots: HashMap<EntityId, u32> = replay
        .start
        .units
        .iter()
        .enumerate()
        .map(|(slot, unit)| (unit.id, slot as u32))
        .collect();
    for frame in &frames {
        let at = &restored[frame.tick as usize];
        for unit in &frame.units {
            let slot = slots[&unit.id];
            let scaled = |v: f64| (v * 100.0).round() as i32;
            assert_eq!(
                at[&slot],
                (
                    scaled(unit.pos[0]),
                    scaled(unit.pos[1]),
                    unit.hp,
                    unit.mp,
                    unit.state.code()
                ),
                "틱 {} 슬롯 {slot}",
                frame.tick
            );
        }
    }
    // 목록에도 나온다.
    let (status, _, body) = get(&rig, &format!("/api/characters/{}/battles", player.0)).await;
    assert_eq!(status, StatusCode::OK);
    let list: BattleRecordList = serde_json::from_slice(&body).unwrap();
    assert_eq!(list.battles.len(), 1);
    assert_eq!(list.battles[0].battle_id, report.end.battle_id);
    assert!(!list.battles[0].rule_outdated);
    assert_eq!(list.current_rule_version, RULE_VERSION);
}

#[tokio::test(start_paused = true)]
async fn the_replay_reproduces_the_original_bit_for_bit_under_the_same_rule_version() {
    let mut rig = rig();
    let (_, report, _) = play(&mut rig, 9).await;
    let records = rig.app.records();
    let id = report.end.battle_id.0;
    let (_, payload) = records
        .battle_record(DEV_WORLD_ID, id)
        .await
        .unwrap()
        .unwrap();
    let seed_log = records
        .battle_seed_log(DEV_WORLD_ID, id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(verify(&seed_log, &payload).unwrap(), Verdict::Identical);
    // 틀어진 저장본은 알아챈다.
    let mut tampered = decode_replay(&payload).unwrap();
    tampered.deltas[0].tick += 1;
    let tampered = encode_replay(&tampered).unwrap();
    assert_eq!(verify(&seed_log, &tampered).unwrap(), Verdict::Diverged);
}

#[tokio::test(start_paused = true)]
async fn a_record_from_an_older_rule_version_says_so() {
    let mut rig = rig();
    let (player, report, _) = play(&mut rig, 9).await;
    let id = report.end.battle_id.0;
    let records = rig.app.records();
    let (mut meta, payload) = records
        .battle_record(DEV_WORLD_ID, id)
        .await
        .unwrap()
        .unwrap();
    let mut log: SeedLog = decode_seed_log(
        &records
            .battle_seed_log(DEV_WORLD_ID, id)
            .await
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    // 옛 규칙 버전으로 찍힌 기록처럼 덮어쓴다.
    meta.rule_version = UNSUPPORTED_RULE_VERSION;
    log.rule_version = UNSUPPORTED_RULE_VERSION;
    let old = BattleRecord {
        meta,
        payload: payload.clone(),
        seed_log: encode_seed_log(&log).unwrap(),
    };
    let limits = RetentionLimits {
        normal: 20,
        protected: 10,
    };
    records
        .save_battle_record(DEV_WORLD_ID, &old, limits)
        .await
        .unwrap();
    let (_, headers, _) = get(&rig, &format!("/api/battles/{id}/replay")).await;
    assert_eq!(headers["x-rule-outdated"], "true");
    assert_eq!(
        headers["x-rule-version"],
        (UNSUPPORTED_RULE_VERSION).to_string().as_str()
    );
    assert_eq!(
        headers["x-current-rule-version"],
        RULE_VERSION.to_string().as_str()
    );
    let (_, _, body) = get(&rig, &format!("/api/characters/{}/battles", player.0)).await;
    let list: BattleRecordList = serde_json::from_slice(&body).unwrap();
    assert!(list.battles[0].rule_outdated);
    // 다시 돌려 확인하는 쪽도 "버전이 바뀌었다" 고 말하고 같다고 우기지 않는다.
    assert_eq!(
        verify(&old.seed_log, &payload).unwrap(),
        Verdict::RuleVersionChanged {
            recorded: UNSUPPORTED_RULE_VERSION,
            current: RULE_VERSION
        }
    );
}

#[tokio::test(start_paused = true)]
async fn only_the_own_character_can_read_records_and_the_seed_never_leaves() {
    let mut rig = rig();
    let (player, report, _) = play(&mut rig, 9).await;
    let id = report.end.battle_id.0;
    let (status, _, _) = get(&rig, &format!("/api/characters/{}/battles", player.0 + 1)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, _) = get(&rig, "/api/battles/999/replay").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // 다른 캐릭터의 기록은 없는 것처럼 404.
    let (mut meta, payload) = rig
        .app
        .records()
        .battle_record(DEV_WORLD_ID, id)
        .await
        .unwrap()
        .unwrap();
    meta.battle_id = 500;
    meta.character_id = player.0 + 1;
    let other = BattleRecord {
        meta,
        payload,
        seed_log: Vec::new(),
    };
    let limits = RetentionLimits {
        normal: 20,
        protected: 10,
    };
    rig.app
        .records()
        .save_battle_record(DEV_WORLD_ID, &other, limits)
        .await
        .unwrap();
    let (status, _, _) = get(&rig, "/api/battles/500/replay").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // 재생 본문에는 시드·명령 로그 칸이 없다.
    let (_, _, bytes) = get(&rig, &format!("/api/battles/{id}/replay")).await;
    let json: serde_json::Value =
        serde_json::from_slice(&zstd::decode_all(&bytes[..]).unwrap()).unwrap();
    let mut keys: Vec<&String> = json.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["deltas", "keyframes", "start"]);
}

#[tokio::test(start_paused = true)]
async fn a_failed_save_does_not_change_the_battle_result() {
    let mut ok = rig();
    let (_, good, _) = play(&mut ok, 9).await;
    let mut broken = rig();
    broken.app = broken.app.clone().with_records(Arc::new(Failing));
    let (_, bad, _) = play(&mut broken, 9).await;
    assert!(good.end.replay_available);
    assert!(!bad.end.replay_available);
    assert_eq!(bad.end.result, good.end.result);
    assert_eq!(bad.end.tick, good.end.tick);
}

#[tokio::test(start_paused = true)]
async fn verify_stored_reads_the_record_by_id_and_reports_missing_ones() {
    let mut rig = rig();
    let (_, report, _) = play(&mut rig, 9).await;
    let records = rig.app.records();
    let id = report.end.battle_id.0;
    assert_eq!(
        verify_stored(records.as_ref(), DEV_WORLD_ID, id)
            .await
            .unwrap(),
        Some(Verdict::Identical)
    );
    assert_eq!(
        verify_stored(records.as_ref(), DEV_WORLD_ID, id + 999)
            .await
            .unwrap(),
        None
    );
}

#[tokio::test(start_paused = true)]
async fn a_record_over_the_limit_is_thinned_stored_and_still_verifies() {
    let mut rig = rig();
    let (player, report, _) = play(&mut rig, 9).await;
    let id = report.end.battle_id.0;
    let records = rig.app.records();
    let (_, full_payload) = records
        .battle_record(DEV_WORLD_ID, id)
        .await
        .unwrap()
        .unwrap();
    let seed_log = records
        .battle_seed_log(DEV_WORLD_ID, id)
        .await
        .unwrap()
        .unwrap();
    let full = decode_replay(&full_payload).unwrap();
    let log = decode_seed_log(&seed_log).unwrap();

    // 같은 전투를 상한을 조금 낮춰 다른 저장소에 다시 저장한다.
    let store = MemoryBattleRecords::new();
    let finished = Finished {
        world_id: DEV_WORLD_ID.to_owned(),
        ended_at_ms: 1,
        rule_version: log.rule_version,
        setup: setup_for(player, 9),
        commands: log.commands,
        replay: full.clone(),
        end: report.end.clone(),
        place: None,
    };
    let limit = full_payload.len() - 1;
    assert!(save_within(&store, finished, limit).await);
    let (meta, payload) = store
        .battle_record(DEV_WORLD_ID, id)
        .await
        .unwrap()
        .unwrap();
    assert!(payload.len() <= limit, "상한 안으로 줄었다");
    assert_eq!(meta.size_bytes as usize, payload.len());
    assert_eq!(meta.format_version, REPLAY_FORMAT_VERSION);

    // 읽으면 같은 형식이고, 위치 말고는 틱마다 같고, 마지막 틱은 완전히 같다.
    let thinned = decode_replay(&payload).unwrap();
    assert_eq!(thinned.keyframes, full.keyframes);
    assert_eq!(thinned.deltas.len(), full.deltas.len());
    let (a, b) = (restore(&full), restore(&thinned));
    assert_eq!(a.last(), b.last());
    for (tick, (sharp, rough)) in a.iter().zip(&b).enumerate() {
        for (slot, (_, _, hp, mp, state)) in sharp {
            let (_, _, rough_hp, rough_mp, rough_state) = rough[slot];
            assert_eq!(
                (*hp, *mp, *state),
                (rough_hp, rough_mp, rough_state),
                "틱 {tick}"
            );
        }
    }
    let seed = store
        .battle_seed_log(DEV_WORLD_ID, id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(verify(&seed, &payload).unwrap(), Verdict::Identical);

    // 솎아도 상한을 못 맞추면 지금처럼 저장하지 않는다.
    let none = MemoryBattleRecords::new();
    let again = Finished {
        world_id: DEV_WORLD_ID.to_owned(),
        ended_at_ms: 1,
        rule_version: 1,
        setup: setup_for(player, 9),
        commands: Vec::new(),
        replay: full,
        end: report.end,
        place: None,
    };
    assert!(!save_within(&none, again, 10).await);
    assert!(
        none.battle_record(DEV_WORLD_ID, id)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test(start_paused = true)]
async fn a_version_16_record_replays_with_its_own_formulas() {
    let mut rig = rig();
    let (_, report, _) = play(&mut rig, 9).await;
    let id = report.end.battle_id.0;
    let records = rig.app.records();
    let mut log: SeedLog = decode_seed_log(
        &records
            .battle_seed_log(DEV_WORLD_ID, id)
            .await
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    // 16 판 전투를 그 버전으로 돌려 저장한 것처럼 만든다: 옛 식으로 다시 돌리면 같다.
    log.rule_version = LEGACY_RULE_VERSION;
    log.setup.config.rule_version = LEGACY_RULE_VERSION;
    let payload = encode_replay(&resimulate(log.clone()).unwrap()).unwrap();
    assert_eq!(
        verify(&encode_seed_log(&log).unwrap(), &payload).unwrap(),
        Verdict::Identical
    );
    // 버전 표식이 16 으로 읽히는 옛 기록(설정에 버전 없음)도 같은 길이다.
    let mut value = serde_json::to_value(&log).unwrap();
    value["setup"]["config"]
        .as_object_mut()
        .unwrap()
        .remove("rule_version");
    let legacy: SeedLog = serde_json::from_value(value).unwrap();
    assert_eq!(legacy.setup.config.rule_version, LEGACY_RULE_VERSION);
    assert_eq!(
        verify(&encode_seed_log(&legacy).unwrap(), &payload).unwrap(),
        Verdict::Identical
    );
}

#[tokio::test(start_paused = true)]
async fn a_version_17_record_replays_with_its_own_rules() {
    let mut rig = rig();
    let (_, report, _) = play(&mut rig, 9).await;
    let id = report.end.battle_id.0;
    let mut log: SeedLog = decode_seed_log(
        &rig.app
            .records()
            .battle_seed_log(DEV_WORLD_ID, id)
            .await
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    // 17 판은 능력치 전투 입력(`UnitCombat`)을 몰랐으므로, 있어도 무시하고 17 의 식으로 돌린다.
    log.rule_version = 17;
    log.setup.config.rule_version = 17;
    let payload = encode_replay(&resimulate(log.clone()).unwrap()).unwrap();
    assert_eq!(
        verify(&encode_seed_log(&log).unwrap(), &payload).unwrap(),
        Verdict::Identical
    );
}
