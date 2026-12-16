//! 편입·방생·교체 공통 오류.

use living_world_domain::EntityId;
use living_world_domain::unit::{Army, Unit, UnitStatus};
use thiserror::Error;

/// 슬롯이 가득 찼을 때 클라이언트가 교체 선택지를 만들 수 있게 하는 부대 유닛 요약.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplaceCandidate {
    pub id: EntityId,
    pub name: String,
    pub hp: u32,
    pub max_hp: u32,
    pub status: UnitStatus,
}

impl ReplaceCandidate {
    /// 부대 전원의 요약 (편성 순서).
    pub(super) fn all(army: &Army) -> Vec<ReplaceCandidate> {
        army.units().iter().map(ReplaceCandidate::from).collect()
    }
}

impl From<&Unit> for ReplaceCandidate {
    fn from(unit: &Unit) -> ReplaceCandidate {
        ReplaceCandidate {
            id: unit.id,
            name: unit.name.clone(),
            hp: unit.hp,
            max_hp: unit.stats.max_hp,
            status: unit.status,
        }
    }
}

/// 편입·방생·교체 거절 사유. 거절되면 상태는 바뀌지 않는다.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ArmyCommandError {
    /// 슬롯이 가득 찼다 (`SQUAD_FULL`). 편입하려던 개체와 교체 후보를 돌려준다.
    #[error("부대 슬롯이 가득 찼다: 방생하거나 교체해야 한다")]
    Full {
        unit: Box<Unit>,
        candidates: Vec<ReplaceCandidate>,
    },
    /// 이미 부대나 보류 목록에 있는 ID.
    #[error("이미 편입되었거나 보류 중인 개체: {0:?}")]
    DuplicateUnit(EntityId),
    /// 부대에 없는 유닛 (소유하지 않은 ID 포함).
    #[error("부대에 없는 유닛: {0:?}")]
    NotInArmy(EntityId),
    /// 보류 목록에 없는 개체.
    #[error("보류 중이 아닌 개체: {0:?}")]
    NotPending(EntityId),
    /// 용병이 아닌 유닛을 해고하려 했다 (포획 몬스터는 방생한다).
    #[error("용병이 아닌 유닛은 해고할 수 없다: {0:?} (포획 몬스터는 방생한다)")]
    NotMercenary(EntityId),
}

/// 주점 모집 거절 사유. 판정 순서는 레벨 → 슬롯 → 금화다 (D-089, 후보의 `blocked` 와 같다). 거절되면 상태는 바뀌지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RecruitError {
    /// 플레이어 레벨이 후보의 `required_level` 에 못 미친다 (`LEVEL_TOO_LOW`).
    #[error("레벨 {required} 이상이어야 고용할 수 있다 (지금 {level})")]
    LevelTooLow { required: u32, level: u32 },
    /// 슬롯이 가득 찼다 (`SQUAD_FULL`). 해고하거나 방생해야 한다.
    #[error("부대 슬롯이 가득 찼다: 해고하거나 방생해야 한다")]
    SquadFull,
    /// 계약금이 모자란다 (`NOT_ENOUGH_GOLD`).
    #[error("계약금 {need} 금화가 필요하다 (가진 금화 {have})")]
    NotEnoughGold { need: u32, have: u32 },
}
