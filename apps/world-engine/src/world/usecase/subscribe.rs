//! 이벤트 구독 시작: 놓친 이벤트 재전송 또는 스냅샷, 그리고 이어지는 실시간 수신기.

use std::sync::Arc;

use living_world_protocol::{
    BattleMessage, ChatPush, EventSeq, NearbyMessage, Snapshot, WorldEvent,
};
use tokio::sync::broadcast;

use super::nearby;
use super::settle::settle_due;
use super::snapshot::{CatalogDelivery, build};
use crate::clock::Clock;
use crate::world::errors::WorldError;
use crate::world::roster::Seat;

/// 구독자가 가장 먼저 받는 것.
#[derive(Debug)]
pub enum Start {
    /// `resume_from` 이후 이벤트 (빈 목록일 수 있다). 순번이 이어진다.
    Replay(Vec<WorldEvent>),
    /// 처음 연결했거나 간격이 너무 커서 이벤트 대신 주는 현재 상태.
    Snapshot(Box<Snapshot>),
}

/// 시작 묶음과, 그 직후부터 끊김 없이 이어지는 수신기들.
#[derive(Debug)]
pub struct Subscription {
    pub start: Start,
    /// 이 구독이 따르는 캐릭터 (전투 프레임은 이 캐릭터의 전투만 받는다).
    pub character: u64,
    pub live: broadcast::Receiver<WorldEvent>,
    pub battle: broadcast::Receiver<BattleMessage>,
    /// 주변 갱신 (비버전, 재전송 없음).
    pub nearby: broadcast::Receiver<NearbyMessage>,
    /// 채팅 글 (비버전, 재전송 없음: 놓친 글은 `GET …/chat` 이 메운다).
    pub chat: broadcast::Receiver<ChatPush>,
    /// 이벤트 재전송으로 시작할 때 함께 주는 현재 주변 목록 (스냅샷으로 시작하면 스냅샷에 들어 있다).
    pub nearby_now: Option<NearbyMessage>,
}

/// 액터 안에서 한 번에 `start` 를 만들고 구독한다. 같은 작업 안이라 시작 묶음의 마지막 `seq` 다음
/// 이벤트가 정확히 `live` 의 첫 이벤트다 (중복도 누락도 없다).
pub async fn subscribe(
    seat: impl Into<Seat>,
    clock: Arc<dyn Clock>,
    resume_from: Option<EventSeq>,
    delivery: CatalogDelivery,
) -> Result<Subscription, WorldError> {
    let seat: Seat = seat.into();
    let battle = seat.store().subscribe_battle();
    seat.run(move |state| {
        let now = clock.now();
        settle_due(state, now.game_time);
        let replay = resume_from.and_then(|seq| state.events.replay_after(seq));
        let replayed = replay.is_some();
        let start = match replay {
            Some(events) => Start::Replay(events),
            None => Start::Snapshot(Box::new(build(state, now, delivery))),
        };
        let nearby_now = replayed
            .then(|| nearby::view(state, now.game_time))
            .flatten()
            .map(NearbyMessage::NearbyUpdated);
        Subscription {
            start,
            character: state.roster.active(),
            live: state.events.subscribe(),
            battle,
            nearby: state.nearby.subscribe(),
            chat: state.chat_feed.subscribe(),
            nearby_now,
        }
    })
    .await
}
