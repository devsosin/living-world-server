//! 발견만 한 스킬을 익히는 조건 (D-074·D-080). **서버 정적 데이터**: 조건은 어떤 응답에도 나가지 않고
//! 모호한 힌트만 스냅샷에 실린다 (D-035 와 같은 숨김 원칙). 정의(유형·매개변수·힌트)는 카탈로그 시드
//! `catalog/seed/skills.json` 의 `learn` 이고, 유형마다 판정 로직(핸들러)은 `living_world_rules::skill::learn`
//! 의 `match` 한 곳이 가진다. 알 수 없는 `type` 은 읽을 때 거부된다.

use serde::{Deserialize, Serialize};

use super::skill::StatKind;
use crate::ids::{RegionId, SkillId};
use crate::stats::StatId;

/// 익힘 조건 한 줄. 유형을 더하면 `rules::skill::learn` 의 판정 `match` 가 컴파일 오류로 알려 준다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum LearnCondition {
    /// 그 스킬을 쓴 적과의 전투를 살아서 끝낸 횟수 누적 (쓴 횟수만큼 센다).
    SurvivedSkill { times: u32 },
    /// 그 스킬을 쓴 적을 쓰러뜨리며 이긴 전투 횟수 누적.
    DefeatUser { times: u32 },
    /// 그 스킬을 쓴 적과의 전투에서 최저 HP 가 `hp_percent`% 이하로 내려갔다가 살아남았다.
    NearDeath { hp_percent: u32 },
    /// 다른 스킬의 숙련 단계가 `level` 이상이다.
    RelatedMastery { skill: SkillId, level: u32 },
    /// 능력치(장비 반영)가 `min` 이상이다.
    StatAtLeast { stat: StatKind, min: u32 },
    /// 수련 포함 기본 스탯(4종)이 `min` 이상이다 (장비 보정 제외).
    StatBaseAtLeast { stat: StatId, min: u32 },
    /// 단련(`PASSIVES` 의 ID) 단계가 `level` 이상이다.
    PassiveAtLeast { passive: String, level: u32 },
    /// 그 지역에서 끝난 전투다.
    InRegion { region: RegionId },
}

/// 스킬 하나의 익힘 정의: 힌트(공개)와 조건(비공개). 조건 중 **하나라도** 채우면 익힌다 (D-080 A).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillLearn {
    /// 모호한 힌트 문장 (목격만 한 스킬의 스냅샷·도감에만 실린다).
    pub hint: String,
    pub conditions: Vec<LearnCondition>,
}

/// 카운터 조건의 누적 값 (스킬·조건 순번별 한 칸, 서버 내부).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearnCounter {
    pub skill: SkillId,
    /// `SkillLearn.conditions` 안의 순번.
    pub index: u32,
    pub count: u32,
}
