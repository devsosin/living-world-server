//! 부대 유닛의 스탯 시트 (design/33 "부대 유닛의 스탯과 직업"). 용병·사병·포획 몬스터가 플레이어처럼 4종 스탯을
//! 갖고 희귀도에 따라 자라며 포인트를 한 개씩 배분한다. 시트가 없는 유닛(옛 저장본·시드 프리셋 밖)은 옛 능력치 그대로다.
//!
//! 합계는 저장하지 않고 **계산**한다 (`기본 + 자동 성장 + 배분`, 상한 적용). 미배분 포인트도 `얻은 수 − 배분한 수` 로
//! 다시 구하므로 카운터가 어긋날 수 없다.

use serde::{Deserialize, Serialize};

use super::constants::{
    RARITY_CAP_PERCENT, RARITY_GROWTH_PERCENT, RARITY_MAX_TIER, RARITY_POINT_PERMILLE,
    RARITY_PRICE_PERCENT,
};
use super::service::UnitService;
use crate::attributes::Attributes;
use crate::stats::{BaseStats, STAT_IDS, StatId, derive};

/// 유닛 희귀도 4단계. 포획 몬스터의 변이 등급(`monster::Rarity`)과는 별개의 체계다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitRarity {
    #[default]
    Common,
    Rare,
    Epic,
    Legendary,
}

impl UnitRarity {
    /// 낮은 쪽부터의 순서.
    pub const ALL: [UnitRarity; 4] = [
        UnitRarity::Common,
        UnitRarity::Rare,
        UnitRarity::Epic,
        UnitRarity::Legendary,
    ];

    fn index(self) -> usize {
        match self {
            UnitRarity::Common => 0,
            UnitRarity::Rare => 1,
            UnitRarity::Epic => 2,
            UnitRarity::Legendary => 3,
        }
    }

    /// 스탯 총량 상한 비율 (%).
    pub fn cap_percent(self) -> u64 {
        RARITY_CAP_PERCENT[self.index()]
    }

    /// 자동 성장 배율 (%).
    pub fn growth_percent(self) -> u64 {
        RARITY_GROWTH_PERCENT[self.index()]
    }

    /// 레벨당 배분 포인트율 (1/1000).
    pub fn point_permille(self) -> u64 {
        RARITY_POINT_PERMILLE[self.index()]
    }

    /// 승급할 수 있는 최종 직업 단계 (일반 2, 그 밖은 3).
    pub fn max_tier(self) -> u32 {
        RARITY_MAX_TIER[self.index()]
    }

    /// 계약금·일급에 희귀도 배율을 곱한다 (반올림, 일반은 그대로).
    pub fn scale_price(self, base: u32) -> u32 {
        let scaled = (u64::from(base) * RARITY_PRICE_PERCENT[self.index()] + 50) / 100;
        u32::try_from(scaled).unwrap_or(u32::MAX)
    }
}

/// 배분 거절 사유.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitAllocateError {
    /// 스탯 시스템이 없는 유닛이다 (옛 저장본·시트 없는 유닛).
    NoStatSystem,
    /// 미배분 포인트가 없다.
    NoUnspentPoints,
    /// 그 스탯이 이미 총량 상한에 닿았다.
    StatCapped,
}

/// 스탯 하나의 합계와 구성 (스냅샷용). `total = min(base + growth + allocated, cap)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitStatEntry {
    pub id: StatId,
    /// 상한을 적용한 합계.
    pub total: u32,
    /// 1레벨 기본값.
    pub base: u32,
    /// 자동 성장(희귀도 배율 적용, 버림).
    pub growth: u32,
    /// 배분한 값.
    pub allocated: u32,
    /// 이 레벨의 스탯 총량 상한 (기본값 + 희귀도 비율 × 같은 레벨 권장 배분이 기본값 위에 얹는 양).
    pub cap: u32,
    /// 상한에 닿았다 (더 배분해도 오르지 않는다).
    pub capped: bool,
}

