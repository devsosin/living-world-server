//! 주점 용병 후보 (design/24, D-089).

use living_world_domain::attributes::Attributes;
use living_world_domain::stats::BaseStats;
use living_world_domain::unit::UnitRarity;
use serde::{Deserialize, Serialize};

use crate::ids::{CandidateId, TavernId};
use crate::squad::JobSummary;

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
    /// 일급 (직업이 있는 후보는 희귀도 배율을 곱한 값, 고용하면 이 값을 낸다).
    pub wage: u32,
    /// 계약금 (1회, 직업이 있는 후보는 희귀도 배율을 곱한 값).
    pub signing_fee: u32,
    pub required_level: u32,
    /// 지금 모집할 수 없는 이유. 없으면 모집할 수 있다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<RecruitBlock>,
    /// 고용했을 때 나올 희귀도 (월드 시드·후보·칸·다음 유닛 ID 로 정해지는 결정론 값, 천장 없음). 직업이 없는 옛 후보는 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rarity: Option<UnitRarity>,
    /// 직업 (1단계 행).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<JobSummary>,
    /// 희귀도 배율 전 계약금·일급.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_signing_fee: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_wage: Option<u32>,
    /// 1레벨 기본 스탯 4종 (직업 행).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_stats: Option<BaseStats>,
    /// 1레벨 능력치 (기본 스탯에서 식으로 나온 값, 고용 직후 값과 같다).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_stats: Option<Attributes>,
}

/// 스냅샷 `tavern`: 주점이 있는 정착지에 정지해 있을 때만.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TavernView {
    pub tavern_id: TavernId,
    pub candidates: Vec<MercenaryCandidate>,
}
