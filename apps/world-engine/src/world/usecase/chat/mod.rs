//! 채팅 (D-192·D-193 A): 보내기·기록·차단·신고 대상 찾기와 전달. 전달은 이벤트와 같은 WebSocket 으로 가고(캐릭터마다 `chat_feed`),
//! 받는 사람마다 서버에서 거른다: 지역은 같은 지역의 캐릭터, 파티는 같은 파티원, 받는 쪽이 차단한 사람의 글은 가지 않는다.
//! 이용자 글은 확정 이벤트도 AI 입력도 아니다: 이벤트 기록(`emit`)·`state_version`·AI 맥락 어디에도 닿지 않고 이 장부와 전달 채널에만 있다.

use std::collections::BTreeSet;
use std::time::{SystemTime, UNIX_EPOCH};

use living_world_domain::EntityId;
use living_world_domain::ids::AccountId;
use living_world_domain::time::GameTime;
use living_world_protocol::{
    CHAT_MAX_CHARS, CHAT_REASON_MAX_CHARS, ChatChannel, ChatHistory, ChatHistoryQuery, ChatMessage,
    ChatSendRequest, ChatSender, ChatSent, ErrorCode, ReportRequest,
};
use living_world_storage::{ChatMute, MuteKind, NewChatReport};

use super::control;
use super::nearby::character_point;
use crate::clock::ClockReading;
use crate::world::errors::WorldError;
use crate::world::repository::{ChatRoom, is_blocked};
use crate::world::types::WorldState;

/// 기록 조회의 기본·최대 글 수.
const HISTORY_DEFAULT: usize = 50;
const HISTORY_MAX: usize = 200;

/// 글을 보낸다: 검증(채널·길이·음소거·속도) → 기록 → 받는 사람마다 걸러 전달. 보낸 사람에게는 응답으로 돌려준다.
pub(in crate::world) fn send(
    state: &mut WorldState,
    now: ClockReading,
    request: ChatSendRequest,
) -> Result<ChatSent, WorldError> {
    control::ensure_running(state)?;
    let me = state.roster.active();
    let at = now.server_time_ms;
    let reject = |state: &WorldState, code, message: &str| {
        WorldError::rejected(code, message, state.state_version)
    };
    if !request.channel.writable() {
        return Err(reject(
            state,
            ErrorCode::ChatInvalid,
            "이 채널에는 글을 쓸 수 없다",
        ));
    }
    let text = request.text.trim();
    if text.is_empty() || text.chars().any(char::is_control) {
        return Err(reject(
            state,
            ErrorCode::ChatInvalid,
            "빈 글이거나 쓸 수 없는 문자가 들어 있다",
        ));
    }
    if text.chars().count() > CHAT_MAX_CHARS {
        return Err(reject(
            state,
            ErrorCode::ChatInvalid,
            &format!("글은 {CHAT_MAX_CHARS}자까지다"),
        ));
    }
    if let Some(mute) = state.chat.active_mute(me, at) {
        return Err(reject(state, ErrorCode::ChatMuted, &muted_text(mute, at)));
    }
    let Some(room) = room_of(state, now.game_time, request.channel) else {
        return Err(reject(
            state,
            ErrorCode::ChatInvalid,
            "이 채널을 쓸 수 있는 곳에 있지 않다",
        ));
    };
    if let Err(wait_ms) = state.chat.take_slot(me, request.channel, at) {
        return Err(reject(
            state,
            ErrorCode::ChatRateLimited,
            &format!(
                "너무 빠르다. {}초 뒤에 다시 보낼 수 있다",
                wait_ms.div_ceil(1_000)
            ),
        ));
    }
    let message = ChatMessage {
        id: state.chat.next_id(at),
        channel: request.channel,
        sender: Some(ChatSender {
            character_id: me,
            name: state.character_name(me).unwrap_or_default().to_owned(),
        }),
        text: text.to_owned(),
        sent_at_ms: at,
    };
    state.chat.record(room.clone(), message.clone());
    deliver(state, now.game_time, &room, &message);
    Ok(ChatSent { message })
}

