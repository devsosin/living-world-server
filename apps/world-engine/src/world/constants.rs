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

/// 이동 서술 빈도 제한 (게임 분, 배속과 무관, D-013): 한 캐릭터 전체 한 줄 간격.
pub const TRAVEL_LINE_GAP_MINUTES: u64 = 8;

/// 종류별 최소 간격 (게임 분): 지형 바뀜·몬스터 흔적·같은 여행자 개체.
pub const TERRAIN_LINE_GAP_MINUTES: u64 = 20;
pub const SIGN_LINE_GAP_MINUTES: u64 = 30;
pub const TRAVELLER_LINE_GAP_MINUTES: u64 = 120;

/// 서술 계기를 살피는 간격 (게임 분). 조우 판정(10분)보다 촘촘해 지형·장소 경계를 놓치지 않는다.
pub const TRAVEL_SAMPLE_MINUTES: u64 = 2;

/// 장소를 "지났다" 고 서술하는 거리 (km).
pub const LANDMARK_PASS_KM: f64 = 1.5;

/// 여행자를 "만났다" 고 서술하는 거리 (km, 가까움 단계 안).
pub const TRAVELLER_MEET_KM: f64 = 1.5;

/// 진행 서술은 이동 거리가 이 이상(km)일 때만 하고, 이동당 최대 2회(절반·남은 약 1/4).
pub const PROGRESS_MIN_TOTAL_KM: f64 = 3.0;
pub const PROGRESS_STEPS: u8 = 2;

/// 몬스터 흔적이 "진행 방향 앞쪽" 인 방위 차이 한도 (45° 단위).
pub const SIGN_AHEAD_TURNS: u8 = 1;

/// 문장 변형을 고를 때 시드·캐릭터·분을 섞는 상수.
pub const VARIANT_MIX: u64 = 0xD6E8_FEB8_6659_FD93;

/// 저장 대기(outbox) 이벤트 수의 상한. DB 가 오래 안 될 때 메모리를 지킨다 (넘으면 오래된 것부터 버리고 오류 로그).
pub const PERSIST_PENDING_EVENT_LIMIT: usize = 50_000;

/// 저장 실패 뒤 다시 시도하기까지의 실제 초.
pub const PERSIST_RETRY_SECONDS: u64 = 1;

/// 시작 때 저장소에서 읽어 이벤트 로그에 되살리는 최근 이벤트 수.
pub const RESTORE_EVENT_COUNT: u32 = 10_000;

/// 재시작 때 따라잡는 꺼진 시간의 상한: 게임 7일 (D-009). 더 오래 꺼져 있었어도 시계는 이만큼만 앞선다.
pub const CATCH_UP_CAP_GAME_SECONDS: u64 = 7 * 24 * 60 * 60;

/// 재접속 요약을 내는 최소 부재 시간 (게임 초, D-019, 가설): 이보다 짧게 비우면 요약하지 않는다.
pub const AWAY_SUMMARY_MIN_GAME_SECONDS: u64 = 3_600;

/// 요약 하이라이트 상한 (D-019).
pub const SUMMARY_HIGHLIGHT_LIMIT: usize = 5;

/// AI 제안이 근거로 삼은 상태 버전이 이보다 더 낡으면 거부한다 (가설, open-questions 27번).
pub const PROPOSAL_MAX_STALE_VERSIONS: u64 = 50;

/// 채팅(`chat_message`) 구독 채널 크기 (느린 구독자는 놓친다: `GET …/chat` 이 메운다).
pub const CHAT_CHANNEL_CAPACITY: usize = 64;
