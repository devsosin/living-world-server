//! 편입.

use living_world_domain::EntityId;
use living_world_domain::unit::{
    Army, ArmyError, DEFAULT_MORALE, MercenaryPreset, Unit, UnitGrowth, UnitKind, UnitStatus,
    UnitUpkeep,
};

use super::errors::{ArmyCommandError, RecruitError, ReplaceCandidate};

/// 모집 결과: 새 부대, 새 용병, 계약금을 낸 뒤의 금화.
#[derive(Debug, Clone, PartialEq)]
pub struct Recruitment {
    pub army: Army,
    pub unit: Unit,
    pub gold: u32,
}

/// 유닛을 부대에 편입한 새 부대를 돌려준다. 슬롯은 유닛당 1칸, 상한은 `Army::capacity()`.
///
/// # Errors
/// 이미 있는 ID 면 `DuplicateUnit`, 슬롯이 가득 차면 `Full`(유닛과 교체 후보 포함).
pub fn enlist(army: &Army, unit: Unit) -> Result<Army, ArmyCommandError> {
    let mut next = army.clone();
    match next.try_add(unit) {
        Ok(()) => Ok(next),
        Err(ArmyError::DuplicateUnit(id)) => Err(ArmyCommandError::DuplicateUnit(id)),
        Err(ArmyError::Full(unit)) => Err(ArmyCommandError::Full {
            unit,
            candidates: ReplaceCandidate::all(army),
        }),
    }
}

/// 모집할 수 있는지만 본다. 순서는 레벨 → 슬롯 → 금화 (D-089).
///
/// # Errors
/// 첫 번째로 걸린 `RecruitError`.
pub fn check_recruit(
    army: &Army,
    player_level: u32,
    gold: u32,
    preset: &MercenaryPreset,
) -> Result<(), RecruitError> {
    if player_level < preset.required_level {
        return Err(RecruitError::LevelTooLow {
            required: preset.required_level,
            level: player_level,
        });
    }
    if army.used_slots() >= army.capacity() {
        return Err(RecruitError::SquadFull);
    }
    if gold < preset.signing_fee {
        return Err(RecruitError::NotEnoughGold {
            need: preset.signing_fee,
            have: gold,
        });
    }
    Ok(())
}

/// 프리셋으로 용병을 고용한다: 계약금을 내고 새 유닛(HP 가득·준비·사기 기본)을 부대에 넣는다.
/// `hired_at` 은 고용한 게임 시각(초)이다. 다음 정산부터 일급을 낸다.
///
/// # Errors
/// `check_recruit` 의 거절.
pub fn recruit(
    army: &Army,
    player_level: u32,
    gold: u32,
    preset: &MercenaryPreset,
    unit_id: EntityId,
    hired_at: u64,
) -> Result<Recruitment, RecruitError> {
    check_recruit(army, player_level, gold, preset)?;
    let unit = Unit {
        id: unit_id,
        name: preset.name.clone(),
        kind: UnitKind::Mercenary,
        stats: preset.stats,
        hp: preset.stats.max_hp,
        status: UnitStatus::Ready,
        growth: UnitGrowth::default(),
        upkeep: UnitUpkeep {
            morale: Some(DEFAULT_MORALE),
            wage: Some(preset.wage),
            hired_at: Some(hired_at),
        },
        sheet: Default::default(),
    };
    let mut next = army.clone();
    next.try_add(unit.clone())
        .map_err(|_| RecruitError::SquadFull)?;
    Ok(Recruitment {
        army: next,
        unit,
        gold: gold - preset.signing_fee,
    })
}
