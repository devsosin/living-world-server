//! 월드 모듈 고정 값.

/// PHASE 0 의 유일한 월드 ID (URL `/worlds/{world_id}/…` 형식만 유지, 나중에 복제·추가 가능).
pub const DEV_WORLD_ID: &str = "dev";

/// 월드 액터 mailbox 크기 (가득 차면 요청이 자리를 기다린다).
pub const MAILBOX_CAPACITY: usize = 64;

/// 메모리에 보관하는 멱등 키 수 (design/15: 최근 1,000개).
pub const IDEMPOTENCY_LIMIT: usize = 1_000;

/// 메모리에 보관하는 이벤트 수 (재접속 재전송용).
pub const EVENT_LOG_LIMIT: usize = 10_000;

/// 이벤트 구독 채널 크기 (느린 구독자는 놓친 만큼 `since` 로 따라잡는다).
pub const EVENT_CHANNEL_CAPACITY: usize = 256;

/// 월드가 시작할 때의 `state_version`.
pub const INITIAL_STATE_VERSION: u64 = 1;
