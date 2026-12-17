//! 용병·사병의 직업 승급 (design/33 "용병·사병의 직업", D-133 B·D-139 B, design/34 D·D-147). 순수 계산이다.
//!
//! 승급은 **같은 라인 안**에서만이고 직업 변경은 없다. 골드는 없고 조건만 본다: 직업 행의 `promote_to` 가 있고, 유닛 단계가
//! 희귀도의 최종 단계(`UnitRarity::max_tier`)보다 낮고, 유닛 레벨·승전 참가·근속 일수·라인 주특기 카운터가 행의 값 이상이고,
//! 사기가 60 이상이고, 최근 7 게임일에 급여 체불·굶음이 없고, 최종 단계로 가는 행은 보스 방 승리에 동행한 적이 있다.
//! 희귀도는 필요 횟수를 바꾸지 않는다. 승급하면 기본 스탯이 `새 행 − 옛 행` 만큼 오르고(포화) 자동 성장 표가 새 행의 것으로
//! 바뀐다. 배분한 포인트와 레벨·경험치·복무 기록은 그대로다.

use living_world_domain::attributes::AttributeChange;
use living_world_domain::monster::VariantTraitDef;
use living_world_domain::stats::BaseStats;
use living_world_domain::unit::{
    PROMOTE_LAPSE_FREE_DAYS, PROMOTE_MIN_MORALE, Unit, UnitJobDef, unit_job,
};
use thiserror::Error;

use super::sheet::{attribute_changes, refresh_sheet_stats, sheet_attributes};

/// 승급 거절 사유. 판정 순서는 이 enum 의 순서다. 거절되면 유닛은 그대로다.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PromoteError {
    /// 직업이 없는 유닛이다 (포획 몬스터·옛 유닛·표에 없는 직업).
    #[error("이 유닛은 직업이 없다")]
    NoJob,
    /// 이미 라인의 끝 단계다.
    #[error("이미 라인의 마지막 단계다")]
    AtLineEnd,
    /// 희귀도가 허용하는 최종 단계에 닿았다.
    #[error("희귀도 때문에 {max_tier}단계까지만 승급할 수 있다")]
    RarityCap { max_tier: u32 },
    /// 유닛 레벨이 모자란다.
    #[error("승급에는 유닛 레벨 {required} 이상이 필요하다 (지금 {level})")]
    LevelTooLow { required: u32, level: u32 },
    /// 승전 참가 횟수가 모자란다.
    #[error("승급에는 승전 참가 {required}회가 필요하다 (지금 {current})")]
    NotEnoughWins { required: u32, current: u32 },
    /// 근속 일수가 모자란다.
    #[error("승급에는 근속 {required}일이 필요하다 (지금 {current})")]
    NotEnoughService { required: u32, current: u32 },
    /// 라인 주특기 횟수가 모자란다.
    #[error("승급에는 주특기 {required}회가 필요하다 (지금 {current})")]
    LineCountTooLow { required: u32, current: u32 },
    /// 사기가 모자란다.
    #[error("승급에는 사기 {required} 이상이 필요하다 (지금 {current})")]
    MoraleTooLow { required: u32, current: u32 },
    /// 최근 게임 며칠 안에 급여 체불이나 굶음이 있었다.
    #[error("최근 {days}일 안에 급여 체불이나 굶음이 있었다")]
    RecentLapse { days: u64 },
    /// 최종 단계 승급에는 보스 방 승리에 동행한 기록이 필요하다.
    #[error("보스 방 승리에 동행한 적이 있어야 한다")]
    NeedsBossFight,
}

/// 승급 한 단계의 조건 (행의 값 그대로, 희귀도는 바꾸지 않는다).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PromotionPlan<'a> {
    pub from: &'a UnitJobDef,
    pub to: &'a UnitJobDef,
    pub min_level: u32,
    pub min_wins: u32,
    pub min_service_days: u32,
    pub line_count: u32,
    pub needs_boss: bool,
}

/// 승급 결과: 새 유닛, 바뀐 능력치의 전후 값.
#[derive(Debug, Clone, PartialEq)]
pub struct Promotion {
    pub unit: Unit,
    pub from_job: String,
    pub to_job: String,
    pub changes: Vec<AttributeChange>,
}

