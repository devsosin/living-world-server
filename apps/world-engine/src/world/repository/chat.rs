//! 채팅 장부와 전달 채널 (D-192·D-193 A): 월드 공유 `ChatBook`(채널별 최근 글, 속도 제한, 차단, 음소거)과
//! 캐릭터마다 하나인 `ChatBus`(그 캐릭터의 WebSocket 으로 가는 비버전 메시지). 저장하지 않는다:
//! 글은 24시간·채널당 200건만 메모리에 두고, 차단·음소거는 저장소(`ChatStore`)가 정본이라 시작 때 읽어 온다.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use living_world_domain::ids::AccountId;
use living_world_protocol::{
    CHAT_HISTORY_LEN, CHAT_RATE_LIMIT, CHAT_RATE_WINDOW_MS, CHAT_RETENTION_MS, ChatChannel,
    ChatMessage, ChatPush,
};
use living_world_storage::{ChatBlock, ChatMute};
use tokio::sync::broadcast;

use crate::world::constants::CHAT_CHANNEL_CAPACITY;

/// 글이 쌓이는 방. 지역은 지역 ID, 파티는 파티 번호가 가른다.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChatRoom {
    WorldNews,
    Region(String),
    Party(u64),
}

impl ChatRoom {
    /// 이 방의 채널.
    pub fn channel(&self) -> ChatChannel {
        match self {
            ChatRoom::WorldNews => ChatChannel::WorldNews,
            ChatRoom::Region(_) => ChatChannel::Region,
            ChatRoom::Party(_) => ChatChannel::Party,
        }
    }
}

/// 월드 공유 채팅 장부.
#[derive(Debug, Default)]
pub struct ChatBook {
    last_id: u64,
    rooms: BTreeMap<ChatRoom, VecDeque<ChatMessage>>,
    /// (보낸 캐릭터, 채널) 별 최근 전송 시각: 속도 제한 창.
    sends: BTreeMap<(u64, ChatChannel), VecDeque<u64>>,
    blocks: BTreeMap<AccountId, BTreeSet<u64>>,
    mutes: BTreeMap<u64, ChatMute>,
}

impl ChatBook {
    /// 저장소의 차단·음소거로 채운다 (시작 때 한 번).
    pub fn restore(&mut self, blocks: Vec<ChatBlock>, mutes: Vec<ChatMute>) {
        self.blocks.clear();
        for block in blocks {
            self.blocks
                .entry(block.account)
                .or_default()
                .insert(block.blocked);
        }
        self.mutes = mutes
            .into_iter()
            .map(|mute| (mute.character_id, mute))
            .collect();
    }

    /// 새 글 번호. 시각에서 시작해 오르므로 재시작 뒤에도 겹치지 않고, 밀리초에 여러 건이 와도 겹치지 않는다.
    pub fn next_id(&mut self, now_ms: u64) -> u64 {
        self.last_id = (self.last_id + 1).max(now_ms);
        self.last_id
    }

    /// 보낸 사람(`sender`)이 이 채널에 지금 보낼 수 있는가. 보낼 수 있으면 이번 전송을 세고 `Ok`,
    /// 창이 찼으면 다시 보낼 수 있을 때까지의 밀리초를 `Err` 로 돌려준다 (세지 않는다).
    pub fn take_slot(&mut self, sender: u64, channel: ChatChannel, now_ms: u64) -> Result<(), u64> {
        let window = self.sends.entry((sender, channel)).or_default();
        while window
            .front()
            .is_some_and(|&at| at + CHAT_RATE_WINDOW_MS <= now_ms)
        {
            window.pop_front();
        }
        if window.len() >= CHAT_RATE_LIMIT {
            let oldest = window.front().copied().unwrap_or(now_ms);
            return Err((oldest + CHAT_RATE_WINDOW_MS).saturating_sub(now_ms));
        }
        window.push_back(now_ms);
        Ok(())
    }

