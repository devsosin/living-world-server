//! 용병·사병의 직업 표 (design/33 "용병·사병의 직업", D-133 B·D-139 B). 포획 몬스터는 직업이 없다.
//!
//! 직업 **라인** 하나는 `1단계 → 2단계 → 3단계` 의 승급 사슬이고, 표의 행 하나가 한 단계다.
//! 행의 `base`·`growth` 는 그 단계의 **최종 값**이다: 승급하면 유닛의 기본 스탯이 `새 base − 옛 base` 만큼 오르고
//! 자동 성장 표가 새 행의 `growth` 로 바뀐다 (단계 배율 ×1.0/1.15/1.3 은 시드 행에 이미 곱해져 있다).
//! `promote_to`·`min_level`·`min_wins`·`min_service_days`·`line_count`·`needs_boss` 는 **이 행에서 다음 단계로** 올라가는 조건이다
//! (유닛 레벨·승전·근속·라인 주특기·보스 동행, D-147. 골드는 없고 희귀도는 횟수를 바꾸지 않는다).
//! 끝 단계 행은 `promote_to` 가 없고 조건은 모두 0 이다. 직업은 고용 때 정해지고 라인 밖 변경은 없다 (첫 버전).
//! 희귀도가 승급 가능한 최종 단계를 정한다 (`UnitRarity::max_tier`). 필드 이름은 플레이어 직업 표(`classes.json`)와 같다.

use serde::{Deserialize, Serialize};

use super::constants::{
    JOB_TIMIDITY_MAGIC, JOB_TIMIDITY_SCOUT, JOB_TIMIDITY_SHIELD, JOB_TIMIDITY_SWORD,
};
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

impl JobLine {
    /// 이 라인 유닛의 겁 (도주 확률 곱 = 겁 ÷ 50, D-158 A).
    pub fn timidity(self) -> u32 {
        match self {
            JobLine::Sword => JOB_TIMIDITY_SWORD,
            JobLine::Shield => JOB_TIMIDITY_SHIELD,
            JobLine::Scout => JOB_TIMIDITY_SCOUT,
            JobLine::Magic => JOB_TIMIDITY_MAGIC,
        }
    }

    /// 이 라인이 쓰는 카탈로그 스킬 ID (기본 사용 순서, D-159 A): 마법 화염구·검 강타·척후 조준 사격·방패 방어.
    pub fn skills(self) -> &'static [&'static str] {
        match self {
            JobLine::Sword => &["power_strike"],
            JobLine::Shield => &["guard"],
            JobLine::Scout => &["aimed_shot"],
            JobLine::Magic => &["fireball"],
        }
    }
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
    /// 승급에 필요한 승전 참가 횟수 (D-147, 희귀도와 무관, 끝 단계는 0).
    #[serde(default)]
    pub min_wins: u32,
    /// 승급에 필요한 근속 게임 일수 (끝 단계는 0).
    #[serde(default)]
    pub min_service_days: u32,
    /// 승급에 필요한 라인 주특기 카운터 (검=근접 적중, 방패=피격, 척후=회피, 마법=MP 스킬, 끝 단계는 0).
    #[serde(default)]
    pub line_count: u32,
    /// 보스 방 승리에 동행한 적이 있어야 승급한다 (최종 단계로 가는 행).
    #[serde(default)]
    pub needs_boss: bool,
    /// 옛 승급 골드 (D-147 로 폐지). 호환을 위해 필드만 남기고 시드는 비워 둔다 (0).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cost: u32,
}

impl UnitJobDef {
    /// 이 단계의 스킬 슬롯 수: 1단계 1칸, 2단계 2칸, 3단계 3칸 (D-159 A, 새 스킬은 콘텐츠 후속이라 칸이 남을 수 있다).
    pub fn skill_slots(&self) -> u32 {
        self.tier
    }

    /// 이 직업이 순서에 넣을 수 있는 스킬 (라인의 카탈로그 스킬 ID, 기본 순서).
    pub fn skill_options(&self) -> &'static [&'static str] {
        self.line.skills()
    }

    /// 플레이어가 정하지 않았을 때의 순서: 라인의 기본 목록을 슬롯 수만큼.
    pub fn default_skill_order(&self) -> Vec<String> {
        self.skill_options()
            .iter()
            .take(self.skill_slots() as usize)
            .map(|id| (*id).to_owned())
            .collect()
    }

    /// 순서 목록이 이 직업에 맞는지: 허용된 스킬만, 중복 없이, 슬롯 수 이하.
    pub fn validate_skill_order(&self, skills: &[String]) -> Result<(), SkillOrderError> {
        let options = self.skill_options();
        for (index, id) in skills.iter().enumerate() {
            if !options.contains(&id.as_str()) {
                return Err(SkillOrderError::NotAllowed(id.clone()));
            }
            if skills[..index].contains(id) {
                return Err(SkillOrderError::Duplicate(id.clone()));
            }
        }
        if skills.len() > self.skill_slots() as usize {
            return Err(SkillOrderError::TooMany {
                slots: self.skill_slots(),
            });
        }
        Ok(())
    }
}

/// 스킬 순서 검증 오류 (D-159 A).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillOrderError {
    /// 이 라인·단계가 허용하지 않는 스킬 ID.
    NotAllowed(String),
    /// 같은 스킬이 두 번 들어 있다.
    Duplicate(String),
    /// 슬롯(단계 수)을 넘는다.
    TooMany { slots: u32 },
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

/// ID 로 직업 행을 찾는다.
pub fn unit_job<'a>(jobs: &'a [UnitJobDef], id: &str) -> Option<&'a UnitJobDef> {
    jobs.iter().find(|job| job.id == id)
}
