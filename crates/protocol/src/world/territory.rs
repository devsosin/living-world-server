//! 스냅샷의 영토 요약 (D-008 최소 모델).

use living_world_domain::ids::{FactionId, RegionId};
use living_world_domain::territory::Territory;
use serde::{Deserialize, Serialize};

/// 지역 하나의 통제 상태.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerritoryView {
    pub region_id: RegionId,
    /// 통제 세력.
    pub controller: FactionId,
    /// 안정도 0~100.
    pub stability: u8,
    pub contested: bool,
    /// 주둔 병력.
    pub garrison: u32,
}

impl From<&Territory> for TerritoryView {
    fn from(territory: &Territory) -> TerritoryView {
        TerritoryView {
            region_id: territory.region.clone(),
            controller: territory.controller.clone(),
            stability: territory.stability,
            contested: territory.contested,
            garrison: territory.garrison,
        }
    }
}
