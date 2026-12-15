//! 지각: 캐릭터 둘레에서 무엇이 보이는지와 그 표시 정밀도 (D-011). 좌표는 내보내지 않고
//! 방위(8방위)와 반올림한 거리만 준다.

use living_world_domain::ids::{LocationId, TrailId};
use living_world_domain::map::{Bearing, GameMap, MapPoint, Terrain};
use living_world_domain::roamer::{
    Attitude, Roamer, RoamerId, RoamerKind, RoamerSize, Tier, Trend,
};
use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};

use super::constants::{
    FAR_ROUND_KM, LANDMARK_HERE_KM, NEAR_DIVISOR, NEAR_ROUND_KM, OUTER_FACTOR, TREND_EPSILON_KM,
    TREND_WINDOW_MINUTES,
};
use super::labels::{far_label, sign_label};
use super::position::roamer_point;
use super::radius::effective_radius_scaled;
use super::trace::trace_discovered;

/// 보는 쪽: 지금 선 지점·시각과, 직전 판정(`TREND_WINDOW_MINUTES` 전)에 서 있던 지점.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewpoint {
    pub point: MapPoint,
    pub previous_point: MapPoint,
    pub now: GameTime,
}

/// 보이는 것의 정체.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    Roamer(RoamerId),
    Landmark(LocationId),
    /// 흔적 체인의 지점 (`index` 는 0 부터).
    Trail {
        trail: TrailId,
        index: usize,
    },
}

/// 보이는 것의 종류. 지각 범위 밖 단계에서는 몬스터가 `Sign`(흔적)으로만 나온다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SightKind {
    Roamer(RoamerKind),
    Landmark,
    Sign,
}

/// 주변 항목 하나. 정확한 좌표나 단계가 허용하지 않는 정보(규모·태도)는 담지 않는다.
#[derive(Debug, Clone, PartialEq)]
pub struct Sighting {
    pub subject: Subject,
    pub kind: SightKind,
    pub tier: Tier,
    pub label: String,
    pub size: Option<RoamerSize>,
    pub attitude: Attitude,
    pub bearing: Bearing,
    /// 가까움은 0.5 km, 그 밖은 1 km 로 반올림한 거리.
    pub distance_km: f64,
    pub trend: Option<Trend>,
}

/// 한 시점의 지각 결과: 유효 반경과 가까운 순 항목.
#[derive(Debug, Clone, PartialEq)]
pub struct Perception {
    pub radius_km: f64,
    pub sightings: Vec<Sighting>,
}

/// `viewpoint` 에서 보이는 것을 계산한다 (걷기: 흔적을 늘 본다). 같은 입력이면 같은 결과다.
/// `terrain` 은 캐릭터가 선 칸의 지형이다.
pub fn perceive(
    map: &GameMap,
    roamers: &[Roamer],
    world_seed: u64,
    viewpoint: Viewpoint,
    terrain: Terrain,
) -> Perception {
    perceive_with(map, roamers, world_seed, viewpoint, terrain, 1.0)
}

/// `perceive` 에 흔적 발견 배율(`trace_discovery_factor`)을 더한 것. 배율 미만으로 굴려 안 걸린
/// 흔적(sign 단계)은 목록에서 빠진다. 가까움·먼 곳 단계는 영향이 없다 (조우 확률도 그대로다).
pub fn perceive_with(
    map: &GameMap,
    roamers: &[Roamer],
    world_seed: u64,
    viewpoint: Viewpoint,
    terrain: Terrain,
    trace_factor: f64,
) -> Perception {
    perceive_scaled(
        map,
        roamers,
        world_seed,
        viewpoint,
        terrain,
        trace_factor,
        1.0,
    )
}

