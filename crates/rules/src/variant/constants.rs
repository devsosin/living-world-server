//! 개체 변이 수치 (D-045 B, 모두 가설이고 플레이 테스트로 조정한다).

/// 희귀 등급 굴림의 범위: `해시 % 100000`.
pub const RARITY_SPAN: u64 = 100_000;
/// 이 값 미만이면 전설 (약 0.3%).
pub const LEGENDARY_BELOW: u64 = 300;
/// 이 값 미만이면 희귀 (약 2%).
pub const RARE_BELOW: u64 = 2_300;
/// 이 값 미만이면 특이 (약 10%), 나머지는 일반.
pub const UNCOMMON_BELOW: u64 = 12_300;

/// 능력치 편차의 한쪽 폭 (−8~+8%).
pub const STAT_ROLL_SPREAD: i8 = 8;

/// 특성 효과 배율 (%): 특이 ×1.0, 희귀 ×1.5, 전설 ×2.0.
pub const EFFECT_PERCENT: [u32; 3] = [100, 150, 200];
/// 포획 확률 배수 (%): 특이 −10%, 희귀 −25%, 전설 −40% (상대 감소).
pub const CAPTURE_PERCENT: [u32; 3] = [90, 75, 60];
/// 처치·포획 경험치 배수 (%): ×1.2, ×1.5, ×2.5.
pub const XP_PERCENT: [u32; 3] = [120, 150, 250];
/// 등급별 특성 수: 특이 1, 희귀 2, 전설 2.
pub const TRAIT_COUNT: [usize; 3] = [1, 2, 2];

/// 설명 문구 속 값 자리표시자.
pub const VALUE_PLACEHOLDER: &str = "{}";