    /// 글을 방에 남긴다. 24시간이 지났거나 200건을 넘긴 글은 버린다.
    pub fn record(&mut self, room: ChatRoom, message: ChatMessage) {
        let now = message.sent_at_ms;
        let log = self.rooms.entry(room).or_default();
        log.push_back(message);
        while log.len() > CHAT_HISTORY_LEN
            || log
                .front()
                .is_some_and(|old| old.sent_at_ms + CHAT_RETENTION_MS <= now)
        {
            log.pop_front();
        }
    }

    /// 방의 글 (오래된 것부터, 24시간 안). 받는 쪽이 차단한 사람(`blocked`)의 글은 거른다.
    pub fn read<'a>(
        &'a self,
        room: &ChatRoom,
        now_ms: u64,
        blocked: Option<&'a BTreeSet<u64>>,
    ) -> impl DoubleEndedIterator<Item = &'a ChatMessage> + 'a {
        self.rooms
            .get(room)
            .into_iter()
            .flatten()
            .filter(move |message| message.sent_at_ms + CHAT_RETENTION_MS > now_ms)
            .filter(move |message| !is_blocked(blocked, message))
    }

    /// 방에서 번호로 글 하나 (신고용: 24시간 안의 것만).
    pub fn find(&self, room: &ChatRoom, id: u64, now_ms: u64) -> Option<&ChatMessage> {
        self.rooms
            .get(room)?
            .iter()
            .find(|message| message.id == id && message.sent_at_ms + CHAT_RETENTION_MS > now_ms)
    }

    /// 계정이 차단한 캐릭터들.
    pub fn blocked_by(&self, account: &AccountId) -> Option<&BTreeSet<u64>> {
        self.blocks.get(account)
    }

    /// 차단을 더한다 (이미 있어도 같은 결과).
    pub fn block(&mut self, account: AccountId, blocked: u64) {
        self.blocks.entry(account).or_default().insert(blocked);
    }

    /// 차단을 푼다.
    pub fn unblock(&mut self, account: &AccountId, blocked: u64) {
        if let Some(set) = self.blocks.get_mut(account) {
            set.remove(&blocked);
            if set.is_empty() {
                self.blocks.remove(account);
            }
        }
    }

    /// 지금 걸려 있는 음소거·정지 (기간이 지났으면 없다).
    pub fn active_mute(&self, character: u64, now_ms: u64) -> Option<&ChatMute> {
        self.mutes
            .get(&character)
            .filter(|mute| mute.until_ms.is_none_or(|until| until > now_ms))
    }

    pub fn set_mute(&mut self, mute: ChatMute) {
        self.mutes.insert(mute.character_id, mute);
    }

    pub fn clear_mute(&mut self, character: u64) {
        self.mutes.remove(&character);
    }
}

/// 받는 쪽의 차단 목록에 보낸 사람이 있는가 (서버가 만든 글은 보낸 사람이 없어 거르지 않는다).
pub fn is_blocked(blocked: Option<&BTreeSet<u64>>, message: &ChatMessage) -> bool {
    blocked
        .zip(message.sender.as_ref())
        .is_some_and(|(set, sender)| set.contains(&sender.character_id))
}

/// 캐릭터 한 명의 채팅 전달 채널: 이 캐릭터의 WebSocket 연결이 구독한다 (`seq`·재전송 없음).
#[derive(Debug)]
pub struct ChatBus {
    channel: broadcast::Sender<ChatPush>,
}

impl ChatBus {
    pub fn new() -> ChatBus {
        ChatBus {
            channel: broadcast::channel(CHAT_CHANNEL_CAPACITY).0,
        }
    }

    /// 글을 구독자에게 보낸다 (구독자가 없으면 보낼 곳이 없을 뿐이다: 기록은 `GET` 으로 읽는다).
    pub fn publish(&self, message: ChatMessage) {
        let _ = self.channel.send(ChatPush::ChatMessage(message));
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ChatPush> {
        self.channel.subscribe()
    }
}

impl Default for ChatBus {
    fn default() -> ChatBus {
        ChatBus::new()
    }
}

#[cfg(test)]
mod tests {
    use living_world_protocol::ChatSender;
    use living_world_storage::MuteKind;

