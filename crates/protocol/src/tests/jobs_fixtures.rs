//! `fixtures/jobs/`: 용병·사병 직업 승급 `promote_unit`, 직업이 있는 유닛 스냅샷, 주점 후보의 희귀도·직업 (design/33, SRV-368).
//! 접두사가 타입을 정한다: `action_` 요청, `event_` 이벤트, `rejected_` 거절, `unit_` 유닛 스냅샷, `tavern_` 주점 스냅샷.

use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::action::{ActionId, ActionRequest, ActionResponse};
use crate::event::{EventKind, WorldEvent};
use crate::squad::UnitView;
use crate::trade::TavernView;

fn files() -> Vec<(String, Value)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/jobs");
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
fn every_job_fixture_roundtrips_as_its_contract_type() {
    let mut names = Vec::new();
    for (name, value) in files() {
        match name.split('_').next().unwrap() {
            "action" => roundtrip::<ActionRequest>(&name, &value),
            "event" => roundtrip::<WorldEvent>(&name, &value),
            "rejected" => roundtrip::<ActionResponse>(&name, &value),
            "unit" => roundtrip::<UnitView>(&name, &value),
            "tavern" => roundtrip::<TavernView>(&name, &value),
            other => panic!("분류되지 않은 fixture: {other}"),
        }
        names.push(name);
    }
    assert_eq!(names.len(), 8, "{names:?}");
}

#[test]
fn the_fixtures_name_the_action_event_and_codes() {
    let all = files();
    let find = |name: &str| all.iter().find(|(n, _)| n == name).unwrap().1.clone();
    let request: ActionRequest = serde_json::from_value(find("action_promote_unit")).unwrap();
    assert_eq!(request.action_id, ActionId::PromoteUnit);
    assert_eq!(request.target_id.as_deref(), Some("7"));
    let order: ActionRequest = serde_json::from_value(find("action_set_unit_skill_order")).unwrap();
    assert_eq!(order.action_id, ActionId::SetUnitSkillOrder);
    assert_eq!(order.skills, Some(vec!["fireball".to_owned()]));
    let event: WorldEvent = serde_json::from_value(find("event_unit_promoted")).unwrap();
    assert_eq!(event.body.kind(), EventKind::UnitPromoted);
    for (file, code) in [
        ("rejected_promote_level_too_low", "LEVEL_TOO_LOW"),
        (
            "rejected_promote_condition_unmet",
            "PROMOTE_CONDITION_UNMET",
        ),
        ("rejected_promote_rarity_cap", "INVALID_ACTION"),
    ] {
        let ActionResponse::Rejected(error) = serde_json::from_value(find(file)).unwrap() else {
            panic!("{file}");
        };
        assert_eq!(serde_json::to_value(error.code).unwrap(), Value::from(code));
        assert_eq!(error.http_status(), 422);
    }
}

#[test]
fn the_unit_fixture_has_a_flat_job_id_and_a_job_object_without_clashing() {
    let all = files();
    let value = &all
        .iter()
        .find(|(n, _)| n == "unit_view_with_job")
        .unwrap()
        .1;
    assert_eq!(value["job_id"], "sword_1");
    assert_eq!(value["job"]["id"], "sword_1");
    assert_eq!(value["job"]["next"]["job_id"], "sword_2");
    assert_eq!(value["service"]["battles_won"], 96);
    assert_eq!(value["job"]["next"]["progress"]["wins"]["required"], 150);
    let unit: UnitView = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(unit.unit.sheet.job.as_deref(), Some("sword_1"));
    assert!(unit.job.is_some());
}
