//! 국경전 엔진 쪽 고정 값. 수치는 모두 가설이다 (open-questions: SRV-41). 전투 수치는 `rules::war::constants`.

use living_world_rules::movement::UNSTABLE_STABILITY;
use living_world_rules::war::UnitClass;

/// 전쟁 단계 간격 (게임 시간). `MAX_PHASES`(12) × 3 = 36 시간으로 국경전 사건 시한(48 시간) 안에 끝난다.
pub const WAR_PHASE_HOURS: u64 = 3;

/// 공격측이 투입하는 병력 비율(%)과, 앞 단계를 막지 못한 횟수(악화)마다 더하는 비율, 그 상한.
pub const ATTACKER_COMMIT_PERCENT: u32 = 60;
pub const ESCALATION_COMMIT_PERCENT: u32 = 5;
pub const MAX_COMMIT_PERCENT: u32 = 80;
/// 방어측 세력이 투입하는 병력 비율(%). 점령당할 영토의 경비병은 전부 따로 편성된다.
pub const DEFENDER_COMMIT_PERCENT: u32 = 28;

/// 병종 편성 비율(%): 공격측은 기병이 많고 방어측은 궁병이 많다.
pub const ATTACKER_SPLIT: [(UnitClass, u32); 3] = [
    (UnitClass::Infantry, 50),
    (UnitClass::Archer, 20),
    (UnitClass::Cavalry, 30),
];
pub const DEFENDER_SPLIT: [(UnitClass, u32); 3] = [
    (UnitClass::Infantry, 50),
    (UnitClass::Archer, 30),
    (UnitClass::Cavalry, 20),
];

/// 분대 번호: 공격측 1~3, 방어측 세력군 4~6, 영토 경비병 분대 7 (끝난 뒤 경비병으로 되돌리려고 구별한다).
pub const ATTACKER_FIRST_SQUAD: u32 = 1;
pub const DEFENDER_FIRST_SQUAD: u32 = 4;
pub const GARRISON_SQUAD: u32 = 7;

/// 방어 성공 때 안정도 상승, 점령 직후의 안정도, 점령군이 남기는 주둔 비율(생존 병력의 %).
pub const DEFENSE_STABILITY_GAIN: i32 = 10;
pub const OCCUPIED_STABILITY: u8 = 30;
pub const OCCUPIER_GARRISON_PERCENT: u32 = 40;

/// 점령 직후는 불안정해야 한다: 그래야 위험도 가산(`rules::movement::region_bonus`)이 붙는다.
const _: () = assert!(OCCUPIED_STABILITY < UNSTABLE_STABILITY);

/// 전선(천분율)을 보고의 백분율로 바꾸는 나눗수.
pub const FRONT_PERMILLE_PER_PERCENT: i64 = 10;
