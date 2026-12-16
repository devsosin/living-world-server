//! 주점 용병 후보 (design/24, D-089).

use living_world_domain::attributes::Attributes;
use serde::{Deserialize, Serialize};

use crate::ids::{CandidateId, TavernId};

/// 후보를 지금 모집할 수 없는 이유 (서버가 판정한다, 행동 거절과 같은 순서: 레벨 → 슬롯 → 금화).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecruitBlock {
    /// `LEVEL_TOO_LOW`.
    LevelTooLow,
    /// `SQUAD_FULL`.
    SquadFull,
    /// `NOT_ENOUGH_GOLD`.
    NotEnoughGold,
}

/// 모집 후보 (정적 프리셋, 로테이션 없음).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MercenaryCandidate {
    /// `recruit_mercenary` 의 `target_id`.
    pub id: CandidateId,
    pub name: String,
    pub stats: Attributes,
    /// 일급.
    pub wage: u32,
    /// 계약금 (1회).
    pub signing_fee: u32,
    pub required_level: u32,
    /// 지금 모집할 수 없는 이유. 없으면 모집할 수 있다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<RecruitBlock>,
}

/// 스냅샷 `tavern`: 주점이 있는 정착지에 정지해 있을 때만.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TavernView {
    pub tavern_id: TavernId,
    pub candidates: Vec<MercenaryCandidate>,
}
