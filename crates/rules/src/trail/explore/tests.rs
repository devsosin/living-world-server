use living_world_domain::character::{Exploration, TrailProgress};
use living_world_domain::ids::{LocationId, TrailId};
use living_world_domain::map::{Bearing, MapPoint};
use living_world_domain::time::GameTime;
use living_world_domain::world::Trail;

use super::*;
use crate::encounter::DepthTier;

struct Rig {
    trails: Vec<Trail>,
    index: TrailIndex,
    exploration: Exploration,
    progress: Vec<TrailProgress>,
}

impl Rig {
    fn new(trails: Vec<Trail>) -> Rig {
        Rig {
            index: TrailIndex::new(&trails),
            trails,
            exploration: Exploration::default(),
            progress: Vec::new(),
        }
    }

    fn tick(&mut self, input: &TickInput) -> Vec<ExploreEvent> {
        explore_tick(
            &mut self.exploration,
            &self.trails,
            &self.index,
            &self.progress,
            input,
        )
    }

    fn gauge(&self) -> u32 {
        self.exploration.gauge(&TrailId::new("a"))
    }
}

fn input(depth: DepthTier, scouting: Option<u32>, at: MapPoint) -> TickInput {
    TickInput {
        activity: Activity::Walking,
        depth,
        scouting,
        position: at,
        base_radius_km: 5.0,
    }
}

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

fn trail(id: &str, at: MapPoint) -> Trail {
    Trail {
        id: TrailId::new(id),
        waypoints: vec![at, point(at.x + 4.0, at.y), point(at.x + 8.0, at.y)],
        hidden_location: LocationId::new("h"),
    }
}

fn rig() -> Rig {
    Rig::new(vec![trail("a", point(10.0, 10.0))])
}

#[test]
fn increment_table_follows_depth_and_scouting_with_a_cap() {
    let rows = [
        (DepthTier::Edge, 1, 2),
        (DepthTier::Mid, 1, 2),
        (DepthTier::Deep, 2, 3),
        (DepthTier::Core, 2, 3),
    ];
    for (depth, plain, skilled) in rows {
        assert_eq!(gauge_increment(depth, None), plain, "{depth:?}");
        assert_eq!(gauge_increment(depth, Some(2)), plain, "{depth:?}");
        assert_eq!(gauge_increment(depth, Some(3)), skilled, "{depth:?}");
        assert_eq!(gauge_increment(depth, Some(9)), skilled, "{depth:?}");
    }
}

#[test]
fn edge_gauge_reaches_each_step_at_the_threshold_and_exposes_once() {
    let mut rig = rig();
    let here = input(DepthTier::Edge, None, point(10.0, 10.0));
    assert!(rig.tick(&here).is_empty());
    assert_eq!(rig.tick(&here)[0].step, ExploreStep::Vague); // 2
    assert!(rig.tick(&here).is_empty()); // 3
    assert_eq!(
        rig.tick(&here)[0].step,
        ExploreStep::Bearing(Bearing::between(here.position, point(10.0, 10.0)))
    ); // 4
    assert!(rig.tick(&here).is_empty()); // 5
    assert_eq!(rig.gauge(), 5);
    assert_eq!(rig.tick(&here)[0].step, ExploreStep::Exposed); // 6
    assert_eq!(rig.gauge(), 0);
    assert!(rig.exploration.is_exposed(&TrailId::new("a")));
    for _ in 0..10 {
        assert!(rig.tick(&here).is_empty(), "다시 나타나지 않는다");
    }
}

#[test]
fn deep_gauge_skips_steps_in_order_within_one_tick() {
    let mut rig = rig();
    let here = input(DepthTier::Deep, Some(3), point(10.0, 10.0));
    // +3: 0 → 3 (막연한 느낌), 3 → 6 (방위 4 와 노출 6 을 차례로)
    let first = rig.tick(&here);
    assert_eq!(first.len(), 1);
    let second = rig.tick(&here);
    assert!(matches!(second[0].step, ExploreStep::Bearing(_)));
    assert_eq!(second[1].step, ExploreStep::Exposed);
}

#[test]
fn only_walking_standing_and_resting_accrue() {
    for (activity, accrues) in [
        (Activity::Walking, true),
        (Activity::Standing, true),
        (Activity::Resting, true),
        (Activity::Running, false),
        (Activity::Battle, false),
        (Activity::Dungeon, false),
    ] {
        let mut rig = rig();
        let mut tick = input(DepthTier::Edge, None, point(10.0, 10.0));
        tick.activity = activity;
        rig.tick(&tick);
        assert_eq!(rig.gauge(), u32::from(accrues), "{activity:?}");
    }
}

#[test]
fn outside_the_radius_the_gauge_neither_rises_nor_falls() {
    let mut rig = rig();
    let inside = input(DepthTier::Edge, None, point(10.0, 12.0));
    let outside = input(DepthTier::Edge, None, point(10.0, 30.0));
    rig.tick(&inside);
    rig.tick(&outside);
    rig.tick(&outside);
    assert_eq!(rig.gauge(), 1, "반경 밖에서는 변하지 않는다");
    // 지나치기만 하면 놓치고(반경 안에 한 틱), 머물면 찾는다.
    let mut passer = Rig::new(vec![trail("a", point(10.0, 10.0))]);
    passer.tick(&inside);
    for _ in 0..20 {
        passer.tick(&outside);
    }
    assert!(!passer.exploration.is_exposed(&TrailId::new("a")));
    let mut stayer = Rig::new(vec![trail("a", point(10.0, 10.0))]);
    for _ in 0..6 {
        stayer.tick(&inside);
    }
    assert!(stayer.exploration.is_exposed(&TrailId::new("a")));
}

