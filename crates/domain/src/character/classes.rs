//! 직업 정의 (design/21, D-029·D-040, design/27 "데이터와 코드의 경계"). **서버 정적 데이터**: 요건을 채우기 전에는
//! 후보가 보이지 않으므로(스킬 숨김 원칙과 같다) 이 표는 프로토콜로 나가지 않는다.
//! 정의(이름·수치·요건·매개변수)는 카탈로그 시드 `catalog/seed/classes.json` 의 행이고, 요건 유형마다 판정 로직(핸들러)은
//! `living_world_rules::class` 의 `match` 한 곳이 가진다. 알 수 없는 `type` 은 읽을 때 거부된다.

use serde::{Deserialize, Serialize};

use super::job::Job;
use crate::ids::SkillId;
use crate::item::WeaponType;
use crate::stats::{BaseStats, StatId};

/// 직업 선택 요건 한 줄: `type` 을 가진 행. 유형을 더하면 `rules::class` 의 판정 `match` 가 컴파일 오류로 알려 준다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ClassRequirement {
    /// 그 계열 무기 숙련 `level` 단계 이상.
    WeaponProficiency { weapon: WeaponType, level: u32 },
    /// 그 스킬을 발견했다.
    SkillDiscovered { skill: SkillId },
    /// NPC 이벤트 `event` 를 완료했다 (이벤트 직업·숨은 전직 조건, design/21). 이벤트는 NPC 선택지(`complete_event`)가 끝낸다.
    EventCompleted { event: String },
    /// 수련 포함 기본 스탯(4종, `stat_totals`)이 `min` 이상 (design/33, 장비 보정은 보지 않는다).
    StatBaseAtLeast { stat: StatId, min: u32 },
    /// 단련(`PASSIVES` 의 `passive` ID) 단계가 `level` 이상 (1~5).
    PassiveAtLeast { passive: String, level: u32 },
}

/// 직업 하나의 정의.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassDef {
    /// 직업 ID (`Job` 의 snake_case 이름).
    pub id: Job,
    pub name: String,
    pub kind: ClassKind,
    /// 후보 목록에서 보이는 순서 (작은 값이 먼저). 시드 행은 ID 순이라 순서를 값으로 둔다.
    pub order: u32,
    /// 모두 채워야 후보가 된다. 비어 있으면 항상 후보다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requirements: Vec<ClassRequirement>,
    /// 이 직업을 얻을 때 부여되는 스킬 (상인의 `haggling`, D-036).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grants_skill: Option<SkillId>,
    /// 1레벨 기본 스탯 (design/33). 전직 직업(`advanced`)은 고른 기본 직업의 표를 이어받아 비운다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<BaseStats>,
    /// 레벨당 자동 성장, 1/1000 단위 정수 (합계는 버림). 전직 직업은 비운다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth: Option<BaseStats>,
    /// 권장 배분 스탯 (레벨마다 1포인트를 여기에 넣는 빌드가 표의 기준이다). 전직 직업은 비운다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recommended_stat: Option<StatId>,
}

/// 직업 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClassKind {
    /// 시작 직업(모험가): 후보 목록에 나오지 않고 성장 표만 가진다.
    Starting,
    /// 모험가에서 한 번 고르는 기본 직업.
    Basic,
    /// 기본 직업을 고른 뒤 어떤 기본 직업에서든 갈 수 있는 전직.
    Advanced,
}

/// 직업 정의 찾기.
pub fn class_def(classes: &[ClassDef], job: Job) -> Option<&ClassDef> {
    classes.iter().find(|def| def.id == job)
}
