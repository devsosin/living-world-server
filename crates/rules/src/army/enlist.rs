//! 편입.

use living_world_domain::EntityId;
use living_world_domain::unit::{
    Army, ArmyError, DEFAULT_MORALE, MercenaryPreset, Unit, UnitGrowth, UnitKind, UnitRarity,
    UnitStatSheet, UnitStatus, UnitUpkeep,
};

use super::errors::{ArmyCommandError, RecruitError, ReplaceCandidate};
use super::sheet::{recruit_rarity, refresh_sheet_stats};

/// 모집 결과: 새 부대, 새 용병, 계약금을 낸 뒤의 금화.
#[derive(Debug, Clone, PartialEq)]
pub struct Recruitment {
    pub army: Army,
    pub unit: Unit,
    pub gold: u32,
}

/// 고용 한 건의 입력: 새 유닛 ID·고용 시각과 희귀도 굴림 재료 (월드 시드, 주점 후보 칸).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hire {
    pub unit_id: EntityId,
    /// 고용한 게임 시각(초).
    pub hired_at: u64,
    pub world_seed: u64,
    /// 이 주점 후보 목록에서 프리셋의 위치 (희귀도 해시 입력, 천장 없음).
    pub slot: usize,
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
    check_recruit_fee(army, player_level, gold, preset, preset.signing_fee)
}

/// `check_recruit` 와 같되 계약금을 인자로 받는다 (희귀도 배율을 곱한 값).
fn check_recruit_fee(
    army: &Army,
    player_level: u32,
    gold: u32,
    preset: &MercenaryPreset,
    fee: u32,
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
    if gold < fee {
        return Err(RecruitError::NotEnoughGold {
            need: fee,
            have: gold,
        });
    }
    Ok(())
}

/// 프리셋으로 용병을 고용한다: 계약금을 내고 새 유닛(HP 가득·준비·사기 기본)을 부대에 넣는다.
/// `hire.hired_at` 은 고용한 게임 시각(초)이다. 다음 정산부터 일급을 낸다.
///
/// 프리셋에 `base_stats` 가 있으면 서버가 해시로 희귀도를 정하고(`recruit_rarity`) 계약금·일급에 희귀도 배율을 곱한다.
/// 유닛은 스탯 시트를 갖고 레벨 1·경험치 0 으로 시작하며 능력치는 스탯에서 식으로 나온다. 없으면 옛 경로 그대로다.
///
/// # Errors
/// `check_recruit` 의 거절 (계약금은 희귀도 배율을 곱한 값으로 본다).
pub fn recruit(
    army: &Army,
    player_level: u32,
    gold: u32,
    preset: &MercenaryPreset,
    hire: Hire,
) -> Result<Recruitment, RecruitError> {
    let sheet = preset.base_stats.map(|base| {
        let rarity = recruit_rarity(hire.world_seed, hire.unit_id.0, &preset.id, hire.slot);
        UnitStatSheet::new(rarity, base, preset.growth_milli.unwrap_or_default())
    });
    let rarity = sheet
        .as_ref()
        .map_or(UnitRarity::Common, UnitStatSheet::rarity_or_default);
    let fee = rarity.scale_price(preset.signing_fee);
    let wage = rarity.scale_price(preset.wage);
    check_recruit_fee(army, player_level, gold, preset, fee)?;
    let leveled = sheet.is_some();
    let mut unit = Unit {
        id: hire.unit_id,
        name: preset.name.clone(),
        kind: UnitKind::Mercenary,
        stats: preset.stats,
        hp: preset.stats.max_hp,
        status: UnitStatus::Ready,
        growth: UnitGrowth {
            level: leveled.then_some(1),
            xp: leveled.then_some(0),
            ..UnitGrowth::default()
        },
        upkeep: UnitUpkeep {
            morale: Some(DEFAULT_MORALE),
            wage: Some(wage),
            hired_at: Some(hire.hired_at),
        },
        sheet: sheet.unwrap_or_default(),
    };
    if refresh_sheet_stats(&mut unit, &[]).is_some() {
        unit.hp = unit.stats.max_hp;
    }
    let mut next = army.clone();
    next.try_add(unit.clone())
        .map_err(|_| RecruitError::SquadFull)?;
    Ok(Recruitment {
        army: next,
        unit,
        gold: gold - fee,
    })
}
