//! 배회 개체의 위치: 월드 시드와 게임 시각만으로 정해지는 순수 함수라 저장하지 않는다.

use std::f64::consts::{PI, TAU};

use living_world_domain::map::{GameMap, MapPoint, Terrain};
use living_world_domain::roamer::{Roamer, RoamerAnchor, RoamerKind};
use living_world_domain::time::GameTime;

use super::constants::{
    CARAVAN_SPEED_KMH, ORBIT_PERIOD_MIN_HOURS, ORBIT_PERIOD_SPREAD_HOURS, ROAMER_SEED_MIX,
    TRAVELLER_SPEED_KMH,
};
use crate::random::{RandomSource, SeededRandom};

const SECONDS_PER_HOUR: f64 = 3_600.0;

/// 개체 하나의 궤도 매개변수: 개체 번호와 월드 시드에서만 나온다.
struct Orbit {
    phase: f64,
    /// 장축·단축 비율 (반경 대비).
    major: f64,
    minor: f64,
    /// 타원이 기운 각도.
    tilt: f64,
    period_hours: f64,
    /// 도는 방향 (+1 시계, -1 반시계).
    direction: f64,
}

impl Orbit {
    fn of(roamer: &Roamer, world_seed: u64) -> Orbit {
        let mut rng =
            SeededRandom::new(world_seed ^ u64::from(roamer.id.0).wrapping_mul(ROAMER_SEED_MIX));
        let phase = rng.next_unit();
        let major = 0.55 + 0.45 * rng.next_unit();
        let minor = 0.35 + 0.4 * rng.next_unit();
        let tilt = rng.next_unit() * PI;
        let period_hours = ORBIT_PERIOD_MIN_HOURS + ORBIT_PERIOD_SPREAD_HOURS * rng.next_unit();
        let direction = if rng.next_unit() < 0.5 { 1.0 } else { -1.0 };
        Orbit {
            phase,
            major,
            minor,
            tilt,
            period_hours,
            direction,
        }
    }
}

/// `now` 의 개체 위치. 이미 쓰러져 재생 전이거나 앵커가 지도에 없으면 `None`.
/// 같은 시드·같은 시각이면 언제나 같은 지점이다.
pub fn roamer_point(
    map: &GameMap,
    roamer: &Roamer,
    world_seed: u64,
    now: GameTime,
) -> Option<MapPoint> {
    if !roamer.alive_at(now) {
        return None;
    }
    let hours = now.0 as f64 / SECONDS_PER_HOUR;
    let orbit = Orbit::of(roamer, world_seed);
    match &roamer.anchor {
        RoamerAnchor::Location {
            location,
            radius_km,
        } => {
            let center = map.location(location)?.point;
            Some(loop_point(map, center, *radius_km, &orbit, hours))
        }
        RoamerAnchor::Route { route } => {
            let route = map.route(route)?;
            let a = map.location(&route.a)?.point;
            let b = map.location(&route.b)?.point;
            Some(shuttle_point(roamer.kind, a, b, &orbit, hours))
        }
    }
}

/// 앵커 중심의 기운 타원 위를 도는 지점. 물 위나 지도 밖이면 중심에 머문다 (닫힌 경로가 끊기지 않게
/// 하는 대신 지나가는 동안의 위치를 단순하게 둔다).
fn loop_point(map: &GameMap, center: MapPoint, radius: f64, orbit: &Orbit, hours: f64) -> MapPoint {
    let theta = TAU * (orbit.phase + orbit.direction * hours / orbit.period_hours);
    let (u, v) = (
        radius * orbit.major * theta.cos(),
        radius * orbit.minor * theta.sin(),
    );
    let point = MapPoint {
        x: center.x + u * orbit.tilt.cos() - v * orbit.tilt.sin(),
        y: center.y + u * orbit.tilt.sin() + v * orbit.tilt.cos(),
    };
    match map.terrain.terrain_at(point) {
        Some(Terrain::Water) | None => center,
        Some(_) => point,
    }
}

/// 노선 양 끝 사이를 일정한 속도로 왕복하는 지점 (끝에서 되돌아온다).
fn shuttle_point(
    kind: RoamerKind,
    a: MapPoint,
    b: MapPoint,
    orbit: &Orbit,
    hours: f64,
) -> MapPoint {
    let speed = match kind {
        RoamerKind::Caravan => CARAVAN_SPEED_KMH,
        _ => TRAVELLER_SPEED_KMH,
    };
    let length = a.distance(b);
    if length == 0.0 {
        return a;
    }
    let period = 2.0 * length / speed;
    let cycle = (orbit.phase + orbit.direction.signum() * hours / period).rem_euclid(1.0);
    let along = if cycle < 0.5 {
        2.0 * cycle
    } else {
        2.0 - 2.0 * cycle
    };
    a.lerp(b, along)
}
