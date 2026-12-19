//! 운영 도구 레코드 (SRV-78): 감사 기록 조회 조건, 이벤트 로그 조회 조건·한 줄, 월드 일시정지 상태.
//! 조회는 모두 키 기준 페이지 넘김이다 (`before` 보다 오래된 것을 최신 순으로 `limit` 개).

use living_world_protocol::WorldEvent;

/// 감사 기록의 조작 이름: 월드 일시정지.
pub const WORLD_PAUSE_ACTION: &str = "world_pause";
/// 감사 기록의 조작 이름: 월드 재개.
pub const WORLD_RESUME_ACTION: &str = "world_resume";
/// 감사 기록의 조작 이름: 세계 사건 취소.
pub const EVENT_CANCEL_ACTION: &str = "event_cancel";

/// 한 번에 돌려주는 줄 수의 상한 (감사·로그 공통).
pub const PAGE_MAX: u32 = 200;

/// 감사 기록 조회 조건. 비어 있는 조건은 걸지 않는다.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuditQuery {
    /// 이 ID 보다 오래된 줄만 (이전 쪽의 마지막 ID).
    pub before_id: Option<u64>,
    /// 줄 수 (0 이면 빈 목록).
    pub limit: u32,
    /// 조작 이름이 같은 줄만.
    pub action: Option<String>,
    /// 이 캐릭터가 대상(`subject`)이거나 `detail.character_id` 인 줄만.
    pub character_id: Option<u64>,
    /// `at_ms` 가 이 값 이상.
    pub from_ms: Option<u64>,
    /// `at_ms` 가 이 값 미만.
    pub to_ms: Option<u64>,
}

/// 이벤트 로그의 위치: 정렬 키 `(기록 시각, 캐릭터, 순번)`. 다음 쪽은 이 키보다 앞의 것이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogCursor {
    /// 저장 시각 (Unix 마이크로초).
    pub at_us: u64,
    pub character_id: u64,
    pub seq: u64,
}

/// 이벤트 로그 조회 조건. 비어 있는 조건은 걸지 않는다.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogQuery {
    pub before: Option<LogCursor>,
    pub limit: u32,
    pub character_id: Option<u64>,
    /// 이벤트 `kind` (snake_case) 가 같은 것만.
    pub kind: Option<String>,
    /// 저장 시각이 이 값(Unix 밀리초) 이상.
    pub from_ms: Option<u64>,
    /// 저장 시각이 이 값(Unix 밀리초) 미만.
    pub to_ms: Option<u64>,
}

/// 이벤트 로그 한 줄: 어느 캐릭터의 기록에 언제 저장됐는가.
#[derive(Debug, Clone, PartialEq)]
pub struct LogEntry {
    pub character_id: u64,
    /// 저장 시각 (Unix 마이크로초).
    pub at_us: u64,
    pub event: WorldEvent,
}

impl LogEntry {
    /// 이 줄의 위치 (다음 쪽의 `before`).
    pub fn cursor(&self) -> LogCursor {
        LogCursor {
            at_us: self.at_us,
            character_id: self.character_id,
            seq: self.event.seq.0,
        }
    }
}

/// 월드 일시정지 상태 (영속). 행이 없으면 한 번도 멈춘 적이 없다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PauseState {
    pub paused: bool,
    /// 마지막으로 바뀐 서버 시각 (Unix 밀리초).
    pub changed_at_ms: u64,
}
