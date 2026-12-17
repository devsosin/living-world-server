//! 편입.

use living_world_domain::EntityId;
use living_world_domain::unit::{
    Army, ArmyError, DEFAULT_MORALE, MercenaryPreset, Unit, UnitGrowth, UnitJobDef, UnitKind,
    UnitRarity, UnitStatSheet, UnitStatus, UnitUpkeep, unit_job,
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

/// 고용 전 견적: 서버가 이 입력으로 정할 희귀도와 그 배율을 곱한 계약금·일급, 직업 행. 고용(`recruit`)과 같은 함수로
/// 계산하므로 주점 화면의 값과 실제 고용 결과가 늘 같다 (천장 없음).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HireQuote<'a> {
    /// 스탯 시트가 있는 프리셋만 있다 (직업 행이 있어야 한다). 없으면 옛 경로라 배율이 없다.
    pub rarity: Option<UnitRarity>,
    pub job: Option<&'a UnitJobDef>,
    pub signing_fee: u32,
    pub wage: u32,
}

/// 고용 견적을 낸다 (순수). `hire.unit_id` 는 **고용했을 때 붙을** 다음 유닛 ID 다.
pub fn quote_hire<'a>(
    preset: &MercenaryPreset,
    jobs: &'a [UnitJobDef],
    hire: Hire,
) -> HireQuote<'a> {
    let job = preset.job.as_deref().and_then(|id| unit_job(jobs, id));
    let rarity =
        job.map(|_| recruit_rarity(hire.world_seed, hire.unit_id.0, &preset.id, hire.slot));
    let scale = rarity.unwrap_or_default();
    HireQuote {
        rarity,
        job,
        signing_fee: scale.scale_price(preset.signing_fee),
        wage: scale.scale_price(preset.wage),
    }
}

/// 모집할 수 있는지만 본다. 순서는 레벨 → 슬롯 → 금화 (D-089). `fee` 는 희귀도 배율을 곱한 계약금(`quote_hire`)이다.
///
/// # Errors
/// 첫 번째로 걸린 `RecruitError`.
pub fn check_recruit(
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
/// 프리셋의 `job` 이 `jobs` 에 있으면 서버가 해시로 희귀도를 정하고(`recruit_rarity`) 계약금·일급에 희귀도 배율을 곱한다.
/// 유닛은 직업 행의 기본 스탯·성장으로 스탯 시트를 갖고 레벨 1·경험치 0 으로 시작하며 능력치는 스탯에서 식으로 나온다.
/// 없으면 옛 경로 그대로다.
///
/// # Errors
/// `check_recruit` 의 거절 (계약금은 희귀도 배율을 곱한 값으로 본다).
pub fn recruit(
    army: &Army,
    player_level: u32,
    gold: u32,
    preset: &MercenaryPreset,
    jobs: &[UnitJobDef],
    hire: Hire,
) -> Result<Recruitment, RecruitError> {
    let quote = quote_hire(preset, jobs, hire);
    check_recruit(army, player_level, gold, preset, quote.signing_fee)?;
    let sheet = quote.job.zip(quote.rarity).map(|(job, rarity)| {
        UnitStatSheet::new(rarity, job.base, job.growth).with_job(job.id.clone())
    });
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
            wage: Some(quote.wage),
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
        gold: gold - quote.signing_fee,
    })
}
