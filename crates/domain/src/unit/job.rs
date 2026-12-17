//! 용병·사병의 직업 표 (design/33 "용병·사병의 직업", D-133 B·D-139 B). 포획 몬스터는 직업이 없다.
//!
//! 직업 **라인** 하나는 `1단계 → 2단계 → 3단계` 의 승급 사슬이고, 표의 행 하나가 한 단계다.
//! 행의 `base`·`growth` 는 그 단계의 **최종 값**이다: 승급하면 유닛의 기본 스탯이 `새 base − 옛 base` 만큼 오르고
//! 자동 성장 표가 새 행의 `growth` 로 바뀐다 (단계 배율 ×1.0/1.15/1.3 은 시드 행에 이미 곱해져 있다).
//! `promote_to`·`min_level`·`cost` 는 **이 행에서 다음 단계로** 올라가는 조건이다 (유닛 레벨, 골드, 희귀도 배율 전).
//! 끝 단계 행은 `promote_to` 가 없고 `min_level`·`cost` 는 0 이다. 직업은 고용 때 정해지고 라인 밖 변경은 없다 (첫 버전).
//! 희귀도가 승급 가능한 최종 단계를 정한다 (`UnitRarity::max_tier`). 필드 이름은 플레이어 직업 표(`classes.json`)와 같다.

use serde::{Deserialize, Serialize};

use crate::stats::BaseStats;

/// 직업 라인 (D-139 B 의 첫 4개).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobLine {
    /// 검 (검사 → 기사 → 근위기사).
    Sword,
    /// 방패 (방패병 → 중장병 → 철벽수호병).
    Shield,
    /// 척후 (척후병 → 추적자 → 그림자).
    Scout,
    /// 마법 (견습 마법사 → 마법사 → 대마법사).
    Magic,
}

/// 직업 표의 행 하나 (한 라인의 한 단계).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitJobDef {
    pub id: String,
    pub line: JobLine,
    /// 단계 1~3.
    pub tier: u32,
    pub name: String,
    /// 이 단계의 1레벨 기본 스탯 (승급 때 옛 행과의 차이만큼 오른다).
    pub base: BaseStats,
    /// 이 단계의 레벨당 자동 성장 (1/1000 단위, 단계 배율 적용·희귀도 배율 전).
    pub growth: BaseStats,
    /// 승급할 다음 단계의 행 ID. 끝 단계는 없다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub promote_to: Option<String>,
    /// 다음 단계로 승급하는 데 필요한 유닛 레벨 (끝 단계는 0).
    #[serde(default)]
    pub min_level: u32,
    /// 다음 단계로 승급하는 골드 (희귀도 가격 배율 전, 끝 단계는 0).
    #[serde(default)]
    pub cost: u32,
}

/// ID 로 직업 행을 찾는다.
pub fn unit_job<'a>(jobs: &'a [UnitJobDef], id: &str) -> Option<&'a UnitJobDef> {
    jobs.iter().find(|job| job.id == id)
}
