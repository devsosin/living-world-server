//! 채팅 차단·신고·음소거 레코드 (D-192·D-193 A). 채널 이름은 문자열로 받는다: 저장소는 채팅 규칙을 모른다.

use living_world_domain::ids::AccountId;

/// 감사 기록의 조작 이름: 채팅 음소거·정지 설정.
pub const CHAT_MUTE_ACTION: &str = "chat_mute";
/// 감사 기록의 조작 이름: 채팅 음소거·정지 해제.
pub const CHAT_UNMUTE_ACTION: &str = "chat_unmute";

/// 계정이 차단한 캐릭터 (받는 쪽 기준).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatBlock {
    pub account: AccountId,
    pub blocked: u64,
}

/// 새 신고. 글은 신고한 순간의 사본(`message_*`)을 남긴다: 기록이 밀려 사라져도 운영자가 볼 수 있다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewChatReport {
    /// 소유 없는 캐릭터(계정 도입 전)가 신고하면 `None`.
    pub reporter_account: Option<AccountId>,
    pub reporter_character: u64,
    pub target_character: u64,
    pub channel: String,
    pub message_id: u64,
    pub message_text: String,
    pub message_at_ms: u64,
    pub reason: String,
}

/// 저장된 신고 한 건.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatReport {
    pub id: u64,
    pub at_ms: u64,
    pub report: NewChatReport,
}

/// 채팅을 막는 종류. 둘 다 글을 쓸 수 없게 하고, 운영자가 기록을 구분하려고 나눈다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuteKind {
    /// 기간을 둔 음소거 (기간이 없으면 해제할 때까지).
    Mute,
    /// 채팅 정지.
    Suspend,
}

impl MuteKind {
    pub fn as_str(self) -> &'static str {
        match self {
            MuteKind::Mute => "mute",
            MuteKind::Suspend => "suspend",
        }
    }

    pub fn parse(text: &str) -> Option<MuteKind> {
        match text {
            "mute" => Some(MuteKind::Mute),
            "suspend" => Some(MuteKind::Suspend),
            _ => None,
        }
    }
}

/// 캐릭터에게 걸린 음소거·정지 (한 캐릭터에 하나, 다시 걸면 바뀐다).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMute {
    pub character_id: u64,
    pub kind: MuteKind,
    pub reason: String,
    pub since_ms: u64,
    /// 풀리는 시각 (Unix 밀리초). 없으면 해제할 때까지.
    pub until_ms: Option<u64>,
}
