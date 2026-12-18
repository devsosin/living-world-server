//! `fixtures/stats/`: 스탯·능력치 구성·`allocate_stat` 계약 (design/33, SRV-185). 클라이언트 목과 공유한다.
//! 접두사가 타입을 정한다: `action_` 요청, `event_` 이벤트, `rejected_` 거절, `character_` 스냅샷 `character`, `allocation_` 배분 미리보기 본문.

use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::action::{ActionId, ActionRequest, ActionResponse};
use crate::allocation_preview::AllocationPreview;
use crate::event::{EventKind, WorldEvent};
use crate::snapshot::CharacterView;
use crate::squad::UnitView;

fn files() -> Vec<(String, Value)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/stats");
    let mut paths: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            let value = serde_json::from_str(&fs::read_to_string(&path).unwrap())
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            (name, value)
        })
        .collect()
}

fn roundtrip<T: Serialize + DeserializeOwned>(name: &str, value: &Value) {
    let parsed: T = serde_json::from_value(value.clone()).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(&serde_json::to_value(&parsed).unwrap(), value, "{name}");
}

#[test]
fn every_stats_fixture_roundtrips_as_its_contract_type() {
    let mut names = Vec::new();
    for (name, value) in files() {
        match name.split('_').next().unwrap() {
            "action" => roundtrip::<ActionRequest>(&name, &value),
            "event" => roundtrip::<WorldEvent>(&name, &value),
            "rejected" => roundtrip::<ActionResponse>(&name, &value),
            "character" => roundtrip::<CharacterView>(&name, &value),
            "allocation" => roundtrip::<AllocationPreview>(&name, &value),
            "unit" => roundtrip::<UnitView>(&name, &value),
            other => panic!("분류되지 않은 fixture: {other}"),
        }
        names.push(name);
    }
    assert_eq!(names.len(), 18, "{names:?}");
}

#[test]
fn the_fixtures_name_the_new_action_events_and_codes() {
    let all = files();
    let find = |name: &str| all.iter().find(|(n, _)| n == name).unwrap().1.clone();
    let request: ActionRequest = serde_json::from_value(find("action_allocate_stat")).unwrap();
    assert_eq!(request.action_id, ActionId::AllocateStat);
    assert_eq!(request.amount, None, "배분은 1포인트씩이라 amount 가 없다");
    let unit_request: ActionRequest =
        serde_json::from_value(find("action_allocate_unit_stat")).unwrap();
    assert_eq!(unit_request.action_id, ActionId::AllocateUnitStat);
    assert_eq!(unit_request.choice_id.as_deref(), Some("vit"));
    assert_eq!(unit_request.amount, None);
    let dummy: ActionRequest = serde_json::from_value(find("action_train_dummy")).unwrap();
    assert_eq!(dummy.action_id, ActionId::TrainDummy);
    let start: ActionRequest = serde_json::from_value(find("action_start_training")).unwrap();
    assert_eq!(start.action_id, ActionId::StartTraining);
    for (file, kind) in [
        ("event_stat_points_gained", EventKind::StatPointsGained),
        ("event_stat_allocated", EventKind::StatAllocated),
        ("event_unit_stat_allocated", EventKind::UnitStatAllocated),
        ("event_passive_level_up", EventKind::PassiveLevelUp),
        ("event_stat_trained", EventKind::StatTrained),
        ("event_training_progress", EventKind::TrainingProgress),
        (
            "event_training_window_closed",
            EventKind::TrainingWindowClosed,
        ),
        (
            "event_leadership_tier_changed",
            EventKind::LeadershipTierChanged,
        ),
    ] {
        let event: WorldEvent = serde_json::from_value(find(file)).unwrap();
        assert_eq!(event.body.kind(), kind);
    }
    for (file, code) in [
        ("rejected_no_unspent_points", "NO_UNSPENT_POINTS"),
        ("rejected_in_battle", "IN_BATTLE"),
        ("rejected_unit_stat_capped", "INVALID_ACTION"),
    ] {
        let ActionResponse::Rejected(error) = serde_json::from_value(find(file)).unwrap() else {
            panic!("{file}");
        };
        assert_eq!(serde_json::to_value(error.code).unwrap(), Value::from(code));
        assert_eq!(error.http_status(), 422);
    }
}

#[test]
fn the_character_fixture_parts_add_up_and_stats_are_four() {
    let view: CharacterView = serde_json::from_value(
        files()
            .into_iter()
            .find(|(n, _)| n == "character_stats")
            .unwrap()
            .1,
    )
    .unwrap();
    assert_eq!(view.base_stats.len(), 4);
    for stat in &view.base_stats {
        // 수련 몫은 합계에만 들어간다: 구성 합은 합계를 넘지 못한다.
        assert!(stat.total >= stat.base + stat.growth + stat.allocated);
    }
    assert_eq!(view.attributes.len(), 6);
    for attribute in &view.attributes {
        let sum: i64 = attribute.parts.iter().map(|p| p.value).sum();
        assert_eq!(sum, i64::from(attribute.value), "{:?}", attribute.id);
    }
    assert_eq!(view.unspent_points, 3);
    assert_eq!(view.passives.len(), 6);
    assert!(view.passives.iter().all(|p| p.level >= 1 && p.level <= 5));
}

/// 수련·단련의 진행은 스냅샷에 숫자로 나오지 않는다 (design/33 가시성 목록): 수련 몫·카운터·다음 단계 값 없음.
#[test]
fn the_snapshot_and_the_training_event_carry_no_progress_numbers() {
    let all = files();
    let find = |name: &str| all.iter().find(|(n, _)| n == name).unwrap().1.clone();
    let view: CharacterView = serde_json::from_value(find("character_stats")).unwrap();
    let json = serde_json::to_value(&view).unwrap();
    for stat in json["base_stats"].as_array().unwrap() {
        let mut keys: Vec<&String> = stat.as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(keys, ["allocated", "base", "growth", "id", "total"]);
    }
    for passive in json["passives"].as_array().unwrap() {
        let mut keys: Vec<&String> = passive.as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(keys, ["id", "level", "phrase"]);
    }
    let event = find("event_stat_trained");
    let mut keys: Vec<&String> = event["payload"].as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["changes", "stat", "total"]);
}