/// 세계 소식 한 줄: 서버가 만든 읽기 전용 글. 모든 캐릭터에게 간다.
pub(in crate::world) fn world_news(state: &mut WorldState, text: &str) {
    let at = unix_ms();
    let message = ChatMessage {
        id: state.chat.next_id(at),
        channel: ChatChannel::WorldNews,
        sender: None,
        text: text.to_owned(),
        sent_at_ms: at,
    };
    state.chat.record(ChatRoom::WorldNews, message.clone());
    let ids: Vec<u64> = state.roster.ids().collect();
    for id in ids {
        if let Some(personal) = state.personal_of(id) {
            personal.chat_feed.publish(message.clone());
        }
    }
}

/// 시스템 안내: 한 캐릭터에게만 가고 기록은 남기지 않는다 (접속 중이 아니면 사라진다).
pub(in crate::world) fn system_notice(state: &mut WorldState, character: u64, text: &str) {
    let message = ChatMessage {
        id: state.chat.next_id(unix_ms()),
        channel: ChatChannel::System,
        sender: None,
        text: text.to_owned(),
        sent_at_ms: unix_ms(),
    };
    if let Some(personal) = state.personal_of(character) {
        personal.chat_feed.publish(message);
    }
}

/// 내 채널의 최근 글 (오래된 것부터). 내가 차단한 사람의 글은 빠진다. 시스템 채널은 기록이 없다.
pub(in crate::world) fn history(
    state: &WorldState,
    now: ClockReading,
    query: &ChatHistoryQuery,
) -> ChatHistory {
    let limit = query
        .limit
        .map_or(HISTORY_DEFAULT, |limit| limit as usize)
        .clamp(1, HISTORY_MAX);
    let messages = room_of(state, now.game_time, query.channel)
        .map(|room| {
            let blocked = blocked_set(state);
            let mut recent: Vec<ChatMessage> = state
                .chat
                .read(&room, now.server_time_ms, blocked)
                .rev()
                .take(limit)
                .cloned()
                .collect();
            recent.reverse();
            recent
        })
        .unwrap_or_default();
    ChatHistory {
        channel: query.channel,
        messages,
    }
}

/// 신고 기록으로 옮길 내용: 내가 받을 수 있는 방의 글이고 이용자가 쓴 남의 글이어야 한다.
pub(in crate::world) fn report_of(
    state: &WorldState,
    now: ClockReading,
    request: &ReportRequest,
) -> Result<NewChatReport, WorldError> {
    let me = state.roster.active();
    let invalid =
        |message: &str| WorldError::rejected(ErrorCode::ChatInvalid, message, state.state_version);
    let reason = request.reason.trim();
    if reason.is_empty() || reason.chars().count() > CHAT_REASON_MAX_CHARS {
        return Err(invalid("신고 사유는 1~200자로 적어야 한다"));
    }
    let found = room_of(state, now.game_time, request.channel).and_then(|room| {
        state
            .chat
            .find(&room, request.message_id, now.server_time_ms)
    });
    let Some(message) = found else {
        return Err(WorldError::rejected(
            ErrorCode::TargetNotFound,
            "신고할 글을 찾을 수 없다",
            state.state_version,
        ));
    };
    let Some(sender) = message.sender.as_ref().filter(|s| s.character_id != me) else {
        return Err(invalid("이 글은 신고할 수 없다"));
    };
    Ok(NewChatReport {
        reporter_account: state.roster.owner_of(me).cloned(),
        reporter_character: me,
        target_character: sender.character_id,
        channel: request.channel.as_str().to_owned(),
        message_id: message.id,
        message_text: message.text.clone(),
        message_at_ms: message.sent_at_ms,
        reason: reason.to_owned(),
    })
}

/// 차단할 수 있는 요청인가: 내 계정이 있고 대상이 월드의 다른 캐릭터여야 한다. 내 계정을 돌려준다.
pub(in crate::world) fn blocker(
    state: &WorldState,
    target: Option<u64>,
) -> Result<AccountId, WorldError> {
    let me = state.roster.active();
    let rejected = |code, message: &str| WorldError::rejected(code, message, state.state_version);
    let Some(account) = state.roster.owner_of(me).cloned() else {
        return Err(rejected(
            ErrorCode::Forbidden,
            "차단 목록은 계정마다 둔다. 계정이 없는 캐릭터는 쓸 수 없다",
        ));
    };
    match target {
        Some(id) if id == me => Err(rejected(ErrorCode::ChatInvalid, "나를 차단할 수 없다")),
        Some(id) if !state.roster.contains(id) => {
            Err(rejected(ErrorCode::TargetNotFound, "그 캐릭터가 없다"))
        }
        _ => Ok(account),
    }
}

