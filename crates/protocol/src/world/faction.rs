//! 스냅샷의 세력 요약.

use std::collections::BTreeMap;

use living_world_domain::faction::{Diplomacy, Faction};
use living_world_domain::ids::FactionId;
use serde::{Deserialize, Serialize};

/// 서버가 확정한 공개 정보: 자원과 외교 상태.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionView {
    pub id: FactionId,
    pub name: String,
    pub food: u32,
    pub troops: u32,
    /// 상대 세력 ID → `peace`·`tension`·`war`.
    pub diplomacy: BTreeMap<FactionId, Diplomacy>,
}

impl From<&Faction> for FactionView {
    fn from(faction: &Faction) -> FactionView {
        FactionView {
            id: faction.id.clone(),
            name: faction.name.clone(),
            food: faction.resources.food,
            troops: faction.resources.troops,
            diplomacy: faction
                .diplomacy
                .iter()
                .map(|entry| (entry.with.clone(), entry.state))
                .collect(),
        }
    }
}
