//! 유닛 외형 단서: 클라이언트가 스프라이트를 고르는 데 쓰는 종·직업·무기 계열 (전투 규칙에는 영향이 없다).

use living_world_domain::character::Job;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::item::WeaponType;

/// 유닛 하나의 외형. 모두 선택이며 모르는 값은 비워 둔다.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UnitLook {
    /// 몬스터(적·포획 개체)의 종.
    pub species: Option<MonsterSpeciesId>,
    /// 플레이어 캐릭터의 직업.
    pub job: Option<Job>,
    /// 손에 든 무기의 계열.
    pub weapon_type: Option<WeaponType>,
    /// 부대의 용병이면 `true`.
    pub mercenary: bool,
}
