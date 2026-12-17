//! 용병·사병의 직업 표시 (design/33 "용병·사병의 직업"): 스냅샷 `army.units[].job` 과 주점 후보의 `job`.

use living_world_domain::unit::{JobLine, Unit, UnitJobDef, unit_job};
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

/// 지금 승급할 수 없는 이유 (서버가 판정한다, `promote_unit` 거절과 같은 순서: 레벨 → 골드).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PromoteBlock {
    /// `LEVEL_TOO_LOW`.
    LevelTooLow,
    /// `NOT_ENOUGH_GOLD`.
    NotEnoughGold,
}

/// 다음 승급 단계와 조건. 비용은 희귀도 가격 배율을 곱한 값이다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobPromotionView {
    pub job_id: String,
    pub name: String,
    pub min_level: u32,
    pub cost: u32,
    /// 지금 `promote_unit` 이 받아들여진다 (레벨·골드 충족).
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
    /// 유닛의 직업 표시. 직업이 없거나 표에 없으면 `None`. `gold` 는 플레이어 금화다.
    pub fn of(unit: &Unit, jobs: &[UnitJobDef], gold: u32) -> Option<UnitJobView> {
        let job = unit
            .sheet
            .job
            .as_deref()
            .and_then(|id| unit_job(jobs, id))?;
        let next = promotion_plan(unit, jobs).ok().map(|plan| {
            let check = check_promote(unit, jobs, gold);
            JobPromotionView {
                job_id: plan.to.id.clone(),
                name: plan.to.name.clone(),
                min_level: plan.min_level,
                cost: plan.cost,
                can_promote: check.is_ok(),
                blocked_reason: check.err().and_then(|error| match error {
                    PromoteError::LevelTooLow { .. } => Some(PromoteBlock::LevelTooLow),
                    PromoteError::NotEnoughGold { .. } => Some(PromoteBlock::NotEnoughGold),
                    _ => None,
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
