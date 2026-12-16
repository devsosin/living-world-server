//! Chief 정책 수치. 모두 밸런스 가설이다 (design/07 "PHASE 1 Chief 정책", open-questions 77번).
//! 효용은 정수 밀리 단위라 결정이 부동소수 오차와 무관하다.

/// 행동별 비용·효과.
pub const SCOUT_FOOD_COST: u32 = 20;
pub const ATTACK_FOOD_COST: u32 = 100;
/// 공격을 시작하려면 있어야 하는 최소 병력.
pub const ATTACK_MIN_TROOPS: u32 = 200;
pub const NEGOTIATE_FOOD_COST: u32 = 30;
/// 식량 보급: 호위에 병력을 쓰고 식량을 들여온다.
pub const SUPPLY_FOOD_TROOPS_COST: u32 = 10;
pub const SUPPLY_FOOD_GAIN: u32 = 120;
/// 병력 보급(모집): 식량을 쓰고 병력을 모은다.
pub const SUPPLY_TROOPS_FOOD_COST: u32 = 60;
pub const SUPPLY_TROOPS_GAIN: u32 = 50;

/// 병력 1 명당 식량이 이보다 적으면 식량이 모자란 것으로 본다 (임계값).
pub const FOOD_PER_TROOP_LOW: u32 = 1;
/// 이 위험도(0~100) 이상이면 위험이 높다.
pub const RISK_HIGH: u8 = 60;

/// 효용: 행동 기본값과 가산점.
pub const WAIT_BASE: i64 = 100;
pub const SCOUT_BASE: i64 = 50;
pub const SCOUT_HOSTILE: i64 = 100;
pub const SCOUT_RAIDER_HUNGRY: i64 = 300;
pub const ATTACK_ADVANTAGE_PER_PERCENT: i64 = 4;
pub const ATTACK_TENSION: i64 = 100;
pub const ATTACK_WAR: i64 = 300;
pub const ATTACK_RAIDER: i64 = 150;
pub const ATTACK_RAIDER_HUNGRY: i64 = 500;
pub const ATTACK_NON_RAIDER: i64 = -300;
pub const SUPPLY_BASE: i64 = 50;
pub const SUPPLY_FOOD_LOW: i64 = 500;
pub const SUPPLY_TRADE_BLOCKED: i64 = 700;
pub const SUPPLY_DEFENDER_RISK: i64 = 600;
pub const SUPPLY_TROOPS_HALF: i64 = 100;
pub const NEGOTIATE_TENSION: i64 = 150;
pub const NEGOTIATE_WAR: i64 = 400;
pub const NEGOTIATE_TRADER: i64 = 250;
pub const NEGOTIATE_DEFENDER: i64 = 100;
/// 동점을 흩는 난수 가산 상한(밀리). 후보마다 난수를 하나씩 쓴다.
pub const JITTER: i64 = 10;

/// 세력별 기질 (정적 데이터에 없는 세력은 `DEFAULT_TEMPERAMENT`).
pub const TEMPERAMENTS: [(&str, super::Temperament); 3] = [
    ("redfang_orcs", super::Temperament::Raider),
    ("arden_kingdom", super::Temperament::Defender),
    ("merchant_league", super::Temperament::Trader),
];
pub const DEFAULT_TEMPERAMENT: super::Temperament = super::Temperament::Defender;

/// 지역 위험도 한 단계가 Chief 위험 입력(0~100)에 더하는 값, 사건 위험 가산 한 단계의 값.
pub const RISK_PER_DANGER: u8 = 20;
pub const RISK_PER_EVENT_BONUS: u8 = 10;
