//! 부대 스냅샷: 도메인 `Army` 에 PHASE 2 값이 붙는다.

use living_world_domain::character::{MAX_LEVEL, exp_for_level};
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::unit::{Army, Unit, UnitKind};
use living_world_rules::army::battle_ready;
use serde::{Deserialize, Serialize};

use super::upkeep::UpkeepPreview;

pub use living_world_domain::unit::DEFAULT_MORALE;

/// 유닛 + 스냅샷 전용 값. `Unit` 필드(사기 `morale`·용병 `wage` 포함)는 그대로 평평하게 놓인다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitView {
    #[serde(flatten)]
    pub unit: Unit,
    /// 포획 몬스터의 종 ID. 포획 몬스터가 아니면 성장 필드 전체가 없다 (design/26).
    /// `level`·`xp`·`bond`·`skills` 는 `Unit`(평평하게 놓임)이 싣는다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub species: Option<MonsterSpeciesId>,
    /// 지금 전투에 나갈 수 있는가: 준비 상태(부상 아님)·HP 1 이상·사기 20 이상 (design/24). 서버가 전투 로스터를
    /// 짜는 규칙(`rules::army::battle_ready`)과 같은 값이다. 클라이언트는 상태·사기로 추측하지 않는다.
    #[serde(default)]
    pub battle_ready: bool,
    /// 지금 `feed_unit` 을 보낼 수 있는가 (포획 몬스터만: 식량 1 이상·준비 상태·오늘 급식 전). 스냅샷이 채운다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_feed: Option<bool>,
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
            species,
            battle_ready: battle_ready(unit),
            can_feed: None,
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
