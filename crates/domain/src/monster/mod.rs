//! 몬스터 종과 조우 테이블.

mod growth;
mod variant;

use serde::{Deserialize, Serialize};

use crate::ids::{EncounterTableId, MonsterSpeciesId};
use crate::stats::Stats;

pub use growth::SpeciesGrowth;
pub use variant::{TraitEffect, VariantTitleDef, VariantTraitDef};

/// 몬스터 종 정의.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonsterSpecies {
    pub id: MonsterSpeciesId,
    pub name: String,
    /// 포획(테이밍) 가능 여부. 불가 종은 시도 자체를 막는다.
    pub capturable: bool,
    /// 포획 성공률 식의 종 기본률 (06 문서). 불가 종은 0.
    pub base_capture_rate: f64,
    /// 포획 성공률 식의 대상 저항.
    pub capture_resistance: f64,
    pub stats: Stats,
    /// 처치 시 경험치.
    pub exp_reward: u64,
    /// 처치 시 골드.
    pub gold_reward: u32,
    /// 포획 몬스터 성장표. 포획 가능 종은 반드시 있다 (테스트가 검사).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth: Option<SpeciesGrowth>,
    /// 야생 무리 크기 (D-053). 없으면 늘 한 마리다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack: Option<PackRange>,
}

impl MonsterSpecies {
    /// 포획 몬스터의 레벨 `level` 능력치: 종 `stats`(야생과 같은 1레벨 값) + 성장표. 성장표가 없으면 종 `stats` 그대로다.
    pub fn stats_at(&self, level: u32) -> Stats {
        self.growth
            .map_or(self.stats, |growth| growth.stats_at(self.stats, level))
    }
}

/// 조우 테이블의 한 줄: 종과 가중치.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncounterEntry {
    pub species: MonsterSpeciesId,
    pub weight: u32,
}

/// 야생 무리 크기 범위 (D-053, 수치는 가설).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackRange {
    /// 평소 무리의 최소·최대 마릿수 (플레이어 쪽이 감당할 수 있을 때).
    pub min: u32,
    pub max: u32,
    /// 부대가 커졌을 때 늘어나는 마릿수의 상한.
    pub cap: u32,
}

/// 장소가 가리키는 조우 후보 목록.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncounterTable {
    pub id: EncounterTableId,
    pub entries: Vec<EncounterEntry>,
}
