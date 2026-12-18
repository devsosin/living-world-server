use std::collections::BTreeSet;

use living_world_domain::world::{SceneRule, static_world};

use super::*;

fn rules() -> Vec<SceneRule> {
    static_world().unwrap().scenes
}

fn scene(terrain: Terrain) -> SceneSituation<'static> {
    SceneSituation {
        usage: SceneUse::Scene,
        kind: None,
        terrain: Some(terrain),
        region: None,
        period: Some(DayPhase::Day),
        depth: None,
    }
}

fn pick(situation: &SceneSituation<'_>, place: &str, day: u64) -> Option<String> {
    pick_art(&rules(), situation, 7, place, day).map(str::to_owned)
}

#[test]
fn the_same_place_and_day_give_the_same_name() {
    let situation = SceneSituation {
        region: Some("arden_kingdom"),
        ..scene(Terrain::Plain)
    };
    let first = pick(&situation, "gate", 12);
    assert!(first.is_some());
    assert_eq!(first, pick(&situation, "gate", 12));
}

#[test]
fn another_place_or_day_can_pick_another_candidate() {
    let situation = SceneSituation {
        region: Some("arden_kingdom"),
        ..scene(Terrain::Plain)
    };
    let names: BTreeSet<_> = (0..40)
        .filter_map(|day| pick(&situation, "gate", day))
        .collect();
    assert_eq!(names.len(), 2);
    let farm: Vec<_> = (0..40)
        .map(|day| pick(&situation, "arden_farm", day))
        .collect();
    let gate: Vec<_> = (0..40).map(|day| pick(&situation, "gate", day)).collect();
    assert_ne!(farm, gate);
}

#[test]
fn terrain_decides_the_candidates() {
    assert_eq!(
        pick(&scene(Terrain::Forest), "north_forest", 3).as_deref(),
        Some("scene_terrain_forest_01")
    );
    assert_eq!(
        pick(&scene(Terrain::Water), "", 3).as_deref(),
        Some("scene_terrain_waterside_01")
    );
}

#[test]
fn a_higher_priority_row_beats_a_terrain_row() {
    let dungeon = SceneSituation {
        kind: Some("dungeon"),
        ..scene(Terrain::Plain)
    };
    assert_eq!(
        pick(&dungeon, "d", 1).as_deref(),
        Some("scene_terrain_dungeon_01")
    );
    let road = SceneSituation {
        kind: Some("trade_road"),
        ..scene(Terrain::Hills)
    };
    assert_eq!(
        pick(&road, "east_trade_road", 1).as_deref(),
        Some("scene_terrain_trade_road_01")
    );
}

#[test]
fn a_more_specific_row_wins_at_equal_priority() {
    let dusk = SceneSituation {
        region: Some("arden_kingdom"),
        period: Some(DayPhase::Dusk),
        ..scene(Terrain::Plain)
    };
    for day in 0..10 {
        assert_eq!(
            pick(&dusk, "gate", day).as_deref(),
            Some("scene_kingdom_outskirts_02")
        );
    }
}

#[test]
fn uses_do_not_mix_and_unknown_situations_have_no_art() {
    let nearby = SceneSituation {
        usage: SceneUse::Nearby,
        kind: Some("caravan"),
        terrain: None,
        region: None,
        period: None,
        depth: None,
    };
    assert_eq!(pick(&nearby, "rm_1", 0).as_deref(), Some("nearby_caravan"));
    let landmark = SceneSituation {
        kind: Some("landmark"),
        ..nearby
    };
    assert_eq!(pick(&landmark, "loc_gate", 0), None);
    assert_eq!(pick_art(&[], &scene(Terrain::Plain), 7, "", 0), None);
}
