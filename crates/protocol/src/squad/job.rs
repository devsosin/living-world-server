//! 용병·사병의 직업 표시 (design/33 "용병·사병의 직업"): 스냅샷 `army.units[].job` 과 주점 후보의 `job`.

use living_world_domain::unit::{
    JobLine, PROMOTE_LAPSE_FREE_DAYS, PROMOTE_MIN_MORALE, Unit, UnitJobDef, unit_job,
};
use living_world_rules::army::{PromoteError, check_promote, promotion_plan};
use serde::{Deserialize, Serialize};

/// 직업 행 하나의 요약: 주점 후보와 유닛이 같이 쓴다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobSummary {
    pub id: String,
    pub line: JobLine,
    /// 단계 1~3.
    pub tier: u32,
    pub name: String,
}

impl From<&UnitJobDef> for JobSummary {
    fn from(job: &UnitJobDef) -> JobSummary {
        JobSummary {
            id: job.id.clone(),
            line: job.line,
            tier: job.tier,
            name: job.name.clone(),
        }
    }
}

/// 지금 승급할 수 없는 이유 (서버가 판정한다, `promote_unit` 거절과 같은 순서).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromoteBlock {
    /// `LEVEL_TOO_LOW`.
    LevelTooLow,
    /// `PROMOTE_CONDITION_UNMET`: 승전 참가 모자람.
    NotEnoughWins,
    /// `PROMOTE_CONDITION_UNMET`: 근속 일수 모자람.
    NotEnoughService,
    /// `PROMOTE_CONDITION_UNMET`: 라인 주특기 카운터 모자람.
    LineCountTooLow,
    /// `PROMOTE_CONDITION_UNMET`: 사기 모자람.
    MoraleTooLow,
    /// `PROMOTE_CONDITION_UNMET`: 최근 7 게임일 안에 체불·굶음이 있었다.
    RecentLapse,
    /// `PROMOTE_CONDITION_UNMET`: 보스 방 승리 동행이 없다.
    NeedsBossFight,
}

/// 조건 하나의 진행 (현재 / 필요). `current >= required` 이면 채운 것이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotionCount {
    pub current: u32,
    pub required: u32,
}

impl PromotionCount {
    fn new(current: u32, required: u32) -> PromotionCount {
        PromotionCount { current, required }
    }
}

/// 승급 조건별 진행 (D-147). 숨김 없이 모두 보여 준다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotionProgress {
    /// 유닛 레벨.
    pub level: PromotionCount,
    /// 승전 참가 횟수.
    pub wins: PromotionCount,
    /// 근속 게임 일수.
    pub service_days: PromotionCount,
    /// 라인 주특기 카운터 (검=근접 적중, 방패=피격, 척후=회피, 마법=MP 스킬 사용). 무엇을 세는지는 `job.line` 이 정한다.
    pub line_count: PromotionCount,
    /// 사기 (필요 60).
    pub morale: PromotionCount,
    /// 최근 7 게임일에 급여 체불·굶음이 없다.
    pub lapse_free: bool,
    /// 보스 방 승리 동행 (최종 단계로 가는 승급만, 필요 1). 아니면 없다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boss_fights: Option<PromotionCount>,
}

/// 다음 승급 단계와 조건.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobPromotionView {
    pub job_id: String,
    pub name: String,
    pub min_level: u32,
    /// 조건별 진행.
    pub progress: PromotionProgress,
    /// 지금 `promote_unit` 이 받아들여진다 (모든 조건 충족).
    pub can_promote: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked_reason: Option<PromoteBlock>,
}

/// 스냅샷 `army.units[].job`: 직업이 있는 유닛만.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitJobView {
    #[serde(flatten)]
    pub job: JobSummary,
    /// 이 유닛의 희귀도가 허용하는 최종 단계 (일반 2, 그 밖은 3).
    pub max_tier: u32,
    /// 다음 승급. 라인의 끝이거나 희귀도 상한에 닿았으면 없다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<JobPromotionView>,
}

impl UnitJobView {
    /// 유닛의 직업 표시. 직업이 없거나 표에 없으면 `None`. `day` 는 지금 게임 날짜(일 번호)다.
    pub fn of(unit: &Unit, jobs: &[UnitJobDef], day: u64) -> Option<UnitJobView> {
        let job = unit
            .sheet
            .job
            .as_deref()
            .and_then(|id| unit_job(jobs, id))?;
        let next = promotion_plan(unit, jobs).ok().map(|plan| {
            let check = check_promote(unit, jobs, day);
            let service = &unit.sheet.service;
            JobPromotionView {
                job_id: plan.to.id.clone(),
                name: plan.to.name.clone(),
                min_level: plan.min_level,
                progress: PromotionProgress {
                    level: PromotionCount::new(unit.growth.level_or_default(), plan.min_level),
                    wins: PromotionCount::new(service.battles_won, plan.min_wins),
                    service_days: PromotionCount::new(service.service_days, plan.min_service_days),
                    line_count: PromotionCount::new(service.line_count, plan.line_count),
                    morale: PromotionCount::new(
                        unit.upkeep.morale_or_default(),
                        PROMOTE_MIN_MORALE,
                    ),
                    lapse_free: service.lapse_free(day, PROMOTE_LAPSE_FREE_DAYS),
                    boss_fights: plan
                        .needs_boss
                        .then(|| PromotionCount::new(service.boss_fights.min(1), 1)),
                },
                can_promote: check.is_ok(),
                blocked_reason: check.err().and_then(|error| match error {
                    PromoteError::LevelTooLow { .. } => Some(PromoteBlock::LevelTooLow),
                    PromoteError::NotEnoughWins { .. } => Some(PromoteBlock::NotEnoughWins),
                    PromoteError::NotEnoughService { .. } => Some(PromoteBlock::NotEnoughService),
                    PromoteError::LineCountTooLow { .. } => Some(PromoteBlock::LineCountTooLow),
                    PromoteError::MoraleTooLow { .. } => Some(PromoteBlock::MoraleTooLow),
                    PromoteError::RecentLapse { .. } => Some(PromoteBlock::RecentLapse),
                    PromoteError::NeedsBossFight => Some(PromoteBlock::NeedsBossFight),
                    PromoteError::NoJob
                    | PromoteError::AtLineEnd
                    | PromoteError::RarityCap { .. } => None,
                }),
            }
        });
        Some(UnitJobView {
            job: JobSummary::from(job),
            max_tier: unit.sheet.rarity_or_default().max_tier(),
            next,
        })
    }
}
