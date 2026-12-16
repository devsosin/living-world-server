use living_world_domain::character::{Exploration, TrailProgress};
use living_world_domain::ids::{LocationId, TrailId};
use living_world_domain::map::{Bearing, MapPoint};
use living_world_domain::roamer::Tier;
use living_world_domain::time::GameTime;
use living_world_domain::world::Trail;

use super::*;
use crate::perception::{Subject, Viewpoint};

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

fn trail() -> Trail {
    Trail {
        id: TrailId::new("t"),
        waypoints: vec![point(10.0, 10.0), point(14.0, 6.0), point(18.0, 2.0)],
        hidden_location: LocationId::new("h"),
        min_tracking: None,
    }
}

fn progress(clues: u32, at: u64) -> TrailProgress {
    TrailProgress {
        trail: TrailId::new("t"),
        clues,
        last_investigated_at: GameTime(at),
    }
}

#[test]
fn scouting_scales_the_radius_up_to_one_and_a_half() {
    assert_eq!(scouting_radius_factor(None), 1.0);
    assert!((scouting_radius_factor(Some(1)) - 1.1).abs() < 1e-9);
    assert!((scouting_radius_factor(Some(5)) - 1.5).abs() < 1e-9);
    assert!((scouting_radius_factor(Some(9)) - 1.5).abs() < 1e-9);
}

#[test]
fn tracking_three_cuts_the_clues_needed() {
    assert_eq!(clues_needed(None), 3);
    assert_eq!(clues_needed(Some(2)), 3);
    assert_eq!(clues_needed(Some(3)), 2);
}

#[test]
fn only_the_next_waypoint_within_range_can_be_investigated() {
    let trail = trail();
    let now = GameTime(10_000);
    let near = point(10.3, 10.0);
    assert_eq!(check_investigate(&trail, None, 0, near, now, None), Ok(()));
    assert_eq!(
        check_investigate(&trail, None, 1, near, now, None),
        Err(InvestigateError::NotNext)
    );
    assert_eq!(
        check_investigate(&trail, None, 0, point(11.0, 10.0), now, None),
        Err(InvestigateError::TooFar)
    );
}

#[test]
fn the_same_waypoint_counts_once_and_a_gap_is_required() {
    let trail = trail();
    let done = progress(1, 1_000);
    let at = point(14.0, 6.0);
    assert_eq!(
        check_investigate(
            &trail,
            Some(&done),
            0,
            point(10.0, 10.0),
            GameTime(9_000),
            None
        ),
        Err(InvestigateError::NotNext)
    );
    assert_eq!(
        check_investigate(&trail, Some(&done), 1, at, GameTime(1_000 + 1_799), None),
        Err(InvestigateError::TooSoon {
            ready_at: GameTime(2_800)
        })
    );
    assert_eq!(
        check_investigate(&trail, Some(&done), 1, at, GameTime(2_800), None),
        Ok(())
    );
}

#[test]
fn a_finished_chain_cannot_be_investigated_again() {
    let trail = trail();
    let full = progress(3, 0);
    assert_eq!(
        check_investigate(
            &trail,
            Some(&full),
            2,
            point(18.0, 2.0),
            GameTime(99_999),
            None
        ),
        Err(InvestigateError::Completed)
    );
    let two = progress(2, 0);
    assert_eq!(
        check_investigate(
            &trail,
            Some(&two),
            2,
            point(18.0, 2.0),
            GameTime(99_999),
            Some(3)
        ),
        Err(InvestigateError::Completed)
    );
}

#[test]
fn clues_accumulate_per_trail() {
    let mut list = Vec::new();
    let id = TrailId::new("t");
    assert_eq!(record_clue(&mut list, &id, GameTime(5)), 1);
    assert_eq!(record_clue(&mut list, &id, GameTime(9)), 2);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].last_investigated_at, GameTime(9));
}

#[test]
fn hints_get_finer_with_tracking_and_keep_the_bearing() {
    let from = point(0.0, 0.0);
    let to = point(3.1, 0.0);
    let (bearing, coarse) = next_hint(from, to, None);
    let (_, fine) = next_hint(from, to, Some(5));
    assert_eq!(bearing, Bearing::between(from, to));
    assert_eq!(coarse, 4.0);
    assert!((fine - 3.0).abs() < 1e-9, "{fine}");
    assert!(next_hint(from, point(0.1, 0.0), None).1 >= 0.5);
}

fn view(at: MapPoint) -> Viewpoint {
    Viewpoint {
        point: at,
        previous_point: at,
        now: GameTime(0),
    }
}

#[test]
fn the_next_waypoint_shows_as_a_sign_only_inside_the_outer_range() {
    let trails = [trail()];
    let signs = trail_signs(
        &trails,
        &[],
        &exposed(),
        view(point(10.0, 14.0)),
        5.0,
        1.5,
        None,
    );
    assert_eq!(signs.len(), 1);
    assert_eq!(
        signs[0].subject,
        Subject::Trail {
            trail: TrailId::new("t"),
            index: 0
        }
    );
    assert_eq!(signs[0].tier, Tier::Sign);
    // 반경이 작으면 (밤·숲) 7.5 km 밖이라 보이지 않는다.
    let far = trail_signs(
        &trails,
        &[],
        &exposed(),
        view(point(10.0, 20.0)),
        5.0,
        1.5,
        None,
    );
    assert!(far.is_empty());
    // 정찰 숙련으로 반경이 커지면 같은 자리에서 보인다.
    assert_eq!(
        trail_signs(
            &trails,
            &[],
            &exposed(),
            view(point(10.0, 20.0)),
            7.5,
            1.5,
            None
        )
        .len(),
        1
    );
}

#[test]
fn the_sign_moves_on_to_the_next_waypoint_and_vanishes_when_done() {
    let trails = [trail()];
    let here = view(point(14.0, 6.0));
    let list = [progress(1, 0)];
    let signs = trail_signs(&trails, &list, &exposed(), here, 5.0, 1.5, None);
    assert!(matches!(&signs[0].subject, Subject::Trail { index: 1, .. }));
    assert!(trail_signs(&trails, &[progress(3, 0)], &exposed(), here, 5.0, 1.5, None).is_empty());
    assert!(
        trail_signs(
            &trails,
            &[progress(2, 0)],
            &exposed(),
            here,
            5.0,
            1.5,
            Some(3)
        )
        .is_empty()
    );
}

fn exposed() -> Exploration {
    let mut exploration = Exploration::default();
    exploration.entry_mut(&TrailId::new("t")).exposed = true;
    exploration
}

#[test]
fn an_unexposed_chain_with_no_clues_stays_hidden() {
    let trails = [trail()];
    let here = view(point(10.0, 14.0));
    let near_second = view(point(14.0, 8.0));
    let none = Exploration::default();
    assert!(trail_signs(&trails, &[], &none, here, 5.0, 1.5, None).is_empty());
    // 단서가 있으면(옛 저장본 포함) 이미 드러난 것으로 본다.
    assert_eq!(
        trail_signs(
            &trails,
            &[progress(1, 0)],
            &none,
            near_second,
            5.0,
            1.5,
            None
        )
        .len(),
        1
    );
}
