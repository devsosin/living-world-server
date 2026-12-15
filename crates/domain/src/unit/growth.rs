//! 포획 몬스터의 성장 상태. 포획 몬스터가 아니면 모두 비어 있고 JSON 에도 나오지 않는다.

use serde::{Deserialize, Serialize};

use crate::monster::Variant;

/// `Unit` 에 평평하게 놓이는 성장 필드. 비어 있으면(옛 저장본 포함) 레벨 1·경험치 0·유대감 20 으로 본다.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitGrowth {
    /// 레벨 1~10.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    /// 누적 경험치.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp: Option<u64>,
    /// 유대감 0~100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bond: Option<u32>,
    /// 해금한 고유 스킬 ID.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<String>,
    /// 마지막으로 수동 급식(`feed_unit`)을 한 게임 날짜 (`게임 초 ÷ 86400`). 하루 한 번 제한에 쓴다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fed_day: Option<u64>,
    /// 개체 변이 (D-045). 없으면 편차 0 의 일반 개체다. 한 번 정해지면 바뀌지 않고 포획·편입·보류에서 그대로 이어진다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<Variant>,
}

impl UnitGrowth {
    /// 포획 직후의 성장 상태 (레벨 1, 경험치 0, 유대감 20).
    pub fn fresh() -> UnitGrowth {
        UnitGrowth {
            level: Some(1),
            xp: Some(0),
            bond: Some(super::constants::DEFAULT_BOND),
            skills: Vec::new(),
            fed_day: None,
            variant: None,
        }
    }

    /// 레벨 (없으면 1).
    pub fn level_or_default(&self) -> u32 {
        self.level.unwrap_or(1)
    }

    /// 누적 경험치 (없으면 0).
    pub fn xp_or_default(&self) -> u64 {
        self.xp.unwrap_or(0)
    }

    /// 유대감 (없으면 20).
    pub fn bond_or_default(&self) -> u32 {
        self.bond.unwrap_or(super::constants::DEFAULT_BOND)
    }
}
