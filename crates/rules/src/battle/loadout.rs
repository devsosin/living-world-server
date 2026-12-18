//! 플레이어 캐릭터가 이 전투에서 쓸 수 있는 스킬 (발견한 스킬만, D-035). 엔진이 발견·숙련·요건 평가
//! 결과로 만들어 `BattleSetup` 에 싣는다. 싣지 않으면 옛 동작(화염구·방패 방어, 숙련 1)이다.

use living_world_domain::item::WeaponType;

use super::skills::Ability;
use crate::skill::RequirementUnmet;

/// 발견한 전투 스킬 하나. `unmet` 이 있으면 스탯 요건 미달이라 쓸 수 없다 (D-039).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AbilityGrant {
    pub ability: Ability,
    /// 숙련 단계 1~5.
    pub mastery: u32,
    pub unmet: Option<RequirementUnmet>,
    /// 이 스킬의 계열 공격 식으로 계산한 공격값 (28 부터, `scales_as`). 없으면 유닛의 공격력 그대로다.
    #[serde(default)]
    pub attack: Option<u32>,
    /// 활 단련의 사거리 보정 (1/4 칸 단위, 28 부터, 조준 사격만). 없으면 0.
    #[serde(default)]
    pub range_quarters: u32,
    /// 무기 기술(`scales_as` 가 지팡이가 아닌 계열)인데 그 계열 무기를 들고 있지 않으면 필요한 계열 (28 부터). 있으면 쓸 수 없다.
    #[serde(default)]
    pub requires_weapon: Option<WeaponType>,
}

/// 발견한 전투 스킬 목록. 미발견 스킬은 없다.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SkillLoadout {
    pub grants: Vec<AbilityGrant>,
}