/// 레벨·복무 조건을 보지 않는 구조 판정: 이 유닛의 다음 승급 단계와 그 조건. 스냅샷이 다음 단계를 보여 줄 때도 쓴다.
///
/// # Errors
/// `NoJob`, `AtLineEnd`, `RarityCap`.
pub fn promotion_plan<'a>(
    unit: &Unit,
    jobs: &'a [UnitJobDef],
) -> Result<PromotionPlan<'a>, PromoteError> {
    let from = unit
        .sheet
        .job
        .as_deref()
        .and_then(|id| unit_job(jobs, id))
        .filter(|_| unit.sheet.is_active())
        .ok_or(PromoteError::NoJob)?;
    let to = from
        .promote_to
        .as_deref()
        .and_then(|id| unit_job(jobs, id))
        .ok_or(PromoteError::AtLineEnd)?;
    let rarity = unit.sheet.rarity_or_default();
    if from.tier >= rarity.max_tier() {
        return Err(PromoteError::RarityCap {
            max_tier: rarity.max_tier(),
        });
    }
    Ok(PromotionPlan {
        from,
        to,
        min_level: from.min_level,
        min_wins: from.min_wins,
        min_service_days: from.min_service_days,
        line_count: from.line_count,
        needs_boss: from.needs_boss,
    })
}

/// 지금 승급할 수 있는지만 본다. `day` 는 지금 게임 날짜(일 번호)다.
/// 판정 순서: 레벨 → 승전 → 근속 → 주특기 → 사기 → 체불 이력 → 보스.
///
/// # Errors
/// `promotion_plan` 의 거절과 조건 미달 사유.
pub fn check_promote<'a>(
    unit: &Unit,
    jobs: &'a [UnitJobDef],
    day: u64,
) -> Result<PromotionPlan<'a>, PromoteError> {
    let plan = promotion_plan(unit, jobs)?;
    let level = unit.growth.level_or_default();
    if level < plan.min_level {
        return Err(PromoteError::LevelTooLow {
            required: plan.min_level,
            level,
        });
    }
    let service = &unit.sheet.service;
    if service.battles_won < plan.min_wins {
        return Err(PromoteError::NotEnoughWins {
            required: plan.min_wins,
            current: service.battles_won,
        });
    }
    if service.service_days < plan.min_service_days {
        return Err(PromoteError::NotEnoughService {
            required: plan.min_service_days,
            current: service.service_days,
        });
    }
    if service.line_count < plan.line_count {
        return Err(PromoteError::LineCountTooLow {
            required: plan.line_count,
            current: service.line_count,
        });
    }
    let morale = unit.upkeep.morale_or_default();
    if morale < PROMOTE_MIN_MORALE {
        return Err(PromoteError::MoraleTooLow {
            required: PROMOTE_MIN_MORALE,
            current: morale,
        });
    }
    if !service.lapse_free(day, PROMOTE_LAPSE_FREE_DAYS) {
        return Err(PromoteError::RecentLapse {
            days: PROMOTE_LAPSE_FREE_DAYS,
        });
    }
    if plan.needs_boss && service.boss_fights == 0 {
        return Err(PromoteError::NeedsBossFight);
    }
    Ok(plan)
}

/// 승급한다: 새 유닛을 돌려준다. 최대 HP 가 느는 만큼 현재 HP 도 는다 (레벨업과 같다).
///
/// # Errors
/// `check_promote` 의 거절.
pub fn promote_unit(
    unit: &Unit,
    jobs: &[UnitJobDef],
    day: u64,
    traits: &[VariantTraitDef],
) -> Result<Promotion, PromoteError> {
    let plan = check_promote(unit, jobs, day)?;
    let mut next = unit.clone();
    let before = sheet_attributes(&next, traits).ok_or(PromoteError::NoJob)?;
    let old = plan.from.base;
    let new = plan.to.base;
    let base = next.sheet.base_stats.unwrap_or_default();
    next.sheet.base_stats = Some(BaseStats {
        strength: base
            .strength
            .saturating_add(new.strength.saturating_sub(old.strength)),
        vitality: base
            .vitality
            .saturating_add(new.vitality.saturating_sub(old.vitality)),
        agility: base
            .agility
            .saturating_add(new.agility.saturating_sub(old.agility)),
        intellect: base
            .intellect
            .saturating_add(new.intellect.saturating_sub(old.intellect)),
    });
    next.sheet.growth_milli = Some(plan.to.growth);
    next.sheet.job = Some(plan.to.id.clone());
    let after = refresh_sheet_stats(&mut next, traits).unwrap_or(before);
    Ok(Promotion {
        from_job: plan.from.id.clone(),
        to_job: plan.to.id.clone(),
        changes: attribute_changes(before, after),
        unit: next,
    })
}