/// `Unit` 에 평평하게 놓이는 스탯 필드. `base_stats` 가 있는 유닛만 스탯 시스템을 쓴다.
/// 비어 있으면 JSON 에도 나오지 않아 옛 저장본과 같은 모양이다.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitStatSheet {
    /// 희귀도 (시트가 있는데 없으면 일반).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rarity: Option<UnitRarity>,
    /// 1레벨 기본 스탯 (종·프리셋 표, 개체 편차는 능력치에 따로 얹는다). 있어야 시트가 켜진다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_stats: Option<BaseStats>,
    /// 레벨당 자동 성장 (1/1000 단위, 희귀도 배율 전).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth_milli: Option<BaseStats>,
    /// 용병·사병의 직업 행 ID (`unit_jobs` 표). 포획 몬스터·옛 유닛은 없다. 스냅샷의 `job` 객체와 이름이 겹치지 않게
    /// 저장·전송 키는 `job_id` 다.
    #[serde(default, rename = "job_id", skip_serializing_if = "Option::is_none")]
    pub job: Option<String>,
    /// 플레이어가 배분한 스탯 (되돌릴 수 없다).
    #[serde(default, skip_serializing_if = "BaseStats::is_zero")]
    pub allocated: BaseStats,
    /// 승급 조건이 읽는 복무 기록 (design/34 D). 옛 저장본은 비어 있다.
    #[serde(default, skip_serializing_if = "is_default_service")]
    pub service: UnitService,
    /// 플레이어가 정한 스킬 사용 순서 (D-159 A, 켜 둔 스킬만 앞에서부터). 없으면 라인의 기본 순서다 (`UnitJobDef::default_skill_order`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_order: Option<Vec<String>>,
}

impl UnitStatSheet {
    /// 새 시트: 배분 0.
    pub fn new(rarity: UnitRarity, base: BaseStats, growth_milli: BaseStats) -> UnitStatSheet {
        UnitStatSheet {
            rarity: Some(rarity),
            base_stats: Some(base),
            growth_milli: Some(growth_milli),
            job: None,
            allocated: BaseStats::ZERO,
            service: UnitService::default(),
            skill_order: None,
        }
    }

    /// 게임 하루 정산을 복무 기록에 넣는다 (스탯 시트가 없는 유닛은 건드리지 않는다).
    pub fn record_day(&mut self, day: u64, lapsed: bool) {
        if self.is_active() {
            self.service.record_day(day, lapsed);
        }
    }

    /// 직업 행 ID 를 붙인다.
    pub fn with_job(mut self, job: impl Into<String>) -> UnitStatSheet {
        self.job = Some(job.into());
        self
    }

    /// 스탯 시스템을 쓰는가.
    pub fn is_active(&self) -> bool {
        self.base_stats.is_some()
    }

    /// 희귀도 (없으면 일반).
    pub fn rarity_or_default(&self) -> UnitRarity {
        self.rarity.unwrap_or_default()
    }

    /// 레벨 `level` 의 스탯별 합계·구성. 시트가 없으면 `None`.
    pub fn entries(&self, level: u32) -> Option<[UnitStatEntry; 4]> {
        let base = self.base_stats?;
        Some(STAT_IDS.map(|id| self.entry(base, id, level)))
    }

    /// 레벨 `level` 의 스탯 합계 4종 (상한 적용). 시트가 없으면 `None`.
    pub fn totals(&self, level: u32) -> Option<BaseStats> {
        let entries = self.entries(level)?;
        Some(BaseStats {
            strength: entries[0].total,
            vitality: entries[1].total,
            agility: entries[2].total,
            intellect: entries[3].total,
        })
    }

