//! 예시 JSON 픽스처(`fixtures/battle/`, 클라이언트 목과 공유)가 파싱·재직렬화되는지 확인한다.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::battle::*;
use crate::event::{EventBody, WorldEvent};
use crate::item::WeaponType;

fn roundtrip<T: Serialize + DeserializeOwned>(raw: &str) -> T {
    let json: Value = serde_json::from_str(raw).unwrap();
    let parsed: T = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(serde_json::to_value(&parsed).unwrap(), json);
    parsed
}

#[test]
fn started_and_ended_events_roundtrip_as_world_events() {
    let started: WorldEvent = roundtrip(include_str!(
        "../../../fixtures/battle/battle_started_event.json"
    ));
    assert!(matches!(started.body, EventBody::BattleStarted(_)));
    let ended: WorldEvent = roundtrip(include_str!(
        "../../../fixtures/battle/battle_ended_event.json"
    ));
    assert!(matches!(ended.body, EventBody::BattleEnded(_)));
}

#[test]
fn frame_has_no_world_sequence_fields() {
    let raw = include_str!("../../../fixtures/battle/battle_frame.json");
    let message: BattleMessage = roundtrip(raw);
    let BattleMessage::BattleFrame(frame) = message else {
        panic!("battle_frame 이어야 한다");
    };
    assert_eq!(frame.tick, 12);
    let json: Value = serde_json::from_str(raw).unwrap();
    assert!(json.get("seq").is_none() && json.get("state_version").is_none());
}

#[test]
fn snapshot_roundtrips() {
    let message: BattleMessage = roundtrip(include_str!(
        "../../../fixtures/battle/battle_snapshot.json"
    ));
    assert!(matches!(message, BattleMessage::BattleSnapshot(_)));
}

#[test]
fn every_input_fixture_roundtrips() {
    let raws = [
        include_str!("../../../fixtures/battle/input_move_unit.json"),
        include_str!("../../../fixtures/battle/input_use_skill.json"),
        include_str!("../../../fixtures/battle/input_tame.json"),
        include_str!("../../../fixtures/battle/input_set_auto.json"),
    ];
    for raw in raws {
        let request: BattleActionRequest = roundtrip(raw);
        assert_eq!(request.battle_id, BattleId(7));
    }
}

#[test]
fn response_fixtures_roundtrip() {
    let accepted: BattleActionResponse = roundtrip(include_str!(
        "../../../fixtures/battle/response_accepted.json"
    ));
    assert!(matches!(accepted, BattleActionResponse::Accepted(a) if a.applied_tick == 13));
    let rejected: BattleActionResponse = roundtrip(include_str!(
        "../../../fixtures/battle/response_rejected.json"
    ));
    assert!(matches!(rejected, BattleActionResponse::Rejected(e) if e.http_status() == 422));
}

#[test]
fn defeat_fled_and_draw_results_roundtrip() {
    for json in [
        r#"{"type":"defeat","hp_recovery_ratio":0.25,"experience_loss_ratio":0.1,"injured_units":[3]}"#,
        r#"{"type":"fled"}"#,
        r#"{"type":"draw"}"#,
    ] {
        let _: BattleResult = roundtrip(json);
    }
}

#[test]
fn ended_event_with_unit_records_roundtrips() {
    let ended: WorldEvent = roundtrip(include_str!(
        "../../../fixtures/battle/battle_ended_with_records_event.json"
    ));
    let EventBody::BattleEnded(info) = ended.body else {
        panic!("battle_ended expected");
    };
    assert_eq!(info.unit_records.len(), 3);
    assert_eq!(info.unit_records[1].withdrawn_tick, Some(17));
    assert_eq!(info.unit_records[0].withdrawn_tick, None);
}

#[test]
fn a_fleeing_unit_frame_parses_and_old_frames_stay_valid() {
    let message: BattleMessage = roundtrip(include_str!(
        "../../../fixtures/battle/battle_frame_fleeing.json"
    ));
    let BattleMessage::BattleFrame(frame) = message else {
        panic!("battle_frame 이어야 한다");
    };
    assert_eq!(frame.units[1].state, UnitState::Fleeing);
    // 도주 상태가 없는 기존 프레임·결과 픽스처 모양은 그대로 파싱된다.
    let _: BattleMessage = roundtrip(include_str!("../../../fixtures/battle/battle_frame.json"));
}

#[test]
fn appearance_is_optional_and_an_old_event_without_it_still_parses() {
    let started: WorldEvent = roundtrip(include_str!(
        "../../../fixtures/battle/battle_started_with_appearance_event.json"
    ));
    let EventBody::BattleStarted(info) = started.body else {
        panic!("battle_started 이어야 한다");
    };
    let player = info.units[0].appearance.as_ref().unwrap();
    assert_eq!(player.weapon_type, Some(WeaponType::Bow));
    assert_eq!(
        info.units[1].appearance.as_ref().unwrap().mercenary,
        Some(true)
    );
    // `appearance` 가 없는 예전 이벤트도 그대로 읽힌다.
    let old: WorldEvent = roundtrip(include_str!(
        "../../../fixtures/battle/battle_started_event.json"
    ));
    let EventBody::BattleStarted(info) = old.body else {
        panic!("battle_started 이어야 한다");
    };
    assert!(info.units.iter().all(|unit| unit.appearance.is_none()));
    assert_eq!(crate::PROTOCOL_VERSION, 1);
}

#[test]
fn tamed_growth_fields_are_optional_and_skill_use_is_a_frame_event() {
    let started: WorldEvent = roundtrip(include_str!(
        "../../../fixtures/battle/battle_started_with_tamed_growth_event.json"
    ));
    let EventBody::BattleStarted(info) = started.body else {
        panic!("battle_started 이어야 한다");
    };
    assert_eq!(info.units[1].level, Some(3));
    assert_eq!(info.units[1].skills[0].id, "pack_hunt");
    assert!(info.units[0].level.is_none() && info.units[0].skills.is_empty());
    let message: BattleMessage = roundtrip(include_str!(
        "../../../fixtures/battle/battle_frame_unit_skill_used.json"
    ));
    let BattleMessage::BattleFrame(frame) = message else {
        panic!("battle_frame 이어야 한다");
    };
    assert!(matches!(
        &frame.events[0],
        FrameEvent::UnitSkillUsed { unit, skill, tick: 20, .. } if unit.0 == 9 && skill == "pack_hunt"
    ));
}
