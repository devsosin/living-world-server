//! 파티 공동 이동 (D-187): 가장 느린 멤버의 시간표를 모두가 따르고 스태미나만 각자의 값이다.

use living_world_domain::character::{Character, Stamina};
use living_world_domain::map::MapPoint;
use living_world_domain::time::GameTime;

use crate::movement::*;
use crate::state::Engagement;
use crate::tests::{character_at, line_map};

const T0: GameTime = GameTime(1_000);
const TARGET: MapPoint = MapPoint { x: 2.0, y: 0.0 };

fn member(stamina: u32) -> Character {
    let mut character = character_at("a");
    character.stamina = Some(Stamina {
        current: stamina,
        max: 100,
    });
    character
}

fn plan(members: &[Character], mode: MovementMode) -> Result<PartyPlan, MoveError> {
    plan_party_move(&line_map(), members, TARGET, mode, T0)
}

#[test]
fn walking_together_is_one_shared_timetable() {
    let plan = plan(&[member(100), member(40)], MovementMode::Walk).unwrap();
    assert_eq!(plan.travels.len(), 2);
    assert!(plan.travels[0].same_course(&plan.travels[1]));
    assert_eq!(plan.travels[0].total_seconds(), 1_800);
    // 스태미나는 각자의 값이다.
    assert_eq!(plan.travels[1].start_stamina.unwrap().current, 40);
}

#[test]
fn the_member_who_runs_dry_first_slows_the_whole_party() {
    // 달리기로 가면 스태미나가 적은 멤버가 먼저 바닥나 걷기로 내려가고 파티는 그 시간표를 따른다.
    let plan = plan(&[member(100), member(3), member(100)], MovementMode::Run).unwrap();
    assert_eq!(plan.slowest, 1);
    let alone = plan_free_move(
        &line_map(),
        &member(100),
        Engagement::Free,
        TARGET,
        MovementMode::Run,
        T0,
    )
    .unwrap();
    assert!(plan.travels[1].total_seconds() > alone.total_seconds());
    for travel in &plan.travels {
        assert!(travel.same_course(&plan.travels[1]));
        assert_eq!(travel.arrives_at(), plan.travels[1].arrives_at());
    }
    assert!(plan.travels[1].average_speed_kmh() < alone.average_speed_kmh());
}

#[test]
fn a_tie_goes_to_the_first_member() {
    let plan = plan(&[member(100), member(100)], MovementMode::Run).unwrap();
    assert_eq!(plan.slowest, 0);
}

#[test]
fn a_member_who_toggles_the_mode_leaves_the_course() {
    let plan = plan(&[member(100), member(100)], MovementMode::Run).unwrap();
    let walking = plan.travels[1]
        .with_mode(GameTime(T0.0 + 10), MovementMode::Walk)
        .unwrap();
    assert!(!plan.travels[0].same_course(&walking));
}

#[test]
fn members_must_stand_together_and_the_path_must_exist() {
    let mut apart = member(100);
    apart.position = character_at("b").position;
    assert_eq!(
        plan(&[member(100), apart], MovementMode::Walk).unwrap_err(),
        MoveError::InconsistentPosition
    );
    assert_eq!(
        plan(&[], MovementMode::Walk).unwrap_err(),
        MoveError::InconsistentPosition
    );
    assert_eq!(
        plan_party_move(
            &line_map(),
            &[member(100)],
            MapPoint { x: -1.0, y: 0.0 },
            MovementMode::Walk,
            T0
        )
        .unwrap_err(),
        MoveError::OutOfBounds
    );
}
