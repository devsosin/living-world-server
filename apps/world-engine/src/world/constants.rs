//! 월드 모듈 고정 값.

/// PHASE 0 의 유일한 월드 ID (URL `/worlds/{world_id}/…` 형식만 유지, 나중에 복제·추가 가능).
pub const DEV_WORLD_ID: &str = "dev";

/// 월드 액터 mailbox 크기 (가득 차면 요청이 자리를 기다린다).
pub const MAILBOX_CAPACITY: usize = 64;

/// 메모리에 보관하는 멱등 키 수 (design/15: 최근 1,000개).
pub const IDEMPOTENCY_LIMIT: usize = 1_000;

/// 메모리에 보관하는 이벤트 수 (재접속 재전송용).
pub const EVENT_LOG_LIMIT: usize = 10_000;

/// 최근 이벤트 조회(`GET …/events`)의 기본 개수.
pub const EVENTS_DEFAULT_LIMIT: usize = 50;

/// 최근 이벤트 조회 한 번의 최대 개수 (더 크게 달라 해도 이만큼만 준다).
pub const EVENTS_MAX_LIMIT: usize = 200;

/// 이벤트 구독 채널 크기 (느린 구독자는 놓친 만큼 `since` 로 따라잡는다).
pub const EVENT_CHANNEL_CAPACITY: usize = 256;

/// 월드가 시작할 때의 `state_version`.
pub const INITIAL_STATE_VERSION: u64 = 1;

/// 조우 판정·종 선택 난수 시드 (서버 하나가 난수를 쥔다. 재현 가능한 시험용 고정값).
pub const RNG_SEED: u64 = 0x4C57_0001;

/// 조우 상대 개체 번호의 시작점 (플레이어 부대 개체 번호와 겹치지 않게 크게 둔다).
pub const INITIAL_ENTITY_ID: u64 = 1_000_000;

/// 재접속 때 한 번에 다시 보내는 이벤트 수의 상한 (이보다 많이 놓쳤으면 스냅샷으로 복구한다).
pub const REPLAY_LIMIT: u64 = 500;

/// 전투 메시지 구독 채널 크기 (프레임은 재전송 대상이 아니므로 느린 구독자는 놓친다).
pub const BATTLE_CHANNEL_CAPACITY: usize = 64;

/// 주변 갱신(`nearby_updated`) 구독 채널 크기 (느린 구독자는 놓친다: 다음 갱신·스냅샷이 메운다).
pub const NEARBY_CHANNEL_CAPACITY: usize = 16;

/// 캐릭터당 주변 갱신 간격 (게임 분, 배속과 무관). 이동 시작·정지·접촉 종료는 즉시 1회 더 보낸다.
pub const NEARBY_INTERVAL_MINUTES: u64 = 10;
