//! 단련 진행. 서버 안에서는 정확한 값을 쓰고, 스냅샷에는 단계와 거친 문구만 싣는다 (design/33 가시성 목록, 소유자 2026-12-18 J-3 B).

use living_world_domain::character::{Character, PASSIVES, PassiveKind};

const WALKING_PHRASES: [&str; 5] = [
    "걸음이 아직 서툴다",
    "걸음이 가벼워지고 있다",
    "걸음이 몸에 익었다",
    "먼 길도 거뜬하다",
    "길 위의 달인이다",
];
const TOUGHNESS_PHRASES: [&str; 5] = [
    "맞는 데 아직 서툴다",
    "맷집이 붙기 시작했다",
    "웬만한 타격은 버틴다",
    "단단한 몸이 되었다",
    "강철 같은 몸이다",
];
const WEAPON_PHRASES: [&str; 5] = [
    "아직 손에 설다",
    "손에 붙기 시작했다",
    "익숙한 솜씨다",
    "능숙한 솜씨다",
    "달인의 경지다",
];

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

impl PassiveProgress {
    /// 단계의 거친 문구 (스냅샷에 싣는 것은 이것뿐이다, 숫자 없음).
    pub fn phrase(&self) -> &'static str {
        passive_phrase(self.id, self.level)
    }
}

/// 단련 한 줄의 단계(1~5)별 거친 문구. 범위를 넘는 단계는 가장자리 문구다.
pub fn passive_phrase(id: &str, level: u32) -> &'static str {
    let table = match id {
        "walking" => &WALKING_PHRASES,
        "toughness" => &TOUGHNESS_PHRASES,
        _ => &WEAPON_PHRASES,
    };
    let index = usize::try_from(level.saturating_sub(1)).unwrap_or(0);
    table[index.min(table.len() - 1)]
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