/// `perceive_with` 에 반경 배율(정찰 숙련)을 더한 것.
pub fn perceive_scaled(
    map: &GameMap,
    roamers: &[Roamer],
    world_seed: u64,
    viewpoint: Viewpoint,
    terrain: Terrain,
    trace_factor: f64,
    radius_factor: f64,
) -> Perception {
    let radius = effective_radius_scaled(terrain, viewpoint.now, radius_factor);
    let mut found: Vec<(f64, u64, Sighting)> = Vec::new();
    for roamer in roamers {
        if let Some((distance, sighting)) =
            sight_roamer(map, roamer, world_seed, viewpoint, radius, trace_factor)
        {
            found.push((distance, u64::from(roamer.id.0), sighting));
        }
    }
    for location in &map.locations {
        let distance = viewpoint.point.distance(location.point);
        if distance < LANDMARK_HERE_KM || distance > radius * OUTER_FACTOR {
            continue;
        }
        let tier = if distance <= radius {
            Tier::Near
        } else {
            Tier::Far
        };
        found.push((
            distance,
            u64::MAX,
            Sighting {
                subject: Subject::Landmark(location.id.clone()),
                kind: SightKind::Landmark,
                tier,
                label: location.name.clone(),
                size: None,
                attitude: Attitude::Neutral,
                bearing: Bearing::between(viewpoint.point, location.point),
                distance_km: round_for(tier, distance),
                trend: None,
            },
        ));
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    Perception {
        radius_km: radius,
        sightings: found.into_iter().map(|(_, _, sighting)| sighting).collect(),
    }
}

fn sight_roamer(
    map: &GameMap,
    roamer: &Roamer,
    world_seed: u64,
    view: Viewpoint,
    radius: f64,
    trace_factor: f64,
) -> Option<(f64, Sighting)> {
    let at = roamer_point(map, roamer, world_seed, view.now)?;
    let distance = view.point.distance(at);
    let tier = roamer_tier(roamer.kind, distance, radius)?;
    if tier == Tier::Sign && !trace_discovered(world_seed, roamer.id, view.now, trace_factor) {
        return None;
    }
    let near = tier == Tier::Near;
    let (kind, label) = match tier {
        Tier::Sign => (SightKind::Sign, sign_label(roamer.id).to_owned()),
        Tier::Far => (
            SightKind::Roamer(roamer.kind),
            far_label(roamer.kind).to_owned(),
        ),
        Tier::Near => (SightKind::Roamer(roamer.kind), roamer.name.clone()),
    };
    Some((
        distance,
        Sighting {
            subject: Subject::Roamer(roamer.id),
            kind,
            tier,
            label,
            size: near.then_some(roamer.size),
            attitude: if near {
                roamer.attitude
            } else {
                Attitude::Unknown
            },
            bearing: Bearing::between(view.point, at),
            distance_km: round_for(tier, distance),
            trend: (tier != Tier::Sign)
                .then(|| trend_of(map, roamer, world_seed, view, distance))
                .flatten(),
        },
    ))
}

/// 거리와 반경으로 본 표시 단계: `R/3` 안 가까움, `R` 안 먼 곳, `R~1.5R` 은 몬스터 흔적만.
pub fn roamer_tier(kind: RoamerKind, distance_km: f64, radius_km: f64) -> Option<Tier> {
    if distance_km <= radius_km / NEAR_DIVISOR {
        Some(Tier::Near)
    } else if distance_km <= radius_km {
        Some(Tier::Far)
    } else if kind == RoamerKind::MonsterGroup && distance_km <= radius_km * OUTER_FACTOR {
        Some(Tier::Sign)
    } else {
        None
    }
}

/// 단계에 맞춰 반올림한 거리 (가까움은 0.5 km 단위이고 0 이 되지 않는다).
pub fn round_for(tier: Tier, distance_km: f64) -> f64 {
    match tier {
        Tier::Near => ((distance_km / NEAR_ROUND_KM).round() * NEAR_ROUND_KM).max(NEAR_ROUND_KM),
        Tier::Far | Tier::Sign => (distance_km / FAR_ROUND_KM).round() * FAR_ROUND_KM,
    }
}

/// 직전 판정(10분 전)의 거리와 비교한 추이. 그때 개체가 없었으면 `None`.
fn trend_of(
    map: &GameMap,
    roamer: &Roamer,
    world_seed: u64,
    view: Viewpoint,
    distance: f64,
) -> Option<Trend> {
    let before = GameTime(
        view.now
            .0
            .saturating_sub(TREND_WINDOW_MINUTES * SECONDS_PER_MINUTE),
    );
    let was = view
        .previous_point
        .distance(roamer_point(map, roamer, world_seed, before)?);
    Some(if distance < was - TREND_EPSILON_KM {
        Trend::Approaching
    } else if distance > was + TREND_EPSILON_KM {
        Trend::Receding
    } else {
        Trend::Steady
    })
}