    use super::*;

    fn message(id: u64, from: Option<u64>, at: u64) -> ChatMessage {
        ChatMessage {
            id,
            channel: ChatChannel::Region,
            sender: from.map(|character_id| ChatSender {
                character_id,
                name: format!("c{character_id}"),
            }),
            text: format!("m{id}"),
            sent_at_ms: at,
        }
    }

    #[test]
    fn the_sixth_message_in_ten_seconds_waits_for_the_oldest_to_age_out() {
        let mut book = ChatBook::default();
        for second in 0..5 {
            assert!(
                book.take_slot(1, ChatChannel::Region, second * 1_000)
                    .is_ok()
            );
        }
        assert_eq!(book.take_slot(1, ChatChannel::Region, 5_000), Err(5_000));
        // 다른 채널·다른 사람은 따로 센다.
        assert!(book.take_slot(1, ChatChannel::Party, 5_000).is_ok());
        assert!(book.take_slot(2, ChatChannel::Region, 5_000).is_ok());
        // 가장 오래된 전송이 창 밖으로 나가면 다시 보낼 수 있다. 거절된 시도는 세지 않았다.
        assert!(book.take_slot(1, ChatChannel::Region, 10_000).is_ok());
        assert_eq!(book.take_slot(1, ChatChannel::Region, 10_000), Err(1_000));
    }

    #[test]
    fn history_keeps_the_last_200_within_24_hours() {
        let mut book = ChatBook::default();
        let room = ChatRoom::Region("r".into());
        for id in 0..250 {
            book.record(room.clone(), message(id, Some(1), 1_000 + id));
        }
        let kept: Vec<u64> = book.read(&room, 2_000, None).map(|m| m.id).collect();
        assert_eq!(kept.len(), CHAT_HISTORY_LEN);
        assert_eq!(kept.first(), Some(&50));
        // 24시간이 지나면 읽히지 않고, 다음 글이 오면 버려진다.
        let later = 1_000 + CHAT_RETENTION_MS + 500;
        assert_eq!(book.read(&room, later, None).count(), 0);
        book.record(room.clone(), message(999, Some(1), later));
        assert_eq!(book.read(&room, later, None).count(), 1);
    }

    #[test]
    fn a_blocked_sender_is_filtered_for_the_receiver_only() {
        let mut book = ChatBook::default();
        let room = ChatRoom::Region("r".into());
        book.record(room.clone(), message(1, Some(7), 10));
        book.record(room.clone(), message(2, Some(8), 11));
        book.record(room.clone(), message(3, None, 12));
        let me = AccountId("me".into());
        book.block(me.clone(), 7);
        let mine: Vec<u64> = book
            .read(&room, 20, book.blocked_by(&me))
            .map(|m| m.id)
            .collect();
        assert_eq!(mine, [2, 3]);
        assert_eq!(book.read(&room, 20, None).count(), 3);
        book.unblock(&me, 7);
        assert!(book.blocked_by(&me).is_none());
    }

    #[test]
    fn ids_never_repeat_even_within_one_millisecond() {
        let mut book = ChatBook::default();
        let first = book.next_id(5_000);
        assert_eq!(book.next_id(5_000), first + 1);
        assert!(book.next_id(9_000) >= 9_000);
    }

    #[test]
    fn a_mute_ends_at_its_deadline_and_a_timeless_one_does_not() {
        let mut book = ChatBook::default();
        book.set_mute(ChatMute {
            character_id: 1,
            kind: MuteKind::Mute,
            reason: String::new(),
            since_ms: 0,
            until_ms: Some(100),
        });
        book.set_mute(ChatMute {
            character_id: 2,
            kind: MuteKind::Suspend,
            reason: String::new(),
            since_ms: 0,
            until_ms: None,
        });
        assert!(book.active_mute(1, 99).is_some());
        assert!(book.active_mute(1, 100).is_none());
        assert!(book.active_mute(2, u64::MAX).is_some());
        book.clear_mute(2);
        assert!(book.active_mute(2, 0).is_none());
    }
}
