use living_world_domain::EntityId;
use living_world_domain::ids::{ItemId, LocationId, MonsterSpeciesId, RouteId};
use living_world_domain::time::{GameTime, Position};
use living_world_domain::unit::Tactic;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::*;
use crate::snapshot::Encounter;

fn envelope(body: EventBody) -> WorldEvent {
    WorldEvent {
        seq: crate::EventSeq(5),
        state_version: crate::StateVersion(1249),
        text: "서술".into(),
        staging: None,
        body,
    }
}

fn roundtrip(event: &WorldEvent) -> Value {
    let value = serde_json::to_value(event).unwrap();
    assert_eq!(
        &serde_json::from_value::<WorldEvent>(value.clone()).unwrap(),
        event
    );
    value
}

#[test]
fn envelope_has_seq_kind_payload_state_version() {
    let event = envelope(EventBody::MoveStarted {
        route: Some(RouteId::new("gate_forest")),
        from: Some(LocationId::new("gate")),
        to: Some(LocationId::new("north_forest")),
        path: None,
        started_at_seconds: GameTime(100),
        arrives_at_seconds: GameTime(1900),
        resumed: false,
        redirected: false,
    });
    assert_eq!(
        roundtrip(&event),
        json!({
            "seq": 5,
            "state_version": 1249,
            "text": "서술",
            "kind": "move_started",
            "payload": {
                "route": "gate_forest",
                "from": "gate",
                "to": "north_forest",
                "started_at_seconds": 100,
                "arrives_at_seconds": 1900
            }
        })
    );
}

#[test]
fn every_kind_roundtrips_and_matches_body() {
    let bodies = [
        (
            EventBody::MoveCompleted {
                location: Some(LocationId::new("north_forest")),
                point: None,
            },
            EventKind::MoveCompleted,
            "move_completed",
        ),
        (
            EventBody::MoveCancelled {
                position: Some(Position::StoppedOnRoute {
                    route: RouteId::new("gate_forest"),
                    from: LocationId::new("gate"),
                    to: LocationId::new("north_forest"),
                    traveled_seconds: 600,
                }),
                point: None,
            },
            EventKind::MoveCancelled,
            "move_cancelled",
        ),
        (
            EventBody::EncounterStarted {
                encounter: Encounter {
                    id: EntityId(9),
                    species: MonsterSpeciesId::new("wolf"),
                    name: "늑대".into(),
                    tameable: true,
                    count: 1,
                    depth: 0,
                    level: 1,
                },
                source: None,
                roamer_id: None,
                dungeon_room: None,
                npc: false,
                position: None,
                point: None,
            },
            EventKind::EncounterStarted,
            "encounter_started",
        ),
        (
            EventBody::StateChanged {
                cause: StateChangeCause::TacticSet {
                    tactic: Tactic::Retreat,
                },
            },
            EventKind::StateChanged,
            "state_changed",
        ),
        (
            EventBody::StateChanged {
                cause: StateChangeCause::FormationSet { cells: 3 },
            },
            EventKind::StateChanged,
            "state_changed",
        ),
        (
            EventBody::StateChanged {
                cause: StateChangeCause::Rested { hp: 30, mp: 10 },
            },
            EventKind::StateChanged,
            "state_changed",
        ),
        (
            EventBody::StateChanged {
                cause: StateChangeCause::UnitReleased {
                    unit_id: EntityId(3),
                },
            },
            EventKind::StateChanged,
            "state_changed",
        ),
    ];
    for (body, kind, name) in bodies {
        assert_eq!(body.kind(), kind);
        let value = roundtrip(&envelope(body));
        assert_eq!(value["kind"], name);
        assert_eq!(serde_json::to_value(kind).unwrap(), name);
    }
}

#[test]
fn unit_enlisted_carries_the_unit() {
    use living_world_domain::attributes::Attributes;
    use living_world_domain::unit::{Unit, UnitKind, UnitStatus};
    let stats = Attributes {
        max_hp: 20,
        max_mp: 0,
        attack: 5,
        defense: 2,
        accuracy: 3,
        evasion: 1,
    };
    let unit = Unit {
        id: EntityId(4),
        name: "늑대".into(),
        kind: UnitKind::CapturedMonster {
            species: MonsterSpeciesId::new("wolf"),
        },
        stats,
        hp: 20,
        status: UnitStatus::Ready,
        growth: Default::default(),
        upkeep: Default::default(),
        sheet: Default::default(),
    };
    let event = envelope(EventBody::UnitEnlisted { unit });
    assert_eq!(event.body.kind(), EventKind::UnitEnlisted);
    assert_eq!(roundtrip(&event)["payload"]["unit"]["id"], 4);
}

