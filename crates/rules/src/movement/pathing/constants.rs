//! 길찾기·이동 시간 고정 값 (모두 플레이로 조정하는 가설, design/03·04).

/// 기본 도로 속도 (km/h).
pub const BASE_ROAD_SPEED_KMH: f64 = 4.0;

/// 도로 위 속도 배율 (지형 배율 대신 쓴다).
pub const ROAD_MULTIPLIER: f64 = 1.0;

/// 걷기의 지형별 배율 (도로 1.0 기준).
pub const WALK_PLAIN: f64 = 0.7;
pub const WALK_FOREST: f64 = 0.5;
pub const WALK_HILLS: f64 = 0.5;
pub const WALK_SWAMP: f64 = 0.35;
pub const WALK_MOUNTAINS: f64 = 0.3;

/// 선분 속도·통행을 검사하는 표본 간격 (km).
pub const SAMPLE_STEP_KM: f64 = 0.1;

/// 단순화 때 직선 비용이 원래 경로 비용보다 이만큼(초) 더 들어도 허용하는 오차.
pub const SMOOTHING_TOLERANCE_SECONDS: f64 = 1e-6;

/// 시간(시)을 초로.
pub const SECONDS_PER_HOUR: f64 = 3600.0;

/// 달리기 속도 배율 (걷기 대비, 가설). 지형 규칙은 걷기와 같다 (D-005).
pub const RUN_SPEED_FACTOR: f64 = 1.5;
