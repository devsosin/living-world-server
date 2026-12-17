//! 정착지 주점 정의 (design/24): 정적 용병 프리셋과 고정 가격, 로테이션 없음.

use serde::{Deserialize, Serialize};

use crate::attributes::Attributes;
use crate::ids::LocationId;
use crate::stats::BaseStats;

/// 용병 프리셋 하나: 계약금(1회)·일급·모집 가능 레벨.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MercenaryPreset {
    pub id: String,
    pub name: String,
    pub stats: Attributes,
    /// 일일 정산 급여.
    pub wage: u32,
    /// 모집 때 한 번 내는 금화. 해고해도 돌려주지 않는다.
    pub signing_fee: u32,
    pub required_level: u32,
    /// 1레벨 기본 스탯 4종. 있으면 고용한 용병이 스탯 시스템을 쓴다 (`stats` 는 표시·옛 경로용으로 남는다).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_stats: Option<BaseStats>,
    /// 레벨당 자동 성장 (1/1000 단위, 희귀도 배율 전).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth_milli: Option<BaseStats>,
}

/// 정착지 하나의 주점. 후보는 정적이고 모집해도 줄어들지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tavern {
    pub id: String,
    pub location: LocationId,
    pub candidates: Vec<MercenaryPreset>,
}

impl Tavern {
    /// ID 로 후보를 찾는다.
    pub fn candidate(&self, id: &str) -> Option<&MercenaryPreset> {
        self.candidates.iter().find(|preset| preset.id == id)
    }
}