#[test]
fn radius_depends_on_depth_and_scouting_and_shrinks_in_the_deep() {
    assert_eq!(trace_radius_km(5.0, DepthTier::Edge, None), 5.0);
    assert!((trace_radius_km(5.0, DepthTier::Deep, None) - 4.0).abs() < 1e-9);
    assert!((trace_radius_km(5.0, DepthTier::Edge, Some(5)) - 7.5).abs() < 1e-9);
    // 반경 경계: 4.0 km 는 안, 4.1 km 는 밖 (깊음).
    let mut rig = rig();
    rig.tick(&input(DepthTier::Deep, None, point(10.0, 14.0)));
    assert_eq!(rig.gauge(), 2);
    rig.tick(&input(DepthTier::Deep, None, point(10.0, 14.1)));
    assert_eq!(rig.gauge(), 2);
}

#[test]
fn started_chains_and_far_chains_are_skipped_and_crossing_a_cell_keeps_the_gauge() {
    let mut rig = Rig::new(vec![
        trail("a", point(10.0, 10.0)),
        trail("far", point(90.0, 90.0)),
    ]);
    rig.progress.push(TrailProgress {
        trail: TrailId::new("a"),
        clues: 1,
        last_investigated_at: GameTime(0),
    });
    rig.tick(&input(DepthTier::Edge, None, point(10.0, 10.0)));
    assert!(rig.exploration.is_empty());
    // 칸 경계(5 km)를 넘나들어도 반경 안이면 이어서 오른다.
    let mut rig = rig_with_cells();
    rig.tick(&input(DepthTier::Edge, None, point(4.9, 10.0)));
    rig.tick(&input(DepthTier::Edge, None, point(5.1, 10.0)));
    assert_eq!(rig.gauge(), 2);
}

fn rig_with_cells() -> Rig {
    Rig::new(vec![trail("a", point(7.0, 10.0))])
}

#[test]
fn nothing_to_discover_means_nothing_happens() {
    let mut rig = Rig::new(Vec::new());
    assert!(
        rig.tick(&input(DepthTier::Edge, None, point(1.0, 1.0)))
            .is_empty()
    );
    assert!(rig.exploration.is_empty());
}

#[test]
fn same_input_gives_same_result() {
    let run = || {
        let mut rig = rig();
        (0..8)
            .flat_map(|_| rig.tick(&input(DepthTier::Mid, Some(3), point(10.0, 11.0))))
            .collect::<Vec<_>>()
    };
    assert_eq!(run(), run());
}

#[test]
fn current_hint_reports_only_the_result_of_the_nearest_chain() {
    let mut rig = Rig::new(vec![
        trail("a", point(10.0, 10.0)),
        trail("b", point(10.0, 13.0)),
    ]);
    let here = point(10.0, 12.0);
    let hint = |rig: &Rig| current_hint(&rig.exploration, &rig.trails, &rig.progress, here, 5.0);
    assert_eq!(hint(&rig), None);
    rig.tick(&input(DepthTier::Edge, None, here));
    rig.tick(&input(DepthTier::Edge, None, here));
    assert_eq!(hint(&rig), Some((1, None)));
    rig.tick(&input(DepthTier::Edge, None, here));
    rig.tick(&input(DepthTier::Edge, None, here));
    let (step, bearing) = hint(&rig).unwrap();
    assert_eq!(step, 2);
    assert!(bearing.is_some());
    // 반경 밖이면 유효한 힌트가 없다.
    assert_eq!(
        current_hint(
            &rig.exploration,
            &rig.trails,
            &rig.progress,
            point(10.0, 40.0),
            5.0
        ),
        None
    );
}

/// 깊이 4단계 × 정찰 숙련 0·3 의 게이지 표 (`cargo test -p living-world-rules gauge_table -- --nocapture`).
#[test]
fn gauge_table() {
    println!("깊이/숙련 | 게임 10분 틱별 게이지(6 에서 노출)");
    for depth in [
        DepthTier::Edge,
        DepthTier::Mid,
        DepthTier::Deep,
        DepthTier::Core,
    ] {
        for scouting in [None, Some(3)] {
            let mut rig = rig();
            let mut row = Vec::new();
            let mut exposed_at = None;
            for tick in 1..=6 {
                rig.tick(&input(depth, scouting, point(10.0, 10.0)));
                let exposed = rig.exploration.is_exposed(&TrailId::new("a"));
                row.push(if exposed { 6 } else { rig.gauge() });
                if exposed && exposed_at.is_none() {
                    exposed_at = Some(tick * 10);
                }
            }
            println!(
                "{depth:?}/{scouting:?} | {row:?} | 노출 게임 {}분",
                exposed_at.unwrap()
            );
        }
    }
    let mut edge = rig();
    for _ in 0..6 {
        edge.tick(&input(DepthTier::Edge, None, point(10.0, 10.0)));
    }
    assert!(edge.exploration.is_exposed(&TrailId::new("a")));
}
