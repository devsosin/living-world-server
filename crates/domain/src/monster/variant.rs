//! 개체 변이 (D-045 B): 변이 값(등급·칭호·특성·편차)과 카탈로그 행의 모양 (칭호·특성, design/26·27).
//! 특성 효과 유형(`TraitEffect`)마다 `rules::variant` 에 핸들러 하나가 있고, 유형을 더하면 그 `match` 가 컴파일 오류로 알려 준다.

use serde::{Deserialize, Serialize};

use crate::attributes::Attributes;
use crate::character::StatKind;
use crate::ids::MonsterSpeciesId;

/// 희귀 등급. 일반 개체는 등급이 없다 (V1-A: `Variant.rarity` 가 `None`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    /// 특이: 특성 1개.
    Uncommon,
    /// 희귀: 특성 2개.
    Rare,
    /// 전설: 특성 2개.
    Legendary,
}

/// 능력치 편차: 5종 각각 −8~+8 정수 퍼센트 (최대 MP 는 0 이라 없다).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatRolls {
    pub max_hp: i8,
    pub attack: i8,
    pub defense: i8,
    pub accuracy: i8,
    pub evasion: i8,
}

impl StatRolls {
    /// `base` 에 편차를 곱한 개체 기본 능력치: `round(기본 × (100 + 편차) ÷ 100)`. 최대 MP 는 그대로다.
    pub fn apply(self, base: Attributes) -> Attributes {
        let scale = |value: u32, roll: i8| {
            let factor = u64::try_from(100 + i64::from(roll)).unwrap_or(0);
            u32::try_from((u64::from(value) * factor + 50) / 100).unwrap_or(u32::MAX)
        };
        Attributes {
            max_hp: scale(base.max_hp, self.max_hp),
            max_mp: base.max_mp,
            attack: scale(base.attack, self.attack),
            defense: scale(base.defense, self.defense),
            accuracy: scale(base.accuracy, self.accuracy),
            evasion: scale(base.evasion, self.evasion),
        }
    }
}

/// 개체가 가진 특성 한 개 (와이어 모양). 이름·설명은 태어날 때의 문구를 그대로 저장한다 (D-045: 값은 불변).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraitInfo {
    pub id: String,
    pub name: String,
    pub description: String,
}

/// 개체 변이 (D-045 B, V1-A). 서버가 태어날 때 정해 저장하는 불변 값이고 와이어에도 같은 모양으로 나간다.
/// 값이 없는 개체(옛 저장본)는 편차 0 의 일반 개체다. 일반 개체는 `rarity` 없이 편차(`stat_rolls`)만 가진다.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Variant {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rarity: Option<Rarity>,
    /// 서버가 만든 한국어 칭호 (특이 이상).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traits: Vec<TraitInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stat_rolls: Option<StatRolls>,
}

impl Variant {
    /// 특이 이상 개체인가 (`notable` 힌트·한 줄 알림의 기준).
    pub fn is_notable(&self) -> bool {
        self.rarity.is_some()
    }
}

/// 조회용 특성 정의 (스냅샷 `catalog.unit_traits[]` 의 모양).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitTraitDef {
    pub id: String,
    pub species: MonsterSpeciesId,
    pub name: String,
    pub description: String,
}

/// 특성 효과 유형 (D-046: 카탈로그 행의 `effects[]`). 유형마다 `rules` 에 핸들러 하나를 둔다.
/// 값은 특이(×1.0) 기준이고 희귀 ×1.5·전설 ×2.0 으로 커진다 (정수, 소수 버림).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum TraitEffect {
    /// 능력치 `stat` 을 `percent`% 올린다 (개체 기본과 레벨 성장 뒤 값에 같은 비율).
    StatPercent { stat: StatKind, percent: u32 },
    /// 치명타 확률을 `points`%p 올린다.
    CritChance { points: u32 },
    /// 이동 속도를 `percent`% 올린다 (종 `speed_percent` 위에 곱한다).
    MoveSpeedPercent { percent: u32 },
    /// 고유 스킬 `skill`(`pack_hunt`·`charge`)의 위력을 공격력 대비 `percent`%p 올린다. 스킬이 해금된 유닛만 뜻이 있다.
    SkillPower { skill: String, percent: u32 },
    /// 고유 스킬 `skill` 의 재사용 대기를 `percent`% 줄인다.
    SkillCooldownCut { skill: String, percent: u32 },
    /// 처치 때 드롭 골드를 `percent`% 늘린다.
    DropGoldPercent { percent: u32 },
}

/// 개체 특성 하나 (`catalog.variant_traits`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VariantTraitDef {
    pub id: String,
    /// 이 특성이 붙을 수 있는 종.
    pub species: MonsterSpeciesId,
    pub name: String,
    /// 설명 문구. `{}` 는 첫 효과의 (등급 배율을 곱한) 값으로 바뀐다.
    pub description: String,
    /// 효과들. 각각 `type` 을 가진다.
    pub effects: Vec<TraitEffect>,
}

/// 개체 변이 칭호 (`catalog.variant_titles`): 서버가 만든 한국어 칭호의 재료.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VariantTitleDef {
    pub id: String,
    pub name: String,
}