/// 내가 차단한 캐릭터들 (번호 순).
pub(in crate::world) fn blocked_list(state: &WorldState) -> Vec<u64> {
    blocked_set(state)
        .map(|set| set.iter().copied().collect())
        .unwrap_or_default()
}

/// 운영자의 음소거·정지를 월드에 반영하고 당사자에게 시스템 안내를 보낸다.
pub(crate) fn apply_mute(state: &mut WorldState, mute: ChatMute, now_ms: u64) {
    let notice = muted_text(&mute, now_ms);
    let character = mute.character_id;
    state.chat.set_mute(mute);
    system_notice(state, character, &notice);
}

/// 운영자가 음소거·정지를 풀었다.
pub(crate) fn lift_mute(state: &mut WorldState, character: u64, removed: bool) {
    state.chat.clear_mute(character);
    if removed {
        system_notice(state, character, "채팅 제한이 풀렸다.");
    }
}

/// 활성 캐릭터가 채널을 쓰는 방. 지역은 지금 있는 지역, 파티는 속한 파티다. 쓸 수 없는 곳이면 `None`.
fn room_of(state: &WorldState, at: GameTime, channel: ChatChannel) -> Option<ChatRoom> {
    match channel {
        ChatChannel::WorldNews => Some(ChatRoom::WorldNews),
        ChatChannel::Region => region_of(state, at).map(ChatRoom::Region),
        ChatChannel::Party => state
            .parties
            .party_of(EntityId(state.roster.active()))
            .map(|party| ChatRoom::Party(party.id.0)),
        ChatChannel::System => None,
    }
}

/// 활성 캐릭터가 지금 있는 지역의 번호 (위치를 모르거나 지역 밖이면 `None`).
fn region_of(state: &WorldState, at: GameTime) -> Option<String> {
    let point = character_point(state, at)?;
    state.map.region_at(point).map(|region| region.id.0.clone())
}

/// 활성 캐릭터(받는 사람)의 차단 목록.
fn blocked_set(state: &WorldState) -> Option<&BTreeSet<u64>> {
    state
        .roster
        .owner_of(state.roster.active())
        .and_then(|account| state.chat.blocked_by(account))
}

/// 글을 방의 받는 사람들에게 보낸다 (보낸 사람은 응답으로 받는다).
fn deliver(state: &mut WorldState, at: GameTime, room: &ChatRoom, message: &ChatMessage) {
    let sender = message.sender.as_ref().map(|sender| sender.character_id);
    let ids: Vec<u64> = state
        .roster
        .ids()
        .filter(|&id| Some(id) != sender)
        .collect();
    for id in ids {
        let Some(in_room) = state.with_character(id, |state| {
            room_of(state, at, room.channel()).is_some_and(|mine| mine == *room)
        }) else {
            continue;
        };
        let blocked = state
            .roster
            .owner_of(id)
            .and_then(|account| state.chat.blocked_by(account));
        if in_room
            && !is_blocked(blocked, message)
            && let Some(personal) = state.personal_of(id)
        {
            personal.chat_feed.publish(message.clone());
        }
    }
}

/// 음소거·정지 안내 문장 (풀리는 시각이 있으면 남은 시간을 알린다).
fn muted_text(mute: &ChatMute, now_ms: u64) -> String {
    let what = match mute.kind {
        MuteKind::Mute => "음소거",
        MuteKind::Suspend => "채팅 정지",
    };
    match mute.until_ms {
        Some(until) => format!(
            "운영자가 {what}했다 (약 {}분 남음). 사유: {}",
            until.saturating_sub(now_ms).div_ceil(60_000),
            mute.reason
        ),
        None => format!("운영자가 {what}했다 (해제될 때까지). 사유: {}", mute.reason),
    }
}

/// 서버 안쪽에서 글 시각이 필요할 때(시계를 받지 못하는 길) 쓰는 실제 시각. 시계 주입을 받는 길은 `ClockReading` 을 쓴다.
fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

#[cfg(test)]
mod tests;
