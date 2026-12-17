//! 몬스터 종과 조우 테이블.

mod growth;
mod variant;

use serde::{Deserialize, Serialize};

use crate::attributes::Attributes;
use crate::ids::{EncounterTableId, MonsterSpeciesId};
use crate::stats::BaseStats;

pub use growth::SpeciesGrowth;
pub use variant::{
    Rarity, StatRolls, TraitEffect, TraitInfo, UnitTraitDef, Variant, VariantTitleDef,
    VariantTraitDef,
};

/// 이동 속도 % 의 기준값: 종 `speed_percent` 가 없을 때의 값이고 플레이어·용병·병사의 속도다 (D-056).
pub const SPEED_PERCENT_BASE: u32 = 100;

/// 종 `timidity` 가 없을 때의 겁 (D-142, 비포획 종 기본).
pub const TIMIDITY_DEFAULT: u32 = 20;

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
    pub stats: Attributes,
    /// 처치 시 경험치.
    pub exp_reward: u64,
    /// 처치 시 골드.
    pub gold_reward: u32,
    /// 포획 몬스터 성장표. 포획 가능 종은 반드시 있다 (테스트가 검사).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth: Option<SpeciesGrowth>,
    /// 포획 몬스터의 1레벨 기본 스탯 4종 (design/33). 있으면 포획 개체가 스탯 시스템을 쓴다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_stats: Option<BaseStats>,
    /// 레벨당 자동 성장 (1/1000 단위, 희귀도 배율 전). `base_stats` 와 함께 있다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth_milli: Option<BaseStats>,
    /// 야생 무리 크기 (D-053). 없으면 늘 한 마리다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack: Option<PackRange>,
    /// 전투 이동 속도 (기준 100 의 %, D-056). 없으면 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_percent: Option<u32>,
    /// 종 겁 (0~100, D-142): 적의 도주 확률 곱과 포획 보정에 쓴다. 서버 전용이라 스냅샷·API 에 싣지 않는다. 없으면 20.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timidity: Option<u32>,
    /// 이 종의 적이 쓰는 카탈로그 스킬 ID (D-081). 비어 있으면 일반 공격만 한다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<String>,
    /// 우두머리 개체(D-054)가 `skills` 에 더해 쓰는 스킬.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub leader_skills: Vec<String>,
}

impl MonsterSpecies {
    /// 종 겁 (없으면 `TIMIDITY_DEFAULT`).
    pub fn timidity(&self) -> u32 {
        self.timidity.unwrap_or(TIMIDITY_DEFAULT)
    }

    /// 전투 이동 속도 (기준 100 의 %).
    pub fn speed(&self) -> u32 {
        self.speed_percent.unwrap_or(SPEED_PERCENT_BASE)
    }

    /// 포획 몬스터의 레벨 `level` 능력치: 종 `stats`(야생과 같은 1레벨 값) + 성장표. 성장표가 없으면 종 `stats` 그대로다.
    pub fn stats_at(&self, level: u32) -> Attributes {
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

#[cfg(test)]
mod tests {
    use super::*;

    const OLD_ROW: &str = r#"{"id":"wolf","name":"늑대","capturable":true,"base_capture_rate":0.3,"capture_resistance":0.05,"stats":{"max_hp":40,"max_mp":0,"attack":9,"defense":3,"accuracy":6,"evasion":6},"exp_reward":30,"gold_reward":0}"#;

    #[test]
    fn a_row_without_speed_reads_as_the_base_speed() {
        let species: MonsterSpecies = serde_json::from_str(OLD_ROW).unwrap();
        assert_eq!(species.speed_percent, None);
        assert_eq!(species.speed(), SPEED_PERCENT_BASE);
        // 기본값은 다시 쓸 때 나오지 않아 카탈로그 덤프가 바뀌지 않는다.
        assert!(!serde_json::to_string(&species).unwrap().contains("speed"));
    }

    #[test]
    fn a_row_with_speed_keeps_it() {
        let row = OLD_ROW.replace("\"exp_reward\"", "\"speed_percent\":130,\"exp_reward\"");
        let species: MonsterSpecies = serde_json::from_str(&row).unwrap();
        assert_eq!(species.speed(), 130);
    }
}
