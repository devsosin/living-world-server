//! 스킬 정의. 발견 조건은 여기가 아니라 서버 전용 `discovery` 에 있다 (D-035).

use serde::{Deserialize, Serialize};

use super::learn::SkillLearn;
use crate::ids::SkillId;

/// 스킬 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SkillKind {
    /// 전투 중 MP 를 써서 쓰는 스킬.
    Active { mp_cost: u32 },
    /// 항상 적용되는 스킬.
    Passive,
}

/// 스킬 요건이 가리키는 능력치 (D-039).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatKind {
    MaxHp,
    MaxMp,
    Attack,
    Defense,
    Accuracy,
    Evasion,
}

/// 최소 능력치 요건 한 줄 (`effective_stats` 로 평가한다).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatRequirement {
    pub stat: StatKind,
    pub min: u32,
}

/// 스킬 정의. 발견한 뒤에야 플레이어에게 보이는 값만 담는다(발견 조건은 담지 않는다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
    pub id: SkillId,
    pub name: String,
    pub kind: SkillKind,
    /// 사용에 필요한 최소 능력치. 없으면 요건 없음.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requirements: Vec<StatRequirement>,
    /// 숙련 단계별 효과 문장 (표시용).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mastery_effects: Vec<String>,
    /// 아이콘 해시 12자리 (`sha256("living-world/skill-icon/<id>")` 앞 12자리, 클라이언트 아틀라스 프레임 이름). 없으면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// 발견만 한 상태에서 익히는 조건과 힌트 (D-074·D-080). 서버 전용: 조건은 나가지 않는다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub learn: Option<SkillLearn>,
}
