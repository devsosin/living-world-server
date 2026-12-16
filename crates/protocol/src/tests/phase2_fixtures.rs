//! `fixtures/phase2/` 의 모든 파일이 계약 타입으로 읽히고 그대로 다시 직렬화되는지 확인한다 (클라이언트 목과 공유).
//!
//! 파일 이름 접두사가 타입을 정한다. 접두사가 없는 파일은 실패하므로 새 fixture 는 여기에 등록해야 한다.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::action::{ActionId, ActionRequest, ActionResponse};
use crate::error::ErrorCode;
use crate::event::{EventKind, WorldEvent};
use crate::explore::{DiscoveredPlace, DungeonEntrance, DungeonView, PlacesView};
use crate::item::PendingLoot;
use crate::snapshot::{Catalog, CharacterView};
use crate::squad::ArmyView;
use crate::trade::{ShopView, TavernView};

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/phase2")
}

fn fixtures() -> Vec<(String, Value)> {
    let mut files: Vec<_> = fs::read_dir(fixture_dir())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|path| {
            let raw = fs::read_to_string(&path).unwrap();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let value = serde_json::from_str(&raw).unwrap_or_else(|e| panic!("{name}: {e}"));
            (name, value)
        })
        .collect()
}

/// 타입으로 읽고 다시 직렬화한 값이 원본 JSON 과 같아야 한다.
fn roundtrip<T: Serialize + DeserializeOwned>(name: &str, value: &Value) {
    let parsed: T = serde_json::from_value(value.clone()).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(&serde_json::to_value(&parsed).unwrap(), value, "{name}");
}

#[test]
fn every_phase2_fixture_roundtrips_as_its_contract_type() {
    for (name, value) in fixtures() {
        let stem = name.trim_end_matches(".json");
        match stem {
            _ if stem.starts_with("action_") => roundtrip::<ActionRequest>(&name, &value),
            _ if stem.starts_with("event_") => roundtrip::<WorldEvent>(&name, &value),
            _ if stem.starts_with("rejected_") => roundtrip::<ActionResponse>(&name, &value),
            _ if stem.starts_with("character_") => roundtrip::<CharacterView>(&name, &value),
            "catalog" | "catalog_unit_skills" | "catalog_unit_traits" => {
                roundtrip::<Catalog>(&name, &value)
            }
            "pending_loot" => roundtrip::<Vec<PendingLoot>>(&name, &value),
            "places" => roundtrip::<PlacesView>(&name, &value),
            "dungeon_active" | "dungeon_retry_room" => roundtrip::<DungeonView>(&name, &value),
            "dungeon_entrances" => roundtrip::<Vec<DungeonEntrance>>(&name, &value),
            "shop" => roundtrip::<ShopView>(&name, &value),
            "tavern" => roundtrip::<TavernView>(&name, &value),
            "army" | "army_tamed_units" | "army_variants" => roundtrip::<ArmyView>(&name, &value),
            other => panic!("분류되지 않은 fixture: {other}"),
        }
    }
}
/// PHASE 2 가 새로 만든 행동·이벤트 종류·오류 코드 이름 (JSON 따옴표 포함).
fn expected_names() -> [BTreeSet<String>; 3] {
    let quote =
        |names: &[&str]| -> BTreeSet<String> { names.iter().map(|n| format!("\"{n}\"")).collect() };
    let new_actions = quote(&[
        "equip_item",
        "unequip_item",
        "use_item",
        "discard_item",
        "claim_loot",
        "choose_starting_weapon",
        "choose_class",
        "advance_class",
        "investigate_sign",
        "enter_dungeon",
        "choose_room",
        "resolve_trap",
        "use_rest_room",
        "leave_dungeon",
        "buy_item",
        "sell_item",
        "sell_bulk",
        "recruit_mercenary",
        "dismiss_unit",
        "feed_unit",
    ]);
    let new_kinds = quote(&[
        "item_gained",
        "loot_pending",
        "loot_discarded",
        "equipment_changed",
        "item_used",
        "skill_discovered",
        "skill_seen",
        "skill_learned",
        "skill_mastery_up",
        "weapon_proficiency_up",
        "starting_weapon_chosen",
        "class_chosen",
        "class_advanced",
        "trail_progressed",
        "place_discovered",
        "dungeon_entered",
        "dungeon_room_entered",
        "dungeon_room_resolved",
        "dungeon_cleared",
        "dungeon_failed",
        "dungeon_left",
        "shop_traded",
        "upkeep_settled",
        "unit_morale_changed",
        "unit_deserted",
        "unit_recruited",
        "unit_dismissed",
        "unit_xp_gained",
        "unit_level_up",
        "unit_skill_unlocked",
        "bond_changed",
    ]);
    let new_codes = quote(&[
        "BAG_FULL",
        "ITEM_NOT_FOUND",
        "LEVEL_TOO_LOW",
        "SLOT_MISMATCH",
        "NOT_ENOUGH_GOLD",
        "NOT_AT_SHOP",
        "NOT_AT_TAVERN",
        "NOTHING_TO_INVESTIGATE",
        "DUNGEON_COOLDOWN",
        "ALREADY_IN_DUNGEON",
        "NOT_IN_DUNGEON",
        "ROOM_NOT_AVAILABLE",
        "STARTING_WEAPON_ALREADY_CHOSEN",
        "SKILL_REQUIREMENT_NOT_MET",
        "CLASS_REQUIREMENT_NOT_MET",
    ]);
    [new_actions, new_kinds, new_codes]
}