#[test]
fn tamed_pending_is_a_state_change_cause() {
    let event = envelope(EventBody::StateChanged {
        cause: StateChangeCause::TamedPending {
            unit_id: EntityId(50),
        },
    });
    let value = roundtrip(&event);
    assert_eq!(value["payload"]["cause"]["type"], "tamed_pending");
    assert_eq!(value["payload"]["cause"]["unit_id"], 50);
}

#[test]
fn pending_auto_released_is_its_own_cause() {
    let event = envelope(EventBody::StateChanged {
        cause: StateChangeCause::PendingAutoReleased {
            unit_id: EntityId(51),
        },
    });
    let value = roundtrip(&event);
    assert_eq!(value["payload"]["cause"]["type"], "pending_auto_released");
    assert_eq!(value["payload"]["cause"]["unit_id"], 51);
}

#[test]
fn move_cancelled_carries_the_stopped_position() {
    let event = envelope(EventBody::MoveCancelled {
        position: Some(Position::StoppedOnRoute {
            route: RouteId::new("gate_forest"),
            from: LocationId::new("gate"),
            to: LocationId::new("north_forest"),
            traveled_seconds: 600,
        }),
        point: None,
    });
    assert_eq!(
        roundtrip(&event)["payload"],
        json!({
            "position": {
                "type": "stopped_on_route",
                "route": "gate_forest",
                "from": "gate",
                "to": "north_forest",
                "traveled_seconds": 600
            }
        })
    );
}

fn roundtrip_raw<T: Serialize + DeserializeOwned>(raw: &str) -> T {
    let json: Value = serde_json::from_str(raw).unwrap();
    let parsed: T = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(serde_json::to_value(&parsed).unwrap(), json);
    parsed
}

#[test]
fn events_page_fixture_roundtrips_newest_first() {
    let page: EventsPage = roundtrip_raw(include_str!("../../../fixtures/events/events_page.json"));
    assert_eq!(page.events.len(), 2);
    assert!(page.events[0].seq > page.events[1].seq);
    assert_eq!(page.next_before_seq, Some(crate::EventSeq(22)));
}

#[test]
fn empty_events_page_has_a_null_cursor() {
    let page: EventsPage = roundtrip_raw(include_str!(
        "../../../fixtures/events/events_page_empty.json"
    ));
    assert!(page.events.is_empty());
    assert_eq!(page.next_before_seq, None);
}

#[test]
fn events_query_parses_from_a_query_string_shaped_value() {
    let query: EventsQuery = serde_json::from_value(json!({"limit": 20, "before_seq": 7})).unwrap();
    assert_eq!(query.limit, Some(20));
    assert_eq!(query.before_seq, Some(crate::EventSeq(7)));
    assert_eq!(
        serde_json::from_value::<EventsQuery>(json!({})).unwrap(),
        EventsQuery::default()
    );
}

#[test]
fn encounter_npc_and_item_rarity_are_optional_fields() {
    let encounter = |npc| EventBody::EncounterStarted {
        encounter: Encounter {
            id: EntityId(9),
            species: MonsterSpeciesId::new("wolf"),
            name: "늑대".into(),
            tameable: false,
            count: 1,
            depth: 0,
            level: 1,
        },
        source: None,
        roamer_id: None,
        dungeon_room: None,
        npc,
        position: None,
        point: None,
    };
    assert!(
        serde_json::to_value(encounter(false)).unwrap()["payload"]
            .get("npc")
            .is_none()
    );
    assert_eq!(
        serde_json::to_value(encounter(true)).unwrap()["payload"]["npc"],
        json!(true)
    );

    let gained = EventBody::ItemGained {
        item: ItemId::new("iron_sword"),
        count: 1,
        source: crate::ItemSource::Battle,
        rarity: Some(crate::ItemRarity::Rare),
    };
    let value = serde_json::to_value(&gained).unwrap();
    assert_eq!(value["payload"]["rarity"], json!("rare"));
    // 옛 페이로드(필드 없음)도 읽힌다.
    let old = json!({"kind": "item_gained", "payload": {"item": "iron_sword", "count": 1, "source": "battle"}});
    assert!(matches!(
        serde_json::from_value::<EventBody>(old).unwrap(),
        EventBody::ItemGained { rarity: None, .. }
    ));
}

#[test]
fn old_stat_trained_event_with_trained_count_still_decodes() {
    // SRV-468 이전에 저장된 이벤트: 합계 `total` 대신 수련 횟수 `trained` 가 들어 있다. 월드를 다시 읽을 때 죽으면 안 된다.
    let old =
        json!({"kind": "stat_trained", "payload": {"stat": "vit", "changes": [], "trained": 1}});
    assert!(matches!(
        serde_json::from_value::<EventBody>(old).unwrap(),
        EventBody::StatTrained { total: 1, .. }
    ));
}
