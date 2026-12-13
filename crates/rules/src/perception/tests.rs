use std::slice::from_ref;

use living_world_domain::ids::LocationId;
use living_world_domain::map::{MapPoint, Terrain};
use living_world_domain::roamer::{
    Attitude, Roamer, RoamerAnchor, RoamerId, RoamerKind, RoamerSize, Tier,
};
use living_world_domain::time::{CalendarTime, GameTime};
use living_world_domain::world::{StaticWorld, static_world};

use super::*;

const SEED: u64 = 0x4C57_0001;

fn world() -> StaticWorld {
    static_world().unwrap()
}

fn noon() -> GameTime {
    at_hour(12)
}

fn at_hour(hour: u64) -> GameTime {
    GameTime::from_calendar(CalendarTime {
        year: 1,
        day: 12,
        hour,
        minute: 0,
        second: 0,
    })
    .unwrap()
}

fn viewpoint(point: MapPoint, now: GameTime) -> Viewpoint {
    Viewpoint {
        point,
        previous_point: point,
        now,
    }
}

fn roamer_of(world: &StaticWorld, kind: RoamerKind) -> &Roamer {
    world.roamers.iter().find(|r| r.kind == kind).unwrap()
}

#[test]
fn positions_are_a_pure_function_of_seed_and_time() {
    let world = world();
    for roamer in &world.roamers {
        for hours in [0, 7, 13, 30] {
            let now = GameTime(world.start_time.0 + hours * 3_600);
            let first = roamer_point(&world.map, roamer, SEED, now);
            let second = roamer_point(&world.map, roamer, SEED, now);
            assert_eq!(first, second);
            assert!(first.is_some());
        }
    }
}

#[test]
fn a_different_seed_moves_the_roamers() {
    let world = world();
    let roamer = roamer_of(&world, RoamerKind::MonsterGroup);
    let now = noon();
    assert_ne!(
        roamer_point(&world.map, roamer, SEED, now),
        roamer_point(&world.map, roamer, SEED + 1, now)
    );
}

#[test]
fn location_roamers_stay_within_their_radius() {
    let world = world();
    for roamer in &world.roamers {
        let RoamerAnchor::Location {
            location,
            radius_km,
        } = &roamer.anchor
        else {
            continue;
        };
        let center = world.map.location(location).unwrap().point;
        for step in 0..200u64 {
            let now = GameTime(world.start_time.0 + step * 900);
            let at = roamer_point(&world.map, roamer, SEED, now).unwrap();
            assert!(center.distance(at) <= *radius_km + 1e-9, "{roamer:?}");
        }
    }
}

#[test]
fn route_roamers_walk_back_and_forth_on_their_road() {
    let world = world();
    let roamer = roamer_of(&world, RoamerKind::Traveller);
    let RoamerAnchor::Route { route } = &roamer.anchor else {
        panic!("traveller is route-bound");
    };
    let route = world.map.route(route).unwrap();
    let a = world.map.location(&route.a).unwrap().point;
    let b = world.map.location(&route.b).unwrap().point;
    let length = a.distance(b);
    for step in 0..100u64 {
        let now = GameTime(world.start_time.0 + step * 1_800);
        let at = roamer_point(&world.map, roamer, SEED, now).unwrap();
        // 끝점 사이의 선분 위: 두 끝까지의 거리 합이 길이와 같다.
        assert!((a.distance(at) + at.distance(b) - length).abs() < 1e-6);
    }
}

#[test]
fn a_defeated_roamer_has_no_position_until_it_respawns() {
    let world = world();
    let mut roamer = roamer_of(&world, RoamerKind::MonsterGroup).clone();
    let now = noon();
    roamer.respawn_at = Some(GameTime(now.0 + 6 * 3_600));
    assert!(roamer_point(&world.map, &roamer, SEED, now).is_none());
    assert!(roamer_point(&world.map, &roamer, SEED, GameTime(now.0 + 6 * 3_600)).is_some());
}

#[test]
fn forest_at_night_is_one_kilometre() {
    let radius = effective_radius_km(Terrain::Forest, at_hour(23));
    assert!((radius - 1.0).abs() < 1e-9);
}

#[test]
fn tier_boundaries_follow_the_radius() {
    let r = 6.0;
    let tier = |kind, d| roamer_tier(kind, d, r);
    let monster = RoamerKind::MonsterGroup;
    assert_eq!(tier(monster, 2.0), Some(Tier::Near));
    assert_eq!(tier(monster, 2.01), Some(Tier::Far));
    assert_eq!(tier(monster, 6.0), Some(Tier::Far));
    assert_eq!(tier(monster, 6.01), Some(Tier::Sign));
    assert_eq!(tier(monster, 9.0), Some(Tier::Sign));
    assert_eq!(tier(monster, 9.01), None);
    // 흔적은 몬스터만 남긴다.
    assert_eq!(tier(RoamerKind::Caravan, 7.0), None);
    assert_eq!(tier(RoamerKind::Patrol, 6.01), None);
}