#[test]
fn fixtures_cover_every_new_action_event_and_error_code() {
    let mut actions = BTreeSet::new();
    let mut kinds = BTreeSet::new();
    let mut codes = BTreeSet::new();
    for (name, value) in fixtures() {
        if name.starts_with("action_") {
            let request: ActionRequest = serde_json::from_value(value).unwrap();
            actions.insert(serde_json::to_string(&request.action_id).unwrap());
        } else if name.starts_with("event_") {
            let event: WorldEvent = serde_json::from_value(value).unwrap();
            kinds.insert(serde_json::to_string(&event.body.kind()).unwrap());
        } else if name.starts_with("rejected_") {
            let ActionResponse::Rejected(error) = serde_json::from_value(value).unwrap() else {
                panic!("{name}: rejected 여야 한다");
            };
            assert_eq!(error.http_status(), error.code.http_status());
            codes.insert(serde_json::to_string(&error.code).unwrap());
        }
    }
    let [new_actions, new_kinds, new_codes] = expected_names();
    assert!(
        new_actions.is_subset(&actions),
        "누락: {:?}",
        new_actions.difference(&actions)
    );
    assert!(
        new_kinds.is_subset(&kinds),
        "누락: {:?}",
        new_kinds.difference(&kinds)
    );
    assert!(
        new_codes.is_subset(&codes),
        "누락: {:?}",
        new_codes.difference(&codes)
    );
    // 직렬화 이름이 실제 열거형과 같은지(오타 방지)도 위 roundtrip 이 확인한다.
    let _ = (
        ActionId::EquipItem,
        EventKind::ItemGained,
        ErrorCode::BagFull,
    );
}

/// D-035: 미발견 스킬의 정보(발견 조건·임계 횟수)를 담는 필드가 fixture 어디에도 없다.
#[test]
fn fixtures_never_carry_skill_discovery_conditions() {
    for (name, value) in fixtures() {
        let text = value.to_string();
        for banned in [
            "discoveries",
            "discovery",
            "threshold",
            "unlock",
            "counter",
            "locked_skills",
        ] {
            let key = format!("\"{banned}\"");
            assert!(!text.contains(&key), "{name}: `{banned}` 키는 계약에 없다");
        }
    }
}

/// `place_discovered` 의 장소 값은 `places.discovered_places[]` 와 같은 타입이다.
#[test]
fn place_discovered_event_shares_the_place_type() {
    let value = fixtures()
        .into_iter()
        .find(|(n, _)| n == "event_place_discovered.json")
        .unwrap()
        .1;
    let place = value["payload"]["place"].clone();
    let _: DiscoveredPlace = serde_json::from_value(place).unwrap();
}
