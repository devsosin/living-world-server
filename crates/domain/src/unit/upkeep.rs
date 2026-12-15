//! 유닛의 사기·일급 상태 (design/24). 비어 있으면(옛 저장본 포함) 사기 70·급여 없음으로 본다.

use serde::{Deserialize, Serialize};

use super::constants::{DEFAULT_MORALE, MORALE_MAX};

/// `Unit` 에 평평하게 놓이는 부대 유지 필드. 기본값이면 JSON 에도 나오지 않아 옛 저장본과 같은 모양이다.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitUpkeep {
    /// 사기 0~100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morale: Option<u32>,
    /// 용병의 일급(금화). 포획 몬스터·사병은 없다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wage: Option<u32>,
    /// 용병을 고용한 게임 시각(초).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hired_at: Option<u64>,
}

impl UnitUpkeep {
    /// 사기 (없으면 70).
    pub fn morale_or_default(&self) -> u32 {
        self.morale.unwrap_or(DEFAULT_MORALE).min(MORALE_MAX)
    }
}
