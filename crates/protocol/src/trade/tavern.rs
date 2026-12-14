//! 주점 용병 후보 (design/24).

use living_world_domain::stats::Stats;
use serde::{Deserialize, Serialize};

use crate::ids::CandidateId;

/// 모집 후보 (정적 프리셋, 로테이션 없음).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MercenaryCandidate {
    /// `recruit_mercenary` 의 `target_id`.
    pub id: CandidateId,
    pub name: String,
    pub stats: Stats,
    /// 일급.
    pub wage: u32,
    /// 계약금 (1회).
    pub signing_fee: u32,
    pub required_level: u32,
}

/// 스냅샷 `tavern`: 주점이 있는 정착지에 정지해 있을 때만.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TavernView {
    pub candidates: Vec<MercenaryCandidate>,
}
