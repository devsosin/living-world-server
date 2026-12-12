use super::*;
use crate::map::MapPoint;
use crate::world::static_world;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

#[test]
fn rects_are_painted_in_order_later_wins() {
    let json = r#"{"size":10,"base":"plain","rects":[
        {"terrain":"forest","x":[0,5],"y":[0,5]},
        {"terrain":"water","x":[2,3],"y":[2,3]}]}"#;
    let grid: TerrainGrid = serde_json::from_str(json).expect("grid");
    assert_eq!(grid.get(0, 0), Some(Terrain::Forest));
    assert_eq!(grid.get(2, 3), Some(Terrain::Water));
    assert_eq!(grid.get(6, 6), Some(Terrain::Plain));
    assert_eq!(grid.get(10, 0), None);
}

#[test]
fn json_round_trip_keeps_every_cell() {
    let world = static_world().expect("world");
    let json = serde_json::to_string(&world.map.terrain).expect("json");
    let back: TerrainGrid = serde_json::from_str(&json).expect("back");
    assert_eq!(back, world.map.terrain);
}

#[test]
fn bad_rects_and_sizes_are_rejected() {
    for json in [
        r#"{"size":0,"base":"plain","rects":[]}"#,
        r#"{"size":5000,"base":"plain","rects":[]}"#,
        r#"{"size":10,"base":"plain","rects":[{"terrain":"water","x":[0,10],"y":[0,1]}]}"#,
        r#"{"size":10,"base":"plain","rects":[{"terrain":"water","x":[5,2],"y":[0,1]}]}"#,
    ] {
        assert!(serde_json::from_str::<TerrainGrid>(json).is_err(), "{json}");
    }
}

#[test]
fn points_map_to_cells_with_the_upper_edge_in_the_last_cell() {
    let grid = TerrainGrid::plain();
    assert_eq!(grid.cell_of(point(0.0, 0.0)), Some((0, 0)));
    assert_eq!(grid.cell_of(point(12.9, 40.1)), Some((12, 40)));
    assert_eq!(grid.cell_of(point(100.0, 100.0)), Some((99, 99)));
    assert_eq!(grid.cell_of(point(100.1, 5.0)), None);
    assert_eq!(grid.cell_of(point(-0.1, 5.0)), None);
}

#[test]
fn static_world_terrain_and_regions_match_the_design() {
    let world = static_world().expect("world");
    let map = &world.map;
    assert_eq!(map.terrain.size(), MAP_SIZE);
    for terrain in Terrain::ALL {
        let used = (0..MAP_SIZE)
            .flat_map(|cy| (0..MAP_SIZE).map(move |cx| (cx, cy)))
            .any(|(cx, cy)| map.terrain.get(cx, cy) == Some(terrain));
        assert!(used, "{terrain:?} 가 데이터에 없다");
    }
    // 모든 칸이 어떤 지역의 area 에 속한다 (가까운 장소 대체에 기대지 않는다).
    for cy in 0..MAP_SIZE {
        for cx in 0..MAP_SIZE {
            let covered = map
                .regions
                .iter()
                .any(|r| r.area.iter().any(|a| a.contains(cx, cy)));
            assert!(covered, "({cx},{cy}) 지역 없음");
        }
    }
    let region = |x, y| map.region_at(point(x, y)).map(|r| r.id.0.clone());
    assert_eq!(region(60.0, 20.0).as_deref(), Some("gray_borderlands"));
    assert_eq!(region(30.0, 70.0).as_deref(), Some("arden_kingdom"));
}
