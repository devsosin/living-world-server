//! 부대 스냅샷: 도메인 `Army` 에 PHASE 2 값이 붙는다.

use living_world_domain::character::{MAX_LEVEL, exp_for_level};
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::unit::{Army, Unit, UnitKind};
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
    /// 포획 몬스터의 종 ID. 포획 몬스터가 아니면 성장 필드 전체가 없다 (design/26).
    /// `level`·`xp`·`bond`·`skills` 는 `Unit`(평평하게 놓임)이 싣는다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub species: Option<MonsterSpeciesId>,
    /// 다음 레벨까지 남은 경험치. 최고 레벨이면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp_to_next: Option<u64>,
    /// 플레이어 레벨 기준의 레벨 상한. `level` 이 이 값에 닿으면 경험치가 쌓이지 않는다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_cap: Option<u32>,
}

impl From<&Unit> for UnitView {
    fn from(unit: &Unit) -> UnitView {
        let species = match &unit.kind {
            UnitKind::CapturedMonster { species } => Some(species.clone()),
            UnitKind::Mercenary | UnitKind::Soldier => None,
        };
        let xp_to_next = species.as_ref().and_then(|_| {
            let level = unit.growth.level_or_default();
            (level < MAX_LEVEL)
                .then(|| exp_for_level(level + 1).saturating_sub(unit.growth.xp_or_default()))
        });
        UnitView {
            unit: unit.clone(),
            morale: None,
            wage: None,
            species,
            xp_to_next,
            level_cap: None,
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
