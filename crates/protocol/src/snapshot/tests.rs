use living_world_domain::ids::{LocationId, RouteId};
use living_world_domain::map::MapPoint;
use living_world_domain::time::{GameTime, Position};
use living_world_domain::unit::{PendingTamed, Tactic};
use living_world_domain::world::static_world;
use serde_json::json;

use super::*;
use crate::action::ActionId;
use crate::path::MoveMode;
use crate::squad::ArmyView;
use crate::version::{EventSeq, PROTOCOL_VERSION, StateVersion};
use crate::world::WorldView;

fn sample() -> Snapshot {
    let world = static_world().unwrap();
    Snapshot {
        seq: EventSeq(12),
        state_version: StateVersion(1248),
        clock: WorldClock {
            game_time_seconds: world.start_time,
            time_scale: 6.0,
            server_time_ms: 1_800_000_000_000,
        },
        map: world.map,
        character: CharacterView::from(&world.character),
        army: ArmyView::from(&world.army),
        pending_tamed: PendingTamed::default(),
        tactic: Tactic::default(),
        movement: Some(Movement {
            route: Some(RouteId::new("r1")),
            from: Some(LocationId::new("gate")),
            to: Some(LocationId::new("north_forest")),
            path: None,
            started_at_seconds: GameTime(100),
            arrives_at_seconds: GameTime(1900),
            progress: 0.0,
            point: MapPoint { x: 10.0, y: 20.0 },
            mode: MoveMode::Walk,
            mode_switch: None,
        }),
        encounter: None,
        available_actions: vec![ActionId::CancelMove],
        world: None,
        nearby: None,
        rest: None,
        paused_move: None,
        catalog: None,
        catalog_version: None,
        scene: None,
        pending_loot: Vec::new(),
        places: None,
        dungeon: None,
        dungeon_entrances: Vec::new(),
        shop: None,
        tavern: None,
        codex_rev: None,
        formation: None,
        special_actions: Vec::new(),
        exploration: None,
        npcs_here: Vec::new(),
        class_offers: Vec::new(),
        dialogue: None,
        quests: Vec::new(),
        ai: None,
        party: None,
        party_invites: Vec::new(),
        players: Vec::new(),
    }
}

#[test]
fn snapshot_roundtrips_through_json() {
    let snap = sample();
    let text = serde_json::to_string(&snap).unwrap();
    assert_eq!(serde_json::from_str::<Snapshot>(&text).unwrap(), snap);
}

#[test]
fn snapshot_exposes_clock_and_movement_fields() {
    let value = serde_json::to_value(sample()).unwrap();
    assert_eq!(value["clock"]["time_scale"], 6.0);
    assert!(value["clock"]["game_time_seconds"].is_u64());
    assert_eq!(value["clock"]["server_time_ms"], 1_800_000_000_000_u64);
    assert_eq!(
        value["movement"],
        json!({
            "route": "r1", "from": "gate", "to": "north_forest",
            "started_at_seconds": 100, "arrives_at_seconds": 1900,
            "progress": 0.0, "point": {"x": 10.0, "y": 20.0}, "mode": "walk"
        })
    );
    assert_eq!(value["encounter"], json!(null));
    assert_eq!(value["tactic"], "balanced");
}

#[test]
fn stopped_on_route_position_is_serialized_in_the_character_and_movement_is_null() {
    let mut snap = sample();
    snap.movement = None;
    snap.character.position = Position::StoppedOnRoute {
        route: RouteId::new("r1"),
        from: LocationId::new("gate"),
        to: LocationId::new("north_forest"),
        traveled_seconds: 600,
    };
    let value = serde_json::to_value(&snap).unwrap();
    assert_eq!(value["movement"], json!(null));
    assert_eq!(
        value["character"]["position"],
        json!({
            "type": "stopped_on_route", "route": "r1", "from": "gate",
            "to": "north_forest", "traveled_seconds": 600
        })
    );
    let text = serde_json::to_string(&snap).unwrap();
    assert_eq!(serde_json::from_str::<Snapshot>(&text).unwrap(), snap);
}

