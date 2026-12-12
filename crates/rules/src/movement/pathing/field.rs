//! 이동 환경: 지형 격자 + 도로 칸 + 이동 수단 → 칸별 속도와 선분 소요 시간.

use living_world_domain::map::{GameMap, MapPoint, Terrain, TerrainGrid};

use super::constants::{BASE_ROAD_SPEED_KMH, ROAD_MULTIPLIER, SAMPLE_STEP_KM, SECONDS_PER_HOUR};
use super::mode::ModeProfile;

/// 한 번의 길찾기에 쓰는 읽기 전용 환경.
pub(super) struct Field<'a> {
    grid: &'a TerrainGrid,
    profile: ModeProfile,
    /// 도로가 지나는 칸 (행 우선). 도로를 안 쓰는 이동 수단이면 전부 false.
    road: Vec<bool>,
}

impl<'a> Field<'a> {
    pub(super) fn new(map: &'a GameMap, profile: ModeProfile) -> Field<'a> {
        let size = map.terrain.size();
        let mut road = vec![false; (size * size) as usize];
        if profile.uses_roads {
            for route in map.routes.iter().filter(|route| !route.blocked) {
                let (Some(a), Some(b)) = (map.location(&route.a), map.location(&route.b)) else {
                    continue;
                };
                for point in sample_line(a.point, b.point) {
                    if let Some((cx, cy)) = map.terrain.cell_of(point) {
                        road[(cy * size + cx) as usize] = true;
                    }
                }
            }
        }
        Field {
            grid: &map.terrain,
            profile,
            road,
        }
    }

    pub(super) fn size(&self) -> u32 {
        self.grid.size()
    }

    pub(super) fn cell_of(&self, point: MapPoint) -> Option<(u32, u32)> {
        self.grid.cell_of(point)
    }

    /// 칸의 속도 (km/h). 통행 불가면 `None`.
    pub(super) fn speed_kmh(&self, cx: u32, cy: u32) -> Option<f64> {
        let multiplier = if self.road[(cy * self.size() + cx) as usize] {
            ROAD_MULTIPLIER
        } else {
            (self.profile.terrain_multiplier)(self.grid.get(cx, cy)?)?
        };
        Some(BASE_ROAD_SPEED_KMH * self.profile.speed_multiplier * multiplier)
    }

    /// 좌표 지점의 속도. 범위 밖·통행 불가면 `None`.
    pub(super) fn speed_at(&self, point: MapPoint) -> Option<f64> {
        let (cx, cy) = self.grid.cell_of(point)?;
        self.speed_kmh(cx, cy)
    }

    /// 가장 빠른 칸 속도 (A* 휴리스틱의 상한).
    pub(super) fn max_speed_kmh(&self) -> f64 {
        let road = if self.profile.uses_roads {
            ROAD_MULTIPLIER
        } else {
            0.0
        };
        let fastest = Terrain::ALL
            .iter()
            .filter_map(|&terrain| (self.profile.terrain_multiplier)(terrain))
            .fold(road, f64::max);
        BASE_ROAD_SPEED_KMH * self.profile.speed_multiplier * fastest
    }

    /// 선분 `from→to` 의 소요 초. 표본 중 통행 불가 지점이 있으면 `None`.
    pub(super) fn segment_seconds(&self, from: MapPoint, to: MapPoint) -> Option<f64> {
        let points = sample_line(from, to);
        let step_km = from.distance(to) / (points.len() - 1).max(1) as f64;
        let mut hours = 0.0;
        for pair in points.windows(2) {
            let mid = pair[0].lerp(pair[1], 0.5);
            hours += step_km / self.speed_at(mid)?;
        }
        // 한 점짜리 선분(길이 0)은 시간 0.
        Some(hours * SECONDS_PER_HOUR)
    }
}

/// 선분을 `SAMPLE_STEP_KM` 이하 간격으로 나눈 지점들 (양 끝 포함).
pub(super) fn sample_line(from: MapPoint, to: MapPoint) -> Vec<MapPoint> {
    let parts = (from.distance(to) / SAMPLE_STEP_KM).ceil().max(1.0) as u32;
    (0..=parts)
        .map(|i| from.lerp(to, f64::from(i) / f64::from(parts)))
        .collect()
}
