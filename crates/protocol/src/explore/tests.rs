use serde_json::json;

use super::*;

#[test]
fn places_default_to_empty_lists() {
    let places: PlacesView = serde_json::from_value(json!({})).unwrap();
    assert!(places.discovered_places.is_empty() && places.trails.is_empty());
}

#[test]
fn unknown_room_kind_is_a_choice_value() {
    let choice: RoomChoice =
        serde_json::from_value(json!({ "room_id": "r3", "kind": "unknown", "label": "기척" }))
            .unwrap();
    assert_eq!(choice.kind, RoomKind::Unknown);
}

#[test]
fn entrance_without_cooldown_omits_the_field() {
    let entrance = DungeonEntrance {
        dungeon_id: crate::DungeonId::new("abandoned_mine"),
        name: "폐광".into(),
        recommended_level: 2,
        cooldown_until_seconds: None,
    };
    assert!(
        serde_json::to_value(entrance)
            .unwrap()
            .get("cooldown_until_seconds")
            .is_none()
    );
}
