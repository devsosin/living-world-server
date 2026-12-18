//! 스킬 정의. 발견 조건은 여기가 아니라 서버 전용 `discovery` 에 있다 (D-035).

use serde::{Deserialize, Serialize};

use super::learn::SkillLearn;
use crate::ids::SkillId;
use crate::item::WeaponType;

/// 스킬 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SkillKind {
    /// 전투 중 MP 를 써서 쓰는 스킬.
    Active { mp_cost: u32 },
    /// 항상 적용되는 스킬.
    Passive,
}

/// 스킬 요건이 가리키는 능력치(`Attributes` 의 파생값 항목) 종류 (D-039). 이름은 유지한다.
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

/// 스킬 습득 조건 등급 (D-094). **서버 비공개**: 응답·픽스처에 나가지 않는다. 조건 값을 고르는 기준일 뿐 규칙 분기는 없다.
/// 알 수 없는 값은 시드를 읽을 때 거부된다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillTier {
    /// 기본 직업 경로와 첫 생활 스킬: 발견 뒤 보통 플레이로 몇 번의 전투 안에 익힌다.
    Basic,
    /// 빈사·숙련 연계·먼 지역 같은 경험형: 수십 전 또는 특정 경험이 필요하다.
    Hidden,
}

/// 스킬 정의. 발견한 뒤에야 플레이어에게 보이는 값만 담는다(발견 조건은 담지 않는다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
    pub id: SkillId,
    pub name: String,
    /// 습득 조건 등급 (서버 비공개).
    pub tier: SkillTier,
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
    /// 공격력 식에 쓸 무기 계열 (design/33). 있으면 장착 무기와 상관없이 그 계열의 주 스탯 식을 쓴다
    /// (`stats::main_stat`). 지팡이가 아닌 계열이면 무기 기술이라 그 계열 무기를 들어야 쓴다 (`required_weapon`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scales_as: Option<WeaponType>,
}

impl Skill {
    /// 이 스킬을 쓰려면 들어야 하는 무기 계열. 지팡이가 아닌 `scales_as` 는 무기 기술이라 그 계열 무기가 필요하고,
    /// 주문(지팡이 계열, 지능 식)과 계열이 없는 스킬은 어떤 무기로도 쓴다 (소유자 결정 2026-12-18).
    pub fn required_weapon(&self) -> Option<WeaponType> {
        self.scales_as.filter(|family| *family != WeaponType::Staff)
    }
}
