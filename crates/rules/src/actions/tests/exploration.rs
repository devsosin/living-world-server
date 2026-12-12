use living_world_domain::character::Character;
use living_world_domain::ids::RouteId;
use living_world_domain::time::GameTime;
use living_world_domain::unit::{Army, PendingTamed};

use crate::actions::*;
use crate::movement::{MoveError, plan_move};
use crate::state::Engagement;
use crate::tests::{character_at, line_map, loc};

const NOW: GameTime = GameTime(5_000);

fn options_for(character: &Character, engagement: Engagement) -> Vec<ActionOption> {
    let map = line_map();
    let army = Army::empty();
    let pending = PendingTamed::empty();
    available_actions(&ActionContext {
        map: &map,
        character,
        army: &army,
        pending: &pending,
        engagement,
        battle: None,
        now: NOW,
    })
}

fn views() -> Vec<ActionOption> {
    [
        InfoView::Map,
        InfoView::Inventory,
        InfoView::Army,
        InfoView::Log,
    ]
    .into_iter()
    .map(ActionOption::View)
    .collect()
}

#[test]
fn idle_lists_unblocked_neighbors_then_views() {
    // a 에는 ab 하나. b 에는 ab(가능), bc(차단) → 이동은 a 로만.
    let from_a = options_for(&character_at("a"), Engagement::Free);
    let mut expected = vec![ActionOption::Move {
        route: RouteId::new("ab"),
        to: loc("b"),
        duration_minutes: 30,
    }];
    expected.push(ActionOption::MovePoint);
    expected.extend(views());
    assert_eq!(from_a, expected);

    let from_b = options_for(&character_at("b"), Engagement::Free);
    assert_eq!(from_b.len(), 1 + 1 + 4);
    assert!(matches!(&from_b[0], ActionOption::Move { to, .. } if *to == loc("a")));
}

#[test]
fn every_listed_move_is_accepted_by_plan_move() {
    let map = line_map();
    let character = character_at("a");
    for option in options_for(&character, Engagement::Free) {
        if let ActionOption::Move { to, .. } = option {
            assert!(plan_move(&map, &character, Engagement::Free, &to, NOW).is_ok());
        }
    }
}

#[test]
fn while_moving_only_cancel_and_views_are_offered() {
    let map = line_map();
    let mut character = character_at("a");
    character.position = plan_move(&map, &character, Engagement::Free, &loc("b"), NOW)
        .unwrap()
        .position();
    let mut expected = vec![ActionOption::CancelMove];
    expected.extend(views());
    assert_eq!(options_for(&character, Engagement::Free), expected);
    let err = plan_move(&map, &character, Engagement::Free, &loc("a"), NOW).unwrap_err();
    assert_eq!(err, MoveError::AlreadyMoving);
}

#[test]
fn in_combat_offers_no_move_and_no_views() {
    let options = options_for(&character_at("a"), Engagement::InCombat);
    assert!(
        options
            .iter()
            .all(|o| !matches!(o, ActionOption::Move { .. }))
    );
    assert!(
        options.is_empty(),
        "no battle state given: nothing to offer"
    );
}

#[test]
fn same_state_gives_same_list() {
    let character = character_at("b");
    assert_eq!(
        options_for(&character, Engagement::Free),
        options_for(&character, Engagement::Free)
    );
}

#[test]
fn stopped_on_route_offers_both_ends_then_views() {
    use living_world_domain::time::Position;
    let mut character = character_at("a");
    character.position = Position::StoppedOnRoute {
        route: RouteId::new("ab"),
        from: loc("a"),
        to: loc("b"),
        traveled_seconds: 10 * 60 + 1,
    };
    let options = options_for(&character, Engagement::Free);
    // 남은 시간은 올림: b 쪽 19분 59초 → 20, a 쪽 10분 1초 → 11.
    let mut expected = vec![
        ActionOption::Move {
            route: RouteId::new("ab"),
            to: loc("b"),
            duration_minutes: 20,
        },
        ActionOption::Move {
            route: RouteId::new("ab"),
            to: loc("a"),
            duration_minutes: 11,
        },
        ActionOption::MovePoint,
    ];
    expected.extend(views());
    assert_eq!(options, expected);
}

#[test]
fn stopped_on_blocked_route_offers_point_move_and_views() {
    use living_world_domain::time::Position;
    let mut character = character_at("a");
    character.position = Position::StoppedOnRoute {
        route: RouteId::new("bc"),
        from: loc("b"),
        to: loc("c"),
        traveled_seconds: 60,
    };
    let mut expected = vec![ActionOption::MovePoint];
    expected.extend(views());
    assert_eq!(options_for(&character, Engagement::Free), expected);
}