#[test]
fn distances_are_rounded_by_tier() {
    assert_eq!(round_for(Tier::Near, 1.26), 1.5);
    assert_eq!(round_for(Tier::Near, 0.1), 0.5);
    assert_eq!(round_for(Tier::Far, 3.4), 3.0);
    assert_eq!(round_for(Tier::Sign, 4.6), 5.0);
}

/// 월드의 개체를 캐릭터 둘레의 여러 시각에 훑어 본다.
fn scan(world: &StaticWorld, point: MapPoint, terrain: Terrain) -> Vec<Perception> {
    (0..48u64)
        .map(|step| {
            let now = GameTime(at_hour(0).0 + step * 1_800);
            perceive(
                &world.map,
                &world.roamers,
                SEED,
                viewpoint(point, now),
                terrain,
            )
        })
        .collect()
}

#[test]
fn the_same_input_gives_the_same_classification() {
    let world = world();
    let point = MapPoint { x: 31.0, y: 56.0 };
    let first = scan(&world, point, Terrain::Plain);
    assert_eq!(first, scan(&world, point, Terrain::Plain));
    assert!(first.iter().any(|p| !p.sightings.is_empty()));
}

#[test]
fn only_the_near_tier_reveals_size_and_attitude() {
    let world = world();
    let point = MapPoint { x: 32.0, y: 55.0 };
    let mut seen = [false; 3];
    for perception in scan(&world, point, Terrain::Plain) {
        for sighting in perception
            .sightings
            .into_iter()
            .filter(|s| s.kind != SightKind::Landmark)
        {
            match sighting.tier {
                Tier::Near => {
                    seen[0] = true;
                    assert_ne!(sighting.attitude, Attitude::Unknown);
                    assert!(sighting.size.is_some());
                }
                Tier::Far => {
                    seen[1] = true;
                    assert_eq!(sighting.attitude, Attitude::Unknown);
                    assert!(sighting.size.is_none());
                    assert!(
                        ["무리", "사람", "상단"].contains(&sighting.label.as_str())
                            || sighting.kind == SightKind::Landmark
                    );
                }
                Tier::Sign => {
                    seen[2] = true;
                    assert_eq!(sighting.kind, SightKind::Sign);
                    assert_eq!(sighting.attitude, Attitude::Unknown);
                    assert!(["발자국", "연기", "꺾인 가지"].contains(&sighting.label.as_str()));
                }
            }
        }
    }
    assert!(
        seen.iter().all(|s| *s),
        "near·far·sign 모두 나와야 한다: {seen:?}"
    );
}

#[test]
fn sightings_never_carry_coordinates_beyond_rounding() {
    let world = world();
    let point = MapPoint { x: 32.0, y: 55.0 };
    for perception in scan(&world, point, Terrain::Plain) {
        for sighting in &perception.sightings {
            let step = if sighting.tier == Tier::Near {
                0.5
            } else {
                1.0
            };
            let units = sighting.distance_km / step;
            assert!((units - units.round()).abs() < 1e-9, "{sighting:?}");
        }
    }
}

#[test]
fn a_hidden_roamer_is_not_listed() {
    let world = world();
    // 숲·밤의 R 은 1 km: 3 km 밖 개체는 흔적(1.5 km)에도 들지 않는다.
    let lone = Roamer {
        id: RoamerId(99),
        kind: RoamerKind::MonsterGroup,
        anchor: RoamerAnchor::Location {
            location: LocationId::new("gray_gorge"),
            radius_km: 0.5,
        },
        name: "늑대 무리".to_owned(),
        species: None,
        size: RoamerSize::One,
        attitude: Attitude::Hostile,
        faction: None,
        respawn_at: None,
    };
    let far_off = MapPoint { x: 35.0, y: 55.0 };
    let perception = perceive(
        &world.map,
        from_ref(&lone),
        SEED,
        viewpoint(far_off, at_hour(23)),
        Terrain::Forest,
    );
    assert!((perception.radius_km - 1.0).abs() < 1e-9);
    assert!(
        perception
            .sightings
            .iter()
            .all(|s| s.subject != Subject::Roamer(RoamerId(99)))
    );
}

#[test]
fn the_place_you_stand_on_is_not_listed() {
    let world = world();
    let gate = world.map.location(&world.start_location).unwrap().point;
    let perception = perceive(
        &world.map,
        &[],
        SEED,
        viewpoint(gate, noon()),
        Terrain::Plain,
    );
    assert!(
        perception
            .sightings
            .iter()
            .all(|s| s.subject != Subject::Landmark(world.start_location.clone()))
    );
}

#[test]
fn trend_compares_with_the_previous_judgement() {
    let world = world();
    let roamer = roamer_of(&world, RoamerKind::Traveller);
    let now = noon();
    let at = roamer_point(&world.map, roamer, SEED, now).unwrap();
    // 개체 바로 옆에 서면 추이는 드러난다 (정지 중이라 이전 위치도 같다).
    let perception = perceive(
        &world.map,
        from_ref(roamer),
        SEED,
        viewpoint(at, now),
        Terrain::Plain,
    );
    let sighting = &perception.sightings[0];
    assert_eq!(sighting.tier, Tier::Near);
    assert!(sighting.trend.is_some());
}
