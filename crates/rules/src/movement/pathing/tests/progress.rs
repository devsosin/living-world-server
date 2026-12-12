use living_world_domain::map::{MapPoint, Terrain};

use super::super::{MovementMode, TravelPath, TravelSegment, find_path};
use super::fixture::{MapBuilder, point};

/// (0,0) →(10 km, 1000 s)→ (10,0) →(10 km, 2000 s)→ (10,10).
fn bent() -> TravelPath {
    TravelPath {
        mode: MovementMode::Walk,
        points: vec![point(0.0, 0.0), point(10.0, 0.0), point(10.0, 10.0)],
        segments: vec![
            TravelSegment {
                distance_km: 10.0,
                seconds: 1000,
            },
            TravelSegment {
                distance_km: 10.0,
                seconds: 2000,
            },
        ],
    }
}

#[test]
fn interpolation_at_start_boundary_and_end() {
    let path = bent();
    assert_eq!(path.sample_at(0).point, point(0.0, 0.0));
    assert!(!path.sample_at(0).arrived);
    assert_eq!(path.sample_at(500).point, point(5.0, 0.0));
    let boundary = path.sample_at(1000);
    assert_eq!((boundary.point, boundary.segment), (point(10.0, 0.0), 1));
    assert_eq!(path.sample_at(2000).point, point(10.0, 5.0));
    let end = path.sample_at(3000);
    assert_eq!(end.point, point(10.0, 10.0));
    assert!(end.arrived);
    let past = path.sample_at(9999);
    assert_eq!(
        (past.point, past.elapsed_seconds),
        (point(10.0, 10.0), 3000)
    );
}

#[test]
fn checkpoints_every_interval_include_the_last_piece_once() {
    let path = bent();
    let samples = path.samples_every(600);
    let times: Vec<u64> = samples.iter().map(|s| s.elapsed_seconds).collect();
    assert_eq!(times, vec![600, 1200, 1800, 2400, 3000]);
    assert!(samples.last().is_some_and(|s| s.arrived));

    let uneven = path.samples_every(700);
    let times: Vec<u64> = uneven.iter().map(|s| s.elapsed_seconds).collect();
    assert_eq!(times, vec![700, 1400, 2100, 2800, 3000]);
}

#[test]
fn zero_length_path_has_no_checkpoints() {
    let map = MapBuilder::new().build();
    let path = find_path(&map, MovementMode::Walk, point(5.5, 5.5), point(5.5, 5.5)).expect("path");
    assert!(path.samples_every(600).is_empty());
    assert_eq!(path.sample_at(10).point, MapPoint { x: 5.5, y: 5.5 });
}

#[test]
fn found_path_hits_the_destination_exactly() {
    let map = MapBuilder::new()
        .paint(Terrain::Forest, [0, 99], [0, 99])
        .build();
    let path = find_path(
        &map,
        MovementMode::Walk,
        point(10.5, 10.5),
        point(30.5, 14.5),
    )
    .expect("path");
    let end = path.sample_at(path.total_seconds());
    assert_eq!(end.point, point(30.5, 14.5));
    assert!(end.arrived);
}
