//! 발견한 장소와 흔적 체인 (D-031: 발견 기록은 캐릭터별).

use living_world_domain::map::{Bearing, MapPoint};
use serde::{Deserialize, Serialize};

use crate::ids::{PlaceId, TrailId};

/// 숨은 장소 종류. PHASE 2 는 던전뿐이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaceKind {
    Dungeon,
}

/// 발견한 숨은 장소 (`places.discovered_places[]`, `place_discovered.place`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiscoveredPlace {
    pub id: PlaceId,
    pub name: String,
    pub kind: PlaceKind,
    pub point: MapPoint,
}

/// 다음 흔적 지점의 방위·거리 힌트 ("북동쪽 4 km 어딘가").
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TrailHint {
    pub bearing: Bearing,
    pub distance_km: f64,
}

/// 진행 중인 흔적 체인.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrailView {
    pub trail_id: TrailId,
    /// 지금까지 모은 단서.
    pub clues: u32,
    /// 장소가 드러나는 데 필요한 단서 (기본 3, `tracking` 숙련 3 이상이면 2).
    pub needed: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<TrailHint>,
}

/// 스냅샷 `places`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlacesView {
    #[serde(default)]
    pub discovered_places: Vec<DiscoveredPlace>,
    #[serde(default)]
    pub trails: Vec<TrailView>,
}
