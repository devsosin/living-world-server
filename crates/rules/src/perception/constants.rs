//! 지각·배회 고정 값 (D-010·D-011, 수치는 가설이며 docs `design/03` 과 맞춘다).

/// 기본 지각 반경 (km).
pub const BASE_RADIUS_KM: f64 = 5.0;

/// 유효 반경 하한·상한 (km).
pub const MIN_RADIUS_KM: f64 = 0.8;
pub const MAX_RADIUS_KM: f64 = 8.0;

/// 가까움 단계는 `R / NEAR_DIVISOR` 안이다.
pub const NEAR_DIVISOR: f64 = 3.0;

/// 몬스터 흔적·장소가 보이는 바깥 한계는 `R × OUTER_FACTOR` 이다.
pub const OUTER_FACTOR: f64 = 1.5;

/// 거리 반올림 단위 (km): 가까움은 0.5, 그 밖은 1.
pub const NEAR_ROUND_KM: f64 = 0.5;
pub const FAR_ROUND_KM: f64 = 1.0;

/// 변화 추이를 직전 판정과 비교하는 간격 (게임 분, 판정 주기와 같다).
pub const TREND_WINDOW_MINUTES: u64 = 10;

/// 이만큼(km) 이상 달라져야 가까워지거나 멀어진다고 본다.
pub const TREND_EPSILON_KM: f64 = 0.25;

/// 이 거리(km) 안의 장소는 "지금 서 있는 곳"이라 주변 항목에 넣지 않는다.
pub const LANDMARK_HERE_KM: f64 = 0.25;

/// 노선을 오가는 개체의 걷는 속도 (km/h).
pub const TRAVELLER_SPEED_KMH: f64 = 3.0;
pub const CARAVAN_SPEED_KMH: f64 = 2.0;

/// 장소 주변을 한 바퀴 도는 시간 (게임 시간): 하한과 변동 폭.
pub const ORBIT_PERIOD_MIN_HOURS: f64 = 5.0;
pub const ORBIT_PERIOD_SPREAD_HOURS: f64 = 4.0;

/// 개체 시드를 월드 시드와 섞는 상수 (황금비 기반).
pub const ROAMER_SEED_MIX: u64 = 0x9E37_79B9_7F4A_7C15;

/// 먼저 발견 (D-010·D-015): 적대 개체가 이 거리(km) 안이면 판정 주기마다 `NOTICE_PERCENT` % 로 조우가 열린다.
pub const NOTICE_RADIUS_KM: f64 = 1.5;
pub const NOTICE_PERCENT: f64 = 40.0;

/// 접근 확정: `approach_nearby` 로 다가가 이 거리(km) 안이 되면 접촉이 확정된다.
pub const APPROACH_CONTACT_KM: f64 = 0.5;

/// 쓰러뜨린 무리가 다시 나타나기까지 (게임 시간).
pub const RESPAWN_HOURS: u64 = 6;

/// 달리는 중 흔적(sign 단계)을 발견할 확률 배율 (D-005, 가설). 걷기는 1.0 이다.
/// 속도와 맞바꾸는 대가라 계측 후 조정한다.
pub const RUN_TRACE_DISCOVERY_FACTOR: f64 = 0.5;
