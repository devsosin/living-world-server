//! 지도 구성 요소 타입 (직렬화되는 정적 데이터).

use serde::{Deserialize, Serialize};

use super::terrain::CellRect;
use crate::ids::{EncounterTableId, LocationId, RegionId, RouteId};

/// 지도 위 좌표 (0~100, 1 단위 = 1 km). 이동 판정·진행 지점 보간에 쓴다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MapPoint {
    pub x: f64,
    pub y: f64,
}

impl MapPoint {
    /// 두 지점 사이 직선 거리 (km).
    pub fn distance(self, other: MapPoint) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }

    /// `self` 에서 `other` 로 `fraction`(0~1) 만큼 간 지점.
    pub fn lerp(self, other: MapPoint, fraction: f64) -> MapPoint {
        MapPoint {
            x: self.x + (other.x - self.x) * fraction,
            y: self.y + (other.y - self.y) * fraction,
        }
    }
}

/// 장소의 성격.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocationKind {
    /// 시작 거점이 될 수 있는 안전한 마을·성문.
    Settlement,
    /// 숲·협곡 등 탐험 지역.
    Wilderness,
    /// 세력 거점.
    Stronghold,
    /// 교역로.
    TradeRoad,
}

impl LocationKind {
    /// 직렬화 이름 (장면 표의 `kind` 조건과 같다).
    pub fn as_str(self) -> &'static str {
        match self {
            LocationKind::Settlement => "settlement",
            LocationKind::Wilderness => "wilderness",
            LocationKind::Stronghold => "stronghold",
            LocationKind::TradeRoad => "trade_road",
        }
    }
}

/// 넓은 지역(왕국, 숲 등).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Region {
    pub id: RegionId,
    pub name: String,
    /// 위험도 (1 안전 ~ 5 극위험).
    pub danger: u8,
    /// 분쟁 지역 여부 (설계상 세력 영향력 표시용).
    pub contested: bool,
    /// 왕국 지역 여부 (D-119 왕국 외곽 장면 판정용). 왕국 정착지 위치는 `locations` 의
    /// `settlement` 중 이 지역 소속 장소의 `point` 로 안다.
    #[serde(default)]
    pub kingdom: bool,
    /// 지역이 차지하는 칸 사각형 (없으면 가장 가까운 장소의 지역으로 본다).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub area: Vec<CellRect>,
}

/// 그래프의 노드.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Location {
    pub id: LocationId,
    pub name: String,
    pub region: RegionId,
    pub kind: LocationKind,
    pub danger: u8,
    /// 조우 테이블. 없으면 조우가 일어나지 않는다.
    pub encounter_table: Option<EncounterTableId>,
    pub point: MapPoint,
}

/// 그래프의 간선(도로). 양방향이다. 거리·소요 시간은 양 끝 장소의 좌표에서 파생한다
/// (좌표가 거리의 단일 기준이다, `GameMap::route_length_km`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Route {
    pub id: RouteId,
    pub a: LocationId,
    pub b: LocationId,
    pub danger: u8,
    /// 차단 여부 (런타임에 사건이 바꾼다).
    pub blocked: bool,
}

impl Route {
    /// `from` 의 반대편 끝. `from` 이 이 경로의 끝이 아니면 `None`.
    pub fn other_end(&self, from: &LocationId) -> Option<&LocationId> {
        if &self.a == from {
            Some(&self.b)
        } else if &self.b == from {
            Some(&self.a)
        } else {
            None
        }
    }
}
