//! 전투 런타임 고정 값.

/// 전투 하나의 메시지함 크기 (입력·스냅샷 요청). 가득 차면 입력이 자리를 기다린다.
pub const INBOX_CAPACITY: usize = 32;

/// 전투 하나가 받는 입력 수 상한 (멱등 키 기록과 명령 로그가 무한히 늘지 않게 한다).
/// 틱 상한 150 에 틱당 입력 몇 개면 충분하다 (가설).
pub const MAX_INPUTS: usize = 1_000;

/// 이 수 이상의 유닛이 있는 전투의 틱은 `block_in_place` 로 돌려 같은 워커의 다른 태스크(월드 틱·WebSocket 전송)가
/// 기다리지 않게 한다. 작은 전투는 틱이 마이크로초 단위라 그대로 둔다.
pub const LARGE_BATTLE_UNITS: usize = 200;
/// 틱 처리가 틱 간격의 이 비율을 넘으면 경고를 남긴다 (SRV-155 예산: p99 ≤ 25%).
pub const SLOW_TICK_RATIO: f64 = 0.25;
