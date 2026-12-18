use living_world_domain::party::{Member, Party, PartyId, Presence};
use serde_json::{Value, json};

use super::*;

const ME: EntityId = EntityId(1);
const MATE: EntityId = EntityId(2);
const STRANGER: EntityId = EntityId(3);
const FAR_STRANGER: EntityId = EntityId(4);

fn viewer() -> Viewer {
    Viewer {
        id: ME,
        point: MapPoint { x: 50.0, y: 50.0 },
        radius_km: 6.0,
    }
}

fn facts(id: EntityId, name: &str, x: f64, y: f64) -> PlayerFacts {
    PlayerFacts {
        id,
        name: name.to_owned(),
        job: "전사".to_owned(),
        point: MapPoint { x, y },
        hp: 31,
        max_hp: 60,
        mp: 4,
        max_mp: 10,
        online: true,
    }
}

fn book() -> PartyBook {
    let member = |character| Member {
        character,
        presence: Presence::Online,
    };
    PartyBook {
        parties: vec![Party {
            id: PartyId(1),
            leader: ME,
            members: vec![member(ME), member(MATE)],
        }],
        ..PartyBook::default()
    }
}

fn world() -> Vec<PlayerFacts> {
    vec![
        facts(STRANGER, "낯선이", 53.0, 50.0),
        facts(FAR_STRANGER, "먼사람", 80.0, 50.0),
        facts(MATE, "동료", 90.0, 90.0),
        facts(ME, "나", 50.0, 50.0),
    ]
}

#[test]
fn a_party_member_is_exact_even_far_away_and_a_stranger_only_inside_the_radius() {
    let seen = visible_players(viewer(), &book(), &world());
    assert_eq!(seen.len(), 2, "{seen:?}");
    let PlayerView::Party(mate) = &seen[0] else {
        panic!("파티원이 먼저다");
    };
    assert_eq!(
        (mate.id, mate.point, mate.hp, mate.max_mp),
        (MATE, MapPoint { x: 90.0, y: 90.0 }, 31, 10)
    );
    let PlayerView::Nearby(near) = &seen[1] else {
        panic!("반경 안 낯선 사람");
    };
    assert_eq!(near.name, "낯선이");
    assert_eq!(near.bearing, Bearing::E);
    assert_eq!(near.distance_km, 3.0);
}

#[test]
fn a_stranger_leaks_nothing_beyond_name_bearing_distance_and_job() {
    let seen = visible_players(viewer(), &PartyBook::default(), &world());
    let json = serde_json::to_value(&seen).unwrap();
    let nearby = json
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["name"] == "낯선이")
        .unwrap();
    assert_eq!(
        nearby,
        &json!({
            "visibility": "nearby",
            "name": "낯선이",
            "job": "전사",
            "bearing": "e",
            "distance_km": 3.0
        })
    );
    let text = Value::Array(json.as_array().unwrap().clone()).to_string();
    for secret in [
        "hp",
        "mp",
        "point",
        "\"id\"",
        "gold",
        "stats",
        "bag",
        "equipment",
    ] {
        assert!(!text.contains(secret), "{secret} 가 새어 나갔다: {text}");
    }
}

#[test]
fn nobody_outside_the_party_or_radius_is_listed_and_the_viewer_never_sees_themselves() {
    let seen = visible_players(viewer(), &PartyBook::default(), &world());
    let names: Vec<_> = seen
        .iter()
        .map(|view| match view {
            PlayerView::Party(p) => p.name.as_str(),
            PlayerView::Nearby(n) => n.name.as_str(),
        })
        .collect();
    assert_eq!(names, ["낯선이"], "먼사람·파티 밖 동료는 보이지 않는다");
    assert!(visible_players(viewer(), &book(), &[]).is_empty());
}

#[test]
fn an_offline_member_stays_listed_marked_offline() {
    let mut offline = facts(MATE, "동료", 51.0, 50.0);
    offline.online = false;
    let seen = visible_players(viewer(), &book(), &[offline]);
    let [PlayerView::Party(member)] = seen.as_slice() else {
        panic!("{seen:?}");
    };
    assert!(!member.online);
}

#[test]
fn order_is_party_by_id_then_strangers_by_distance_then_name() {
    let others = vec![
        facts(EntityId(9), "다", 52.0, 50.0),
        facts(EntityId(8), "가", 52.0, 50.0),
        facts(EntityId(7), "근처", 50.0, 49.0),
        facts(MATE, "동료", 90.0, 90.0),
    ];
    let seen = visible_players(viewer(), &book(), &others);
    let order: Vec<_> = seen
        .iter()
        .map(|view| match view {
            PlayerView::Party(p) => p.name.clone(),
            PlayerView::Nearby(n) => n.name.clone(),
        })
        .collect();
    assert_eq!(order, ["동료", "근처", "가", "다"]);
}

#[test]
fn distance_is_rounded_like_the_nearby_list() {
    // R=6 → 가까움은 2 km 이하(0.5 단위), 그 밖은 1 km 단위.
    let seen = visible_players(
        viewer(),
        &PartyBook::default(),
        &[
            facts(EntityId(5), "가까움", 51.3, 50.0),
            facts(EntityId(6), "먼곳", 50.0, 54.6),
        ],
    );
    let distances: Vec<f64> = seen
        .iter()
        .filter_map(|view| match view {
            PlayerView::Nearby(n) => Some(n.distance_km),
            PlayerView::Party(_) => None,
        })
        .collect();
    assert_eq!(distances, [1.5, 5.0]);
}

#[test]
fn the_wire_form_roundtrips() {
    let seen = visible_players(viewer(), &book(), &world());
    let text = serde_json::to_string(&seen).unwrap();
    assert_eq!(
        serde_json::from_str::<Vec<PlayerView>>(&text).unwrap(),
        seen
    );
}