#[test]
fn snapshot_without_pending_tamed_defaults_to_empty() {
    let mut value = serde_json::to_value(sample()).unwrap();
    value.as_object_mut().unwrap().remove("pending_tamed");
    let snap: Snapshot = serde_json::from_value(value).unwrap();
    assert!(snap.pending_tamed.is_empty());
}

#[test]
fn snapshot_without_world_omits_the_field_and_parses_phase0_json() {
    let value = serde_json::to_value(sample()).unwrap();
    assert!(value.get("world").is_none());
    let parsed: Snapshot = serde_json::from_value(value).unwrap();
    assert!(parsed.world.is_none());
}

#[test]
fn snapshot_with_world_roundtrips() {
    let mut snap = sample();
    let view: WorldView =
        serde_json::from_str(include_str!("../../fixtures/world/world_view.json")).unwrap();
    snap.world = Some(view);
    let value = serde_json::to_value(&snap).unwrap();
    assert_eq!(
        value["world"]["territories"][0]["region_id"],
        "arden_kingdom"
    );
    assert_eq!(serde_json::from_value::<Snapshot>(value).unwrap(), snap);
}

#[test]
fn protocol_version_stays_1_because_every_new_field_is_optional() {
    assert_eq!(PROTOCOL_VERSION, 1);
}

#[test]
fn snapshot_nearby_is_optional_and_roundtrips() {
    let value = serde_json::to_value(sample()).unwrap();
    assert!(value.get("nearby").is_none());
    let mut snap = sample();
    snap.nearby =
        Some(serde_json::from_str(include_str!("../../fixtures/nearby/nearby_view.json")).unwrap());
    let value = serde_json::to_value(&snap).unwrap();
    assert_eq!(value["nearby"]["entries"][0]["id"], "rm_12");
    assert_eq!(serde_json::from_value::<Snapshot>(value).unwrap(), snap);
}

#[test]
fn phase1_character_json_reads_into_the_phase2_view_with_defaults() {
    let raw = include_str!("../../fixtures/world/character_stamina.json");
    let view: CharacterView = serde_json::from_str(raw).unwrap();
    assert!(!view.starting_weapon_chosen);
    assert!(view.equipment.is_none() && view.effective_stats.is_none());
    assert!(view.skill_progress.is_empty() && view.weapon_proficiency.is_empty());
    assert_eq!(view.inventory.capacity, None);
}

#[test]
fn snapshot_omits_every_phase2_field_when_unused() {
    let value = serde_json::to_value(sample()).unwrap();
    for key in [
        "catalog",
        "pending_loot",
        "places",
        "dungeon",
        "dungeon_entrances",
        "shop",
        "tavern",
        "special_actions",
        "exploration",
    ] {
        assert!(value.get(key).is_none(), "{key}");
    }
}

#[test]
fn snapshot_formation_is_optional_and_roundtrips() {
    let value = serde_json::to_value(sample()).unwrap();
    assert!(value.get("formation").is_none());
    let mut snap = sample();
    snap.formation = Some(
        serde_json::from_str(include_str!("../../fixtures/formation/formation_view.json")).unwrap(),
    );
    let value = serde_json::to_value(&snap).unwrap();
    assert_eq!(value["formation"]["grid"]["cols"], 12);
    assert_eq!(serde_json::from_value::<Snapshot>(value).unwrap(), snap);
}

#[test]
fn snapshot_without_npc_fields_parses_and_omits_them_when_empty() {
    let value = serde_json::to_value(sample()).unwrap();
    assert!(value.get("npcs_here").is_none());
    assert!(value.get("class_offers").is_none());
    let parsed: Snapshot = serde_json::from_value(value).unwrap();
    assert!(parsed.npcs_here.is_empty());
    assert!(parsed.class_offers.is_empty());
}

#[test]
fn snapshot_with_npcs_here_and_class_offers_roundtrips() {
    let mut snap = sample();
    snap.npcs_here = serde_json::from_value(json!([
        { "npc_id": "gate_captain", "name": "경비 대장 브란", "role": "watch", "can_talk": true }
    ]))
    .unwrap();
    snap.class_offers = serde_json::from_value(json!([
        { "offer_id": "offer_realization_merchant", "class_id": "merchant", "source": "realization" }
    ]))
    .unwrap();
    let text = serde_json::to_string(&snap).unwrap();
    assert_eq!(serde_json::from_str::<Snapshot>(&text).unwrap(), snap);
}

