//! 발견한 스킬의 정의와 숙련 진행 (D-035·D-037·D-039).

use std::collections::BTreeMap;

use living_world_domain::ids::SkillId;
use serde::{Deserialize, Serialize};

use crate::item::WeaponType;

/// 스킬 분류 (표시용).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillKind {
    Active,
    Passive,
    Exploration,
    Support,
}

/// 스킬 사용 요건이 가리키는 능력치 (D-039).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatKey {
    MaxHp,
    MaxMp,
    Attack,
    Defense,
    Accuracy,
    Evasion,
}

/// 스냅샷 `catalog.skills[]` 항목. **발견한 스킬만** 담긴다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillDef {
    pub id: SkillId,
    pub name: String,
    pub kind: SkillKind,
    /// 설명 (서버 템플릿).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// 최소 능력치 요건. 발견 뒤 공개된다. 없으면 생략.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub requirements: BTreeMap<StatKey, u32>,
    /// 숙련 단계별 효과 문장 (D-037: 다음 단계가 무엇을 여는지는 알리지 않으므로 이미 도달한 단계까지만 쓴다).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mastery_effects: Vec<String>,
    /// 아이콘 해시 12자리. 없으면 생략 (클라이언트는 일반 아이콘).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// 모호한 습득 힌트 (D-074·D-080). 본 적만 있는 스킬(`learned: false`)에만 실린다. 조건은 보내지 않는다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// 익혔는가 (사용 가능). `false` 면 도감에서 본 적만 있는 스킬이라 쓸 수 없다 (D-068). 생략하면 익힘(옛 서버 호환).
    #[serde(default = "learned_default")]
    pub learned: bool,
    /// 지금 쓸 수 있는가. 무기 기술(`requires_weapon`)인데 그 계열 무기를 들고 있지 않으면 `false` 라 클라이언트가 흐리게 보인다. `true` 면 생략한다(옛 서버 호환).
    #[serde(default = "learned_default", skip_serializing_if = "is_true")]
    pub usable: bool,
    /// 무기 기술이 요구하는 무기 계열 (`sword`·`bow`…). 주문·계열 없는 스킬은 생략. `usable: false` 의 이유다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires_weapon: Option<WeaponType>,
}

/// 다음 숙련 단계까지의 모호한 채움: 0·0.25·0.5·0.75 (D-037). 카운터·임계는 보내지 않는다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MasteryFill(f64);

impl MasteryFill {
    /// 실제 진행 비율(0 이상 1 미만)을 4칸으로 내림해 양자화한다. 1 이상이면 0.75 로 막는다.
    pub fn from_ratio(ratio: f64) -> MasteryFill {
        let step = (ratio.clamp(0.0, 1.0) * 4.0).floor().min(3.0);
        MasteryFill(step / 4.0)
    }

    pub fn value(self) -> f64 {
        self.0
    }
}

/// `character.skill_progress[]` 항목: `{skill, mastery, fill}`. 최고 단계면 `fill` 은 생략한다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillProgress {
    pub skill: SkillId,
    /// 숙련 단계 1~5.
    pub mastery: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<MasteryFill>,
}

fn learned_default() -> bool {
    true
}

fn is_true(value: &bool) -> bool {
    *value
}
