//! 능력치·스탯 구성 목록 (design/33 "설명 가능성"). 값이 어디서 왔는지 보여 주는 읽기 전용 모양이다.
//! 계산은 `living_world_rules::attributes` 가 하고, 스냅샷은 이 타입을 그대로 싣는다.

use serde::{Deserialize, Serialize};

use crate::stats::StatId;

/// 능력치 종류 (구성 목록의 `id`). 전투가 읽는 6종, 파생 3종(치명타·이동 속도·공격 속도), 스태미나 최대치다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttributeId {
    MaxHp,
    MaxMp,
    Attack,
    Defense,
    Accuracy,
    Evasion,
    /// 치명타 확률 (1/100 %p). 민첩에서 나온다.
    CritChance,
    /// 전투 이동 속도 (기준 100 의 %).
    MoveSpeed,
    /// 일반 공격 속도 (기준 100 의 %, 민첩 부분 + 무기 숙련 부분, 공유 상한 125).
    AttackSpeed,
    /// 스태미나 최대치. 체력에서 나온 몫과 걷기 단련 몫으로 이뤄진다.
    StaminaMax,
}

/// 구성 항목의 출처.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartSource {
    /// 스탯에서 식으로 나온 기본값 (`ref` = 쓰인 스탯 ID, 둘이면 `str+agi`).
    Stat,
    /// 착용 장비의 가산 (`ref` = 아이템 ID).
    Gear,
    /// 무기 숙련 퍼센트 보정으로 늘어난 값 (`ref` = 무기 계열).
    Mastery,
    /// 스킬 패시브 (후속).
    Skill,
    /// 단련 패시브 (후속).
    Passive,
}

/// 구성 항목 하나.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributePart {
    pub source: PartSource,
    #[serde(rename = "ref")]
    pub reference: String,
    pub value: i64,
}

/// 능력치 하나와 그 구성. `parts` 의 합이 `value` 이다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributeEntry {
    pub id: AttributeId,
    pub value: u32,
    pub parts: Vec<AttributePart>,
}

/// 스탯 하나의 합계와 구성. 합계에는 수련·숨은 단련으로 얻은 몫도 들어 있지만 구성에는 따로 보이지 않는다
/// (어떤 행동이 스탯을 올렸는지는 숨긴다, design/33 가시성 목록). 그래서 `total >= base + growth + allocated`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatEntry {
    pub id: StatId,
    pub total: u32,
    /// 직업 1레벨 기본값.
    pub base: u32,
    /// 직업 자동 성장(버림).
    pub growth: u32,
    /// 레벨 포인트로 배분한 값.
    pub allocated: u32,
}

/// 배분 미리보기의 한 줄: 이 배분으로 능력치 하나가 `before` 에서 `after` 가 된다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributeChange {
    pub id: AttributeId,
    pub before: u32,
    pub after: u32,
}
