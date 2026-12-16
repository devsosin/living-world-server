//! 흔적 조사 고정 값 (design/22·21, 수치는 가설).

/// 조사하려면 흔적 지점에서 이 거리(km) 안이어야 한다 (`approach_nearby` 로 다가간다).
pub const INVESTIGATE_RANGE_KM: f64 = 0.5;

/// 조사 한 번이 쓰는 게임 시간 (분).
pub const INVESTIGATE_MINUTES: u64 = 20;

/// 같은 체인의 조사 사이 최소 간격 (게임 분, 조사를 시작한 시각 기준).
pub const INVESTIGATE_GAP_MINUTES: u64 = 30;

/// 장소가 드러나는 데 필요한 단서 수: 기본, 추적 숙련이 충분할 때.
pub const CLUES_NEEDED: u32 = 3;
pub const CLUES_NEEDED_TRACKING: u32 = 2;

/// 이 숙련 이상이면 필요 단서가 줄어든다 (`tracking`).
pub const TRACKING_MASTERY_FEWER_CLUES: u32 = 3;

/// 정찰 숙련 한 단계가 반경에 더하는 비율과 상한 (`1 + 0.1 × 숙련`, 최대 1.5).
pub const SCOUTING_RADIUS_PER_LEVEL: f64 = 0.1;
pub const SCOUTING_RADIUS_MAX_FACTOR: f64 = 1.5;

/// 방위 힌트의 거리 반올림 단위(km): 추적 미발견 2, 숙련마다 0.25 씩 줄고 하한 0.5.
pub const HINT_STEP_KM: f64 = 2.0;
pub const HINT_STEP_PER_LEVEL_KM: f64 = 0.25;
pub const HINT_STEP_MIN_KM: f64 = 0.5;

/// 자동 발견 탐색 게이지 (design/29 6.6, D-073 C·D-097·D-098, 수치는 가설).
/// 게이지를 올리는 틱 간격 (게임 분).
pub const EXPLORE_TICK_MINUTES: u64 = 10;
/// 게이지 단계: 2 막연한 느낌, 4 방위, 6 첫 지점이 드러난다 (게이지는 6 에서 멈춘다).
pub const GAUGE_VAGUE: u32 = 2;
pub const GAUGE_BEARING: u32 = 4;
pub const GAUGE_EXPOSE: u32 = 6;
/// 틱당 증가량 (깊이: 가장자리·중간·깊음·중심).
pub const GAUGE_PER_TICK: [u32; 4] = [1, 1, 2, 2];
/// 정찰 숙련이 이 값 이상이면 틱당 증가량에 더하는 값과, 한 틱 최대 증가량.
pub const GAUGE_SCOUT_MASTERY: u32 = 3;
pub const GAUGE_SCOUT_BONUS: u32 = 1;
pub const GAUGE_TICK_MAX: u32 = 3;
/// 흔적 지각 반경에 곱하는 깊이 배수 (깊이: 가장자리·중간·깊음·중심, D-098).
pub const TRACE_DEPTH_FACTOR: [f64; 4] = [1.0, 1.0, 0.8, 0.8];
/// 체인 색인의 칸 한 변 (km).
pub const TRAIL_CELL_KM: f64 = 5.0;

/// 체인이 요구하는 추적 숙련: 연결된 던전 권장 레벨 구간 `(구간 상한 레벨, 숙련)` (D-100, 수치는 가설).
/// 상한을 넘으면 `REQUIRED_TRACKING_TOP`.
pub const REQUIRED_TRACKING_BANDS: [(u32, u32); 3] = [(3, 0), (6, 1), (8, 2)];
pub const REQUIRED_TRACKING_TOP: u32 = 3;
