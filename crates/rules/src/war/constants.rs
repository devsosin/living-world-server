//! 국경전 수치. 모두 밸런스 가설이다 (design/05, open-questions). 비율은 천분율(`PERMILLE` = 1.0).

use living_world_domain::map::Terrain;

use super::UnitClass;

pub const PERMILLE: u64 = 1_000;
pub const MORALE_MAX: u32 = 100;
/// 이 사기 이하가 된 분대는 무너져 전열에서 빠진다.
pub const ROUT_MORALE: u32 = 20;
/// 단계 수 상한. 넘으면 휴전으로 끝난다.
pub const MAX_PHASES: u32 = 12;

/// 전선 위치(천분율 0~1000): 시작은 가운데, 1000 이면 방어측 거점까지 밀렸다(점령), 0 이면 공격측이 시작점까지 밀렸다.
pub const FRONT_START: i64 = 500;
pub const FRONT_MAX: i64 = 1_000;
/// 한 단계에 전력 차이가 전선을 미는 최대 폭(전력이 한쪽뿐일 때).
pub const FRONT_STEP: i64 = 300;

/// 한 단계에 상대 전력의 이 비율만큼 병력이 줄어든다.
pub const LOSS_RATE: u64 = 120;
/// 손실의 무작위 폭(±).
pub const LOSS_JITTER: u64 = 100;
/// 추격당하는 쪽이 후퇴 단계에 입는 손실 비율 (상대 전력 기준).
pub const PURSUIT_RATE: u64 = 60;

/// 사기 0 일 때의 전력 비율 (100 이면 1.0).
pub const MORALE_POWER_FLOOR: u64 = 500;
/// 보급이 끊긴 분대의 전력 비율, 단계마다 추가로 잃는 사기.
pub const UNSUPPLIED_POWER: u64 = 700;
pub const UNSUPPLIED_MORALE_LOSS: u32 = 4;

/// 단계마다 잃는 기본 사기, 분대 병력의 1% 를 잃을 때마다 더 잃는 사기.
pub const MORALE_BASE_LOSS: u32 = 2;
pub const MORALE_LOSS_PER_LOSS_PERCENT: u32 = 1;
/// 전력이 낮은 편이 더 잃는 사기, 높은 편이 회복하는 사기.
pub const MORALE_LOSING_SIDE_LOSS: u32 = 3;
pub const MORALE_WINNER_RECOVERY: u32 = 2;

/// 강공(`Stance::Press`): 전력 비율과 받는 손실 비율.
pub const PRESS_POWER: u64 = 1_100;
pub const PRESS_DAMAGE_TAKEN: u64 = 1_150;
/// 플레이어 개입 전력 보정 상한(%): 사건 진행도가 목표에 닿으면 방어측이 받는 보정 (가설, SRV-41).
pub const MAX_BOOST_PERCENT: u32 = 50;
/// 단계 난수 시드를 섞는 값 (조우·세력 난수와 갈라 둔다).
pub const PHASE_SEED_MIX: u64 = 0x57A6_E5ED_0000_0003;

/// 병종 기본 전력.
pub fn class_base(class: UnitClass) -> u64 {
    match class {
        UnitClass::Infantry => 1_000,
        UnitClass::Archer => 900,
        UnitClass::Cavalry => 1_100,
    }
}

/// 병종 상성: 보병 > 기병 > 궁병 > 보병 (공격 병종 → 상대 병종의 전력 비율).
pub fn matchup(attacker: UnitClass, defender: UnitClass) -> u64 {
    use UnitClass::{Archer, Cavalry, Infantry};
    match (attacker, defender) {
        (Infantry, Cavalry) | (Cavalry, Archer) | (Archer, Infantry) => 1_400,
        (Cavalry, Infantry) | (Archer, Cavalry) | (Infantry, Archer) => 700,
        _ => 1_000,
    }
}

/// 방어측이 지형에서 받는 전력 비율.
pub fn terrain_defense(terrain: Terrain) -> u64 {
    match terrain {
        Terrain::Plain | Terrain::Water => 1_000,
        Terrain::Forest => 1_100,
        Terrain::Hills => 1_200,
        Terrain::Mountains => 1_300,
        Terrain::Swamp => 900,
    }
}

/// 기병이 지형에서 받는 전력 비율 (양쪽 모두).
pub fn terrain_cavalry(terrain: Terrain) -> u64 {
    match terrain {
        Terrain::Plain | Terrain::Water => 1_000,
        Terrain::Hills => 900,
        Terrain::Forest | Terrain::Swamp | Terrain::Mountains => 700,
    }
}
