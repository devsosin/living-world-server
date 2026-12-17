//! 편입.

use living_world_domain::EntityId;
use living_world_domain::unit::{
    Army, ArmyError, DEFAULT_MORALE, MercenaryPreset, RECRUIT_RARITY_PERMILLE, Unit, UnitGrowth,
    UnitJobDef, UnitKind, UnitRarity, UnitStatSheet, UnitStatus, UnitUpkeep, unit_job,
};

use super::errors::{ArmyCommandError, RecruitError, ReplaceCandidate};
use super::sheet::refresh_sheet_stats;
use crate::random::RandomSource;

/// 직업 굴림 값의 범위 (`job_roll` 은 `0..JOB_ROLL_RANGE`).
const JOB_ROLL_RANGE: u32 = 1_000_000;

/// 모집 결과: 새 부대, 새 용병, 계약금을 낸 뒤의 금화.
#[derive(Debug, Clone, PartialEq)]
pub struct Recruitment {
    pub army: Army,
    pub unit: Unit,
    pub gold: u32,
}

/// 고용 한 건의 입력: 새 유닛 ID·고용 시각과 고용 때 굴린 결과 (희귀도, 직업 굴림 값).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hire {
    pub unit_id: EntityId,
    /// 고용한 게임 시각(초).
    pub hired_at: u64,
    /// 고용 때 굴린 희귀도 (`roll_hire`). 직업이 없는 옛 후보에는 쓰이지 않는다.
    pub rarity: UnitRarity,
    /// 직업을 굴리는 후보(`rolled_job`)가 1단계 직업 행들 중 하나를 고르는 굴림 값 (`roll_hire`).
    pub job_roll: u32,
}

/// 고용 한 건의 굴림 결과: 희귀도와 직업 굴림 값.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HireRoll {
    pub rarity: UnitRarity,
    pub job_roll: u32,
}

/// 고용을 확정하는 시점에 월드의 시드 난수에서 희귀도와 직업을 굴린다 (고용 전에는 보이지 않는다, 천장 없음).
/// 난수는 월드 시드에서 시작해 저장·복원되므로 같은 월드·같은 순서의 고용은 늘 같은 결과다. 난수를 정확히 2번 쓴다.
pub fn roll_hire(rng: &mut impl RandomSource) -> HireRoll {
    let rarity = rarity_from_unit(rng.next_unit());
    let job_roll = (rng.next_unit() * f64::from(JOB_ROLL_RANGE)) as u32;
    HireRoll {
        rarity,
        job_roll: job_roll.min(JOB_ROLL_RANGE - 1),
    }
}

/// `[0, 1)` 값을 희귀도로 바꾼다 (75/20/4.5/0.5%).
pub fn rarity_from_unit(unit: f64) -> UnitRarity {
    let roll = ((unit * 1000.0) as u64).min(999);
    let mut edge = 0;
    for (rarity, permille) in UnitRarity::ALL.into_iter().zip(RECRUIT_RARITY_PERMILLE) {
        edge += permille;
        if roll < edge {
            return rarity;
        }
    }
    UnitRarity::Common
}

/// 고용에 쓸 직업 행: 직업을 굴리는 후보는 1단계 행들 중 `job_roll` 로 고르고, 그 밖은 프리셋의 직업이다.
/// 직업이 없는 옛 후보는 `None` (스탯 시스템 없음).
fn hired_job<'a>(
    preset: &MercenaryPreset,
    jobs: &'a [UnitJobDef],
    job_roll: u32,
) -> Option<&'a UnitJobDef> {
    if preset.rolled_job {
        let first_tier: Vec<&UnitJobDef> = jobs.iter().filter(|job| job.tier == 1).collect();
        let index = usize::try_from(job_roll).ok()? % first_tier.len().max(1);
        return first_tier.get(index).copied();
    }
    preset.job.as_deref().and_then(|id| unit_job(jobs, id))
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

/// 모집할 수 있는지만 본다. 순서는 레벨 → 슬롯 → 금화 (D-089). `fee` 는 계약금(희귀도와 무관한 프리셋 값)이다.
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
/// 계약금은 희귀도와 무관한 프리셋 값 그대로다 (고용 전 표시가 희귀도를 드러내지 않게). 직업이 있으면(`rolled_job` 이면
/// 굴린 1단계 직업, 아니면 프리셋 직업) 희귀도 배율은 **일급**에 곱한다. 유닛은 직업 행의 기본 스탯·성장으로 스탯 시트를 갖고
/// 레벨 1·경험치 0 으로 시작하며 능력치는 스탯에서 식으로 나온다. 직업을 굴렸으면 이름은 그 직업의 이름이다.
/// 직업이 없으면 옛 경로 그대로다.
///
/// # Errors
/// `check_recruit` 의 거절.
pub fn recruit(
    army: &Army,
    player_level: u32,
    gold: u32,
    preset: &MercenaryPreset,
    jobs: &[UnitJobDef],
    hire: Hire,
) -> Result<Recruitment, RecruitError> {
    check_recruit(army, player_level, gold, preset, preset.signing_fee)?;
    let job = hired_job(preset, jobs, hire.job_roll);
    let rarity = job.map(|_| hire.rarity);
    let sheet = job.zip(rarity).map(|(job, rarity)| {
        UnitStatSheet::new(rarity, job.base, job.growth).with_job(job.id.clone())
    });
    let leveled = sheet.is_some();
    let wage = rarity.unwrap_or_default().scale_price(preset.wage);
    let name = match job {
        Some(job) if preset.rolled_job => job.name.clone(),
        _ => preset.name.clone(),
    };
    let mut unit = Unit {
        id: hire.unit_id,
        name,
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
        gold: gold - preset.signing_fee,
    })
}
