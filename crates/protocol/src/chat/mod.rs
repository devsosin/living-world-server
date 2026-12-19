//! 채팅 계약 (D-192·D-193 A, design/12 "채팅"): 채널·글·보내기·기록·차단·신고.
//! 실시간 전달은 같은 WebSocket 의 비버전 메시지 `chat_message` 다 (`ChatPush`): `seq`·`state_version` 이 없고 재전송 대상이 아니다.
//! 놓친 글은 `GET /worlds/{id}/chat` 으로 채운다. 이용자 글은 AI 맥락(프롬프트)에 들어가지 않는다.

use serde::{Deserialize, Serialize};

/// 글 길이 상한 (문자 수).
pub const CHAT_MAX_CHARS: usize = 200;
/// 채널마다 `CHAT_RATE_WINDOW_MS` 안에 보낼 수 있는 글 수.
pub const CHAT_RATE_LIMIT: usize = 5;
/// 속도 제한 창 (실시간 밀리초).
pub const CHAT_RATE_WINDOW_MS: u64 = 10_000;
/// 채널당 보관하는 최근 글 수.
pub const CHAT_HISTORY_LEN: usize = 200;
/// 글을 보관하는 시간 (실시간 밀리초, 24시간).
pub const CHAT_RETENTION_MS: u64 = 24 * 60 * 60 * 1000;
/// 신고 사유 길이 상한 (문자 수).
pub const CHAT_REASON_MAX_CHARS: usize = 200;

/// 채팅 채널. `world_news`·`system` 은 서버만 쓴다 (이용자는 보낼 수 없다).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatChannel {
    /// 세계 소식: 서버가 만든 읽기 전용. 모든 접속자에게 간다.
    WorldNews,
    /// 지역: 같은 지역에 있는 접속자.
    Region,
    /// 파티: 같은 파티의 접속자.
    Party,
    /// 시스템: 개인에게만 가는 서버 안내.
    System,
}

impl ChatChannel {
    /// 신고·감사 기록에 남기는 이름 (JSON 값과 같다).
    pub fn as_str(self) -> &'static str {
        match self {
            ChatChannel::WorldNews => "world_news",
            ChatChannel::Region => "region",
            ChatChannel::Party => "party",
            ChatChannel::System => "system",
        }
    }

    /// 이용자가 글을 쓸 수 있는 채널인가.
    pub fn writable(self) -> bool {
        matches!(self, ChatChannel::Region | ChatChannel::Party)
    }
}

/// 이용자가 쓴 글의 보낸 사람. 서버가 만든 글에는 없다 (NPC·AI 서술과 이용자 글을 가르는 표식이다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatSender {
    pub character_id: u64,
    pub name: String,
}

/// 채팅 글 하나. `id` 는 월드 안에서 오르는 번호이고(신고가 가리킨다), 시각은 실시간 Unix 밀리초다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: u64,
    pub channel: ChatChannel,
    /// 이용자 글이면 보낸 사람, 서버가 만든 글(세계 소식·시스템)이면 `None`.
    pub sender: Option<ChatSender>,
    pub text: String,
    pub sent_at_ms: u64,
}

/// WebSocket 메시지 `{"kind": "chat_message", "payload": {...}}`. 월드 이벤트가 아니다 (`NearbyMessage` 와 같은 부류).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum ChatPush {
    ChatMessage(ChatMessage),
}

/// `POST /worlds/{id}/chat` 본문.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatSendRequest {
    pub channel: ChatChannel,
    pub text: String,
}

/// 보낸 글 (내 화면에는 응답으로도 온다: 차단한 사람이 있어도 내 글은 보인다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatSent {
    pub message: ChatMessage,
}

/// `GET /worlds/{id}/chat` 쿼리.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatHistoryQuery {
    pub channel: ChatChannel,
    /// 최대 글 수 (1~200, 기본 50).
    #[serde(default)]
    pub limit: Option<u32>,
}

/// 채널의 최근 글 (오래된 것부터). 내가 차단한 사람의 글은 빠져 있다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatHistory {
    pub channel: ChatChannel,
    pub messages: Vec<ChatMessage>,
}

/// `POST /worlds/{id}/blocks` 본문.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockRequest {
    pub character_id: u64,
}

/// 내 차단 목록 (`GET /worlds/{id}/blocks`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockList {
    pub blocked: Vec<u64>,
}

/// `POST /worlds/{id}/reports` 본문: 내가 받은 글 하나를 신고한다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportRequest {
    pub channel: ChatChannel,
    pub message_id: u64,
    pub reason: String,
}

/// 접수된 신고 (같은 글을 되풀이해 신고하면 같은 번호).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportAccepted {
    pub report_id: u64,
}

#[cfg(test)]
mod tests;
