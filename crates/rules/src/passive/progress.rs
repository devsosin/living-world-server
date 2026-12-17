//! 스냅샷용 단련 진행: 정확한 값이 화면에 보인다 (D-038 과 같다).

use living_world_domain::character::{Character, PASSIVES, PassiveKind};

/// 단련 한 줄의 진행.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassiveProgress {
    pub id: &'static str,
    pub level: u32,
    /// 지금 카운터 값 (걷기는 분, 맷집은 피격 횟수, 무기는 적중 횟수).
    pub progress: u32,
    /// 다음 단계가 되는 카운터 값 (최고 단계면 `None`).
    pub next_at: Option<u32>,
}

/// 켜진 단련 전체의 진행 (정의표 순서). 아직 쓰지 않은 계열은 1 단계, 0 이다.
pub fn passive_progress(character: &Character) -> Vec<PassiveProgress> {
    PASSIVES
        .iter()
        .filter(|def| def.enabled)
        .map(|def| {
            let progress = match def.kind {
                PassiveKind::Weapon(weapon) => character
                    .weapon_proficiency
                    .iter()
                    .find(|p| p.weapon_type == weapon)
                    .map_or(0, |p| p.counter),
                kind => character.passives.value(kind),
            };
            PassiveProgress {
                id: def.id,
                level: def.level(progress),
                progress,
                next_at: def.next_at(progress),
            }
        })
        .collect()
}
