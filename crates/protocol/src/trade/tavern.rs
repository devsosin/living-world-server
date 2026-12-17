//! 주점 용병 후보 (design/24, D-089).

use living_world_domain::attributes::Attributes;
use living_world_domain::unit::UnitRarity;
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

/// 모집 후보 (정적 프리셋, 로테이션 없음). 희귀도·직업·기본 스탯은 고용 전에 보이지 않는다 (가챠식, 고용 결과 이벤트로 공개).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MercenaryCandidate {
    /// `recruit_mercenary` 의 `target_id`.
    pub id: CandidateId,
    pub name: String,
    pub stats: Attributes,
    /// 기준 일급 (고용한 유닛의 일급은 희귀도 배율을 곱해 고용 뒤에 정해진다).
    pub wage: u32,
    /// 계약금 (1회, 희귀도와 무관한 고정 값).
    pub signing_fee: u32,
    pub required_level: u32,
    /// 지금 모집할 수 없는 이유. 없으면 모집할 수 있다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<RecruitBlock>,
}

/// 고용 때 나올 희귀도 하나의 확률 (천장 없음).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RarityOdds {
    pub rarity: UnitRarity,
    /// 확률 (1/1000, 전체 합 1000).
    pub permille: u32,
}

/// 스냅샷 `tavern`: 주점이 있는 정착지에 정지해 있을 때만.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TavernView {
    pub tavern_id: TavernId,
    pub candidates: Vec<MercenaryCandidate>,
    /// 고용 때 나올 희귀도의 전체 확률표 (모든 후보 공통, 낮은 희귀도부터). 희귀도·직업은 고용해야 알 수 있다.
    pub rarity_odds: Vec<RarityOdds>,
}
