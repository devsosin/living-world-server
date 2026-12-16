use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::*;
use crate::event::{EventBody, EventKind, WorldEvent};
use crate::snapshot::NearbyView;

fn roundtrip<T: Serialize + DeserializeOwned>(raw: &str) -> T {
    let value: Value = serde_json::from_str(raw).unwrap();
    let parsed: T = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(&parsed).unwrap(), value);
    parsed
}

#[test]
fn special_action_fixtures_roundtrip() {
    let reached: Vec<SpecialAction> = roundtrip(include_str!(
        "../../fixtures/discovery/special_actions_trail_reached.json"
    ));
    assert_eq!(reached[0].action_id, ActionId::InvestigateSign);
    let entrance: Vec<SpecialAction> = roundtrip(include_str!(
        "../../fixtures/discovery/special_actions_entrance_arrived.json"
    ));
    assert_eq!(entrance[0].action_id, ActionId::EnterDungeon);
    let hidden: Vec<SpecialAction> = roundtrip(include_str!(
        "../../fixtures/discovery/special_actions_hidden.json"
    ));
    assert_eq!(hidden[0].kind, SpecialActionKind::Hidden);
}

#[test]
fn unknown_special_action_kind_is_not_rejected() {
    let action: SpecialAction = serde_json::from_value(json!({
        "id": "sa_x", "kind": "from_the_future", "label": "?", "action_id": "rest"
    }))
    .unwrap();
    assert_eq!(action.kind, SpecialActionKind::Unknown);
}

#[test]
fn exploration_hint_never_carries_gauge_values() {
    for raw in [
        include_str!("../../fixtures/discovery/exploration_hint_step1.json"),
        include_str!("../../fixtures/discovery/exploration_hint_step2.json"),
    ] {
        let view: ExplorationView = roundtrip(raw);
        let text = serde_json::to_string(&view).unwrap();
        for banned in ["gauge", "value", "threshold", "progress", "look"] {
            assert!(!text.contains(banned), "{banned}");
        }
    }
    let step2: ExplorationView = serde_json::from_str(include_str!(
        "../../fixtures/discovery/exploration_hint_step2.json"
    ))
    .unwrap();
    assert_eq!(step2.hint.unwrap().bearing, Some(Bearing::Ne));
}

#[test]
fn discovery_events_roundtrip_with_their_kinds() {
    let hint: WorldEvent = roundtrip(include_str!(
        "../../fixtures/discovery/event_exploration_hint.json"
    ));
    assert_eq!(hint.body.kind(), EventKind::ExplorationHint);
    let offered: WorldEvent = roundtrip(include_str!(
        "../../fixtures/discovery/event_special_action_offered.json"
    ));
    assert!(matches!(
        offered.body,
        EventBody::SpecialActionOffered { .. }
    ));
}

#[test]
fn engageable_is_optional_and_false_by_default() {
    let view: NearbyView = roundtrip(include_str!(
        "../../fixtures/discovery/nearby_engageable.json"
    ));
    assert!(view.entries[0].engageable);
    assert!(!view.entries[1].engageable);
    let old: NearbyView =
        serde_json::from_str(include_str!("../../fixtures/nearby/nearby_view.json")).unwrap();
    assert!(old.entries.iter().all(|entry| !entry.engageable));
}

#[test]
fn no_look_around_names_exist_in_the_contract() {
    let id = serde_json::to_string(&ActionId::InvestigateSign).unwrap();
    assert!(!id.contains("look"));
    assert!(serde_json::from_value::<ActionId>(json!("look_around")).is_err());
    assert!(serde_json::from_value::<EventKind>(json!("looked_around")).is_err());
}