#[test]
fn snapshot_with_an_open_dialogue_roundtrips_and_omits_it_when_closed() {
    let mut snap = sample();
    assert!(
        serde_json::to_value(&snap)
            .unwrap()
            .get("dialogue")
            .is_none()
    );
    snap.dialogue = serde_json::from_value(json!({
        "dialogue_id": "dlg_7", "npc_id": "class_instructor",
        "line": { "text": "무엇이 궁금한가?", "source": "template" },
        "choices": [{ "choice_id": "bye", "label": "그럼 이만." }]
    }))
    .unwrap();
    let text = serde_json::to_string(&snap).unwrap();
    assert_eq!(serde_json::from_str::<Snapshot>(&text).unwrap(), snap);
}

#[test]
fn snapshot_ai_is_optional_and_roundtrips() {
    let mut snap = sample();
    let value = serde_json::to_value(&snap).unwrap();
    assert!(value.get("ai").is_none(), "없으면 생략한다");
    assert_eq!(serde_json::from_value::<Snapshot>(value).unwrap().ai, None);
    snap.ai = Some(crate::AiView {
        mode: crate::AiMode::Replay,
        degraded: true,
    });
    let value = serde_json::to_value(&snap).unwrap();
    assert_eq!(value["ai"], json!({ "mode": "replay", "degraded": true }));
    assert_eq!(serde_json::from_value::<Snapshot>(value).unwrap(), snap);
}

#[test]
fn character_view_carries_the_exp_bar_range_and_null_at_max_level() {
    let mut character = static_world().unwrap().character;
    character.level = 4;
    let view = serde_json::to_value(CharacterView::from(&character)).unwrap();
    assert_eq!(view["level_cap"], 999);
    assert_eq!(view["exp_level_start"], 450);
    assert_eq!(view["exp_next_level"], 800);

    character.level = 999;
    let view = serde_json::to_value(CharacterView::from(&character)).unwrap();
    assert_eq!(view["exp_level_start"], 855_934_924u64);
    assert!(view["exp_next_level"].is_null());
}

#[test]
fn snapshot_without_scene_and_catalog_version_still_reads() {
    let snap = sample();
    let value = serde_json::to_value(&snap).unwrap();
    assert!(value.get("scene").is_none() && value.get("catalog_version").is_none());
    let old: Snapshot = serde_json::from_value(value).unwrap();
    assert_eq!((old.scene, old.catalog_version), (None, None));
}

#[test]
fn snapshot_carries_scene_and_catalog_version_and_a_bundled_catalog_has_no_items() {
    let mut snap = sample();
    snap.scene = Some(SceneView {
        art: "scene_terrain_forest_01".into(),
    });
    snap.catalog_version = Some("a3f09c1d7e42".into());
    snap.catalog = Some(Catalog::default());
    let value = serde_json::to_value(&snap).unwrap();
    assert_eq!(value["scene"], json!({"art": "scene_terrain_forest_01"}));
    assert_eq!(value["catalog_version"], "a3f09c1d7e42");
    assert!(value["catalog"].get("items").is_none());
    assert_eq!(serde_json::from_value::<Snapshot>(value).unwrap(), snap);
}

#[test]
fn players_are_omitted_when_empty_and_carried_when_present() {
    let mut snapshot = sample();
    assert!(
        serde_json::to_value(&snapshot)
            .unwrap()
            .get("players")
            .is_none()
    );
    snapshot.players.push(PlayerView::Nearby(NearbyPlayerView {
        name: "낯선이".to_owned(),
        job: "전사".to_owned(),
        bearing: Bearing::E,
        distance_km: 3.0,
    }));
    let value = serde_json::to_value(&snapshot).unwrap();
    assert_eq!(value["players"][0]["visibility"], "nearby");
    let back: Snapshot = serde_json::from_value(value).unwrap();
    assert_eq!(back, snapshot);
}
