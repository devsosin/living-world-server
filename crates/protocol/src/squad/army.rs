//! 부대 스냅샷: 도메인 `Army` 에 PHASE 2 값이 붙는다.

use living_world_domain::unit::{Army, Unit};
use serde::{Deserialize, Serialize};

use super::upkeep::UpkeepPreview;

/// 유닛 사기 기본값 (옛 저장본·포획 직후).
pub const DEFAULT_MORALE: u32 = 70;

/// 유닛 + 사기·일급. 기존 `Unit` 필드는 그대로 평평하게 놓인다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitView {
    #[serde(flatten)]
    pub unit: Unit,
    /// 0~100. 서버가 모르면 생략(읽는 쪽은 70 으로 본다).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morale: Option<u32>,
    /// 용병의 일급. 포획 몬스터는 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wage: Option<u32>,
}

impl From<&Unit> for UnitView {
    fn from(unit: &Unit) -> UnitView {
        UnitView {
            unit: unit.clone(),
            morale: None,
            wage: None,
        }
    }
}

/// 스냅샷 `army`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArmyView {
    pub units: Vec<UnitView>,
    /// 지휘 상한(슬롯 수). 생략하면 기존 규칙의 상한.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots_cap: Option<u32>,
    /// 다음 정산 예상.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upkeep_preview: Option<UpkeepPreview>,
}

impl From<&Army> for ArmyView {
    fn from(army: &Army) -> ArmyView {
        ArmyView {
            units: army.units().iter().map(UnitView::from).collect(),
            slots_cap: u32::try_from(army.capacity()).ok(),
            upkeep_preview: None,
        }
    }
}
