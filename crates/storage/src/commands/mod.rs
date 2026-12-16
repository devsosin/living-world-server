//! 내부 명령 큐의 레코드와 상수 (D-105 A). 포트는 `CommandQueue`, 구현은 메모리·PostgreSQL.

use serde_json::Value;

/// 한 명령을 집어 가는 최대 횟수. 넘으면 `failed`(`attempts_exhausted`)로 끝낸다.
pub const MAX_ATTEMPTS: u32 = 5;

/// 큐에 넣을 명령.
#[derive(Debug, Clone, PartialEq)]
pub struct NewCommand {
    pub world_id: String,
    /// `protocol::Command` 의 `kind`.
    pub kind: String,
    pub payload: Value,
    /// 같은 월드에서 같은 키는 한 번만 들어간다.
    pub idempotency_key: String,
}

/// `submit` 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Submitted {
    /// 새로 큐에 들어갔다.
    Queued(u64),
    /// 같은 멱등 키가 이미 있어 아무것도 넣지 않았다.
    Duplicate(u64),
}

/// 집어 간 명령.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaimedCommand {
    pub id: u64,
    pub kind: String,
    pub payload: Value,
    pub idempotency_key: String,
    /// 이번을 포함해 집어 간 횟수.
    pub attempts: u32,
}

/// 명령의 상태 (조회·시험용).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandState {
    Queued,
    Leased,
    Done,
    Failed,
}

impl CommandState {
    /// 열 값.
    pub fn as_str(self) -> &'static str {
        match self {
            CommandState::Queued => "queued",
            CommandState::Leased => "leased",
            CommandState::Done => "done",
            CommandState::Failed => "failed",
        }
    }

    /// 열 값에서.
    pub fn parse(value: &str) -> Option<CommandState> {
        match value {
            "queued" => Some(CommandState::Queued),
            "leased" => Some(CommandState::Leased),
            "done" => Some(CommandState::Done),
            "failed" => Some(CommandState::Failed),
            _ => None,
        }
    }
}