    /// 레벨 `level` 의 능력치: 플레이어와 같은 식(`derive`, 무기·장비 없음). 개체 변이는 호출자가 얹는다.
    pub fn derived(&self, level: u32) -> Option<Attributes> {
        self.totals(level).map(|totals| derive(totals, None))
    }

    /// 레벨 `level` 까지 얻은 포인트 수: `floor(포인트율 × (레벨 − 1) ÷ 1000)`.
    pub fn earned_points(&self, level: u32) -> u32 {
        let steps = u64::from(level.max(1) - 1);
        let earned = self.rarity_or_default().point_permille() * steps / 1000;
        u32::try_from(earned).unwrap_or(u32::MAX)
    }

    /// 미배분 포인트: `얻은 수 − 배분한 합` (시트가 없으면 0). 상한에 막혀 못 쓴 포인트도 여기 남는다.
    pub fn unspent_points(&self, level: u32) -> u32 {
        if !self.is_active() {
            return 0;
        }
        self.earned_points(level)
            .saturating_sub(self.allocated_sum())
    }

    /// 포인트 1개를 한 스탯에 확정한다 (되돌릴 수 없다).
    ///
    /// # Errors
    /// 시트가 없으면 `NoStatSystem`, 미배분이 없으면 `NoUnspentPoints`, 그 스탯이 상한이면 `StatCapped`.
    pub fn allocate(&mut self, stat: StatId, level: u32) -> Result<(), UnitAllocateError> {
        let Some(base) = self.base_stats else {
            return Err(UnitAllocateError::NoStatSystem);
        };
        if self.unspent_points(level) == 0 {
            return Err(UnitAllocateError::NoUnspentPoints);
        }
        if self.entry(base, stat, level).capped {
            return Err(UnitAllocateError::StatCapped);
        }
        self.allocated = self.allocated.with_added(stat, 1);
        Ok(())
    }

    fn allocated_sum(&self) -> u32 {
        STAT_IDS
            .iter()
            .fold(0u32, |sum, id| sum.saturating_add(self.allocated.get(*id)))
    }

    fn entry(&self, base: BaseStats, id: StatId, level: u32) -> UnitStatEntry {
        let steps = u64::from(level.max(1) - 1);
        let milli = u64::from(self.growth_milli.unwrap_or_default().get(id));
        let start = base.get(id);
        let growth = milli * self.rarity_or_default().growth_percent() * steps / 100_000;
        let growth = u32::try_from(growth).unwrap_or(u32::MAX);
        let allocated = self.allocated.get(id);
        let cap = self.cap(start, milli, steps);
        let raw = start.saturating_add(growth).saturating_add(allocated);
        UnitStatEntry {
            id,
            total: raw.min(cap),
            base: start,
            growth,
            allocated,
            cap,
            capped: raw >= cap,
        }
    }

    /// 스탯 총량 상한 = `기본 + floor(비율 × (권장 총량 − 기본))`. 권장 총량 = 이 유닛 표의 `기본 + floor(성장 × 단계) + 단계`
    /// (배율 ×1.0, 포인트 전부 그 스탯). 비율은 기본값 위의 늘어난 몫에 건다: 문서의 `floor(비율 × 권장 총량)` 을 그대로 쓰면
    /// 기본값이 큰 스탯은 상한이 기본값 밑이라 일반 유닛이 한참 동안 자라지 못한다 (기본 12·성장 0.8 이면 레벨 9 까지 제자리).
    /// 기본값이 0 인 스탯과 전설(100%)에서는 문서 식과 같다. 한 줄(`cap`)만 바꾸면 문서 식으로 돌아간다.
    fn cap(&self, base: u32, milli: u64, steps: u64) -> u32 {
        let headroom = milli * steps / 1000 + steps;
        let cap = u64::from(base) + headroom * self.rarity_or_default().cap_percent() / 100;
        u32::try_from(cap).unwrap_or(u32::MAX)
    }
}

fn is_default_service(service: &UnitService) -> bool {
    *service == UnitService::default()
}
