//! 포획 가능한 대상의 성공률 입력.

use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::monster::MonsterSpecies;

/// 포획 가능 종의 성공률 입력. 포획 불가 종은 프로필 자체가 없다 (`None`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TameProfile {
    /// 포획 뒤 개체가 기억하는 종. 종 정의 없이 만든 테스트 참가자는 `None`.
    pub species: Option<MonsterSpeciesId>,
    /// 종 기본률.
    pub base_rate: f64,
    /// 대상 저항.
    pub resistance: f64,
}

impl TameProfile {
    /// 종 정의에서 만든다. `capturable` 이 아니면 `None` (테이밍 버튼 비활성).
    pub fn from_species(species: &MonsterSpecies) -> Option<TameProfile> {
        species.capturable.then(|| TameProfile {
            species: Some(species.id.clone()),
            base_rate: species.base_capture_rate,
            resistance: species.capture_resistance,
        })
    }
}
