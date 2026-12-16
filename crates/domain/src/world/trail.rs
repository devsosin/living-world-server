//! 흔적 체인 정적 데이터 (design/22, D-031): 순서가 있는 흔적 지점 3개.

use serde::{Deserialize, Serialize};

use super::errors::WorldError;
use super::types::StaticWorld;
use super::validate::ensure_unique;
use crate::ids::{LocationId, TrailId};
use crate::map::MapPoint;
use crate::roamer::{RoamerAnchor, RoamerKind};

/// 체인 하나의 흔적 지점 수.
pub const TRAIL_WAYPOINTS: usize = 3;

/// 지점 1 이 몬스터 앵커에서 떨어질 수 있는 최대 거리 (km): 앵커 배회 반경 3 에 1 을 더한다.
const FIRST_WAYPOINT_MAX_KM: f64 = 4.0;

/// 흔적 체인. 지점 1 은 몬스터 앵커 주변(기존 흔적 단계로 보이는 곳)에 놓는다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trail {
    pub id: TrailId,
    pub waypoints: Vec<MapPoint>,
    /// 체인을 끝까지 따라가면 드러나는 숨은 장소.
    pub hidden_location: LocationId,
    /// 이 체인을 따라가는 데 필요한 추적 숙련. 없으면 연결된 던전 권장 레벨에서 정한다 (D-100).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_tracking: Option<u32>,
}

impl StaticWorld {
    /// 흔적 체인: ID 중복 없음, 지점 3개가 모두 지도 안, 지점 1 은 몬스터 앵커 근처.
    pub(super) fn validate_trails(&self) -> Result<(), WorldError> {
        ensure_unique("흔적 체인", self.trails.iter().map(|t| &t.id.0))?;
        let size = f64::from(self.map.terrain.size());
        for trail in &self.trails {
            let invalid = |why: &str| WorldError::InvalidTrail(format!("{}: {why}", trail.id.0));
            if trail.waypoints.len() != TRAIL_WAYPOINTS {
                return Err(invalid("지점은 3개여야 한다"));
            }
            let outside = trail
                .waypoints
                .iter()
                .any(|p| !(0.0..=size).contains(&p.x) || !(0.0..=size).contains(&p.y));
            if outside {
                return Err(invalid("지점이 지도 밖이다"));
            }
            if !self.near_monster_anchor(trail.waypoints[0]) {
                return Err(invalid("지점 1 이 몬스터 앵커 근처가 아니다"));
            }
        }
        Ok(())
    }

    fn near_monster_anchor(&self, point: MapPoint) -> bool {
        self.roamers
            .iter()
            .filter(|roamer| roamer.kind == RoamerKind::MonsterGroup)
            .filter_map(|roamer| match &roamer.anchor {
                RoamerAnchor::Location { location, .. } => self.map.location(location),
                RoamerAnchor::Route { .. } => None,
            })
            .any(|location| location.point.distance(point) <= FIRST_WAYPOINT_MAX_KM)
    }
}
