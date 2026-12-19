//! 연결 하나의 수명: 첫 메시지(resume) → 구독 시작 → 이벤트 팬아웃·하트비트 → 종료.

use std::future::pending;
use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket};
use futures_util::StreamExt;
use futures_util::stream::SplitStream;
use living_world_protocol::{
    BattleMessage, ChatPush, EventSeq, NearbyMessage, SessionMessage, WorldEvent,
};
use tokio::sync::{broadcast, watch};
use tokio::time::{Instant, interval, timeout};

use super::constants::{
    CLOSE_GOING_AWAY, CLOSE_POLICY, CLOSE_REPLACED, PING_INTERVAL, PONG_TIMEOUT, RESUME_WAIT,
};
use super::frame::{
    ClientMessage, encode_battle, encode_chat, encode_event, encode_nearby, encode_session,
    encode_snapshot,
};
use super::outbound::{Outbound, Queued};
use crate::battle::{self, BattleRegistry};
use crate::clock::Clock;
use crate::world::{self, CatalogDelivery, Lease, Player, Seat, Start, WorldStore};

/// 연결이 끝난 이유 (close 코드를 정한다).
/// 접속한 월드와 그 월드의 전투 손잡이들.
pub(super) struct Joined {
    pub world_id: String,
    pub store: WorldStore,
    pub player: Player,
    pub clock: Arc<dyn Clock>,
    pub battles: BattleRegistry,
}

/// 연결이 따르는 캐릭터와 그 캐릭터의 실시간 수신기들.
struct Feeds {
    character: u64,
    live: broadcast::Receiver<WorldEvent>,
    battle: broadcast::Receiver<BattleMessage>,
    nearby: broadcast::Receiver<NearbyMessage>,
    chat: broadcast::Receiver<ChatPush>,
    /// 이 연결의 자리표 (남의 캐릭터라 연결을 못 얹었으면 없다).
    lease: Option<Lease>,
}

enum Ending {
    /// 클라이언트가 끊었거나 소켓 오류. close 프레임을 보내지 않는다.
    Gone,
    Shutdown,
    Slow,
    Silent,
    /// 같은 캐릭터로 새 연결이 열렸다 (D-183).
    Replaced,
}

/// 소켓 하나를 끝까지 돌린다. `resume` 은 쿼리로 받은 값이다.
pub async fn run(
    socket: WebSocket,
    joined: Joined,
    shutdown: watch::Receiver<bool>,
    resume: Option<EventSeq>,
    delivery: CatalogDelivery,
) {
    // 연결이 있는 동안은 진행 중인 전투가 직접 조종 모드다. 마지막 연결이 닫히면 자동 조종으로 넘어간다 (D-017).
    let (battles, world_id) = (joined.battles.clone(), joined.world_id.clone());
    let (store, clock) = (joined.store.clone(), Arc::clone(&joined.clock));
    let player = joined.player.clone();
    let seat = Seat::new(&store, &player);
    if battles.connected(&world_id).await {
        // 긴 부재 뒤 첫 접속이면 요약을 먼저 남겨 이 연결이 받게 한다 (D-019).
        if let Err(error) = world::welcome_back(&seat, Arc::clone(&clock)).await {
            tracing::warn!(%error, "재접속 요약을 남기지 못했다");
        }
    }
    // 파티원에게 접속으로 보인다 (이 캐릭터의 첫 연결일 때). 남의 캐릭터면 구독이 거절되므로 여기서는 무시한다.
    let (character, lease) = match world::party_connect(seat.clone(), Arc::clone(&clock)).await {
        Ok((character, lease)) => (Some(character), Some(lease)),
        Err(_) => (None, None),
    };
    serve(socket, joined, shutdown, resume, delivery, lease).await;
    if let Some(character) = character
        && let Err(error) = world::party_disconnect(&store, character, Arc::clone(&clock)).await
    {
        tracing::warn!(%error, "파티 접속 표시를 지우지 못했다");
    }
    if battles.disconnected(&world_id).await
        && let Err(error) = world::note_away(&seat, clock).await
    {
        tracing::warn!(%error, "부재 표식을 남기지 못했다");
    }
}

async fn serve(
    socket: WebSocket,
    joined: Joined,
    mut shutdown: watch::Receiver<bool>,
    resume: Option<EventSeq>,
    delivery: CatalogDelivery,
    lease: Option<Lease>,
) {
    let (sink, mut inbound) = socket.split();
    let Joined {
        world_id,
        store,
        player,
        clock,
        battles,
    } = joined;
    let outbound = Outbound::spawn(sink);
    let resume = match resume {
        Some(seq) => Some(seq),
        None => first_resume(&mut inbound).await,
    };
    let subscription =
        match world::subscribe(Seat::new(&store, &player), clock, resume, delivery).await {
            Ok(subscription) => subscription,
            Err(_) => {
                outbound.close(CLOSE_GOING_AWAY, "world unavailable").await;
                return;
            }
        };
    if !deliver_start(&outbound, subscription.start).await {
        outbound.close(CLOSE_POLICY, "slow consumer").await;
        return;
    };
    if let Some(text) = subscription.nearby_now.as_ref().and_then(encode_nearby)
        && !outbound.push_wait(Message::text(text)).await
    {
        outbound.close(CLOSE_POLICY, "slow consumer").await;
        return;
    }
    let mine = store
        .battle_owner()
        .is_none_or(|owner| owner == subscription.character);
    if mine && !deliver_battle_snapshot(&outbound, &battles, &world_id).await {
        outbound.close(CLOSE_POLICY, "slow consumer").await;
        return;
    }
    let ending = pump(
        &outbound,
        &store,
        &mut inbound,
        &mut shutdown,
        Feeds {
            character: subscription.character,
            live: subscription.live,
            battle: subscription.battle,
            nearby: subscription.nearby,
            chat: subscription.chat,
            lease,
        },
    )
    .await;
    match ending {
        Ending::Gone => outbound.close(CLOSE_GOING_AWAY, "closed").await,
        Ending::Shutdown => outbound.close(CLOSE_GOING_AWAY, "server shutdown").await,
        Ending::Slow => outbound.close(CLOSE_POLICY, "slow consumer").await,
        Ending::Silent => outbound.close(CLOSE_POLICY, "ping timeout").await,
        Ending::Replaced => {
            // 닫기 전에 이유를 알린다: 클라이언트는 이 알림 뒤 자동으로 다시 붙지 않는다.
            if let Some(text) = encode_session(&SessionMessage::replaced()) {
                let _ = outbound.push_wait(Message::text(text)).await;
            }
            outbound.close(CLOSE_REPLACED, "session replaced").await;
        }
    }
}

/// 연결 직후 `RESUME_WAIT` 안에 오는 `resume` 메시지. 없으면 새 연결이다.
async fn first_resume(inbound: &mut SplitStream<WebSocket>) -> Option<EventSeq> {
    let first = timeout(RESUME_WAIT, async {
        loop {
            match inbound.next().await {
                Some(Ok(Message::Text(text))) => break Some(text),
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                _ => break None,
            }
        }
    })
    .await;
    match first {
        Ok(Some(text)) => ClientMessage::parse(text.as_str())
            .map(|ClientMessage::Resume { resume_from }| resume_from),
        _ => None,
    }
}

/// 시작 묶음(재전송 이벤트 또는 스냅샷)을 순서대로 보낸다. 쓰기가 끊겼으면 `false`.
async fn deliver_start(outbound: &Outbound, start: Start) -> bool {
    let frames: Vec<String> = match start {
        Start::Replay(events) => events.iter().filter_map(encode_event).collect(),
        Start::Snapshot(snapshot) => encode_snapshot(&snapshot).into_iter().collect(),
    };
    for frame in frames {
        if !outbound.push_wait(Message::text(frame)).await {
            return false;
        }
    }
    true
}

/// 실시간 이벤트·전투 메시지 팬아웃, 클라이언트 프레임, ping 을 한 루프에서 처리한다.
/// 전투 중이면 현재 전투 스냅샷을 먼저 보낸다 (구독은 이미 시작됐으니 이후 프레임은 이어서 온다;
/// 스냅샷보다 오래된 프레임이 먼저 올 수 있어 클라이언트는 `tick` 이 작은 프레임을 버린다).
async fn deliver_battle_snapshot(
    outbound: &Outbound,
    battles: &BattleRegistry,
    world_id: &str,
) -> bool {
    match battle::snapshot(battles, world_id)
        .await
        .as_ref()
        .and_then(encode_battle)
    {
        Some(text) => outbound.push_wait(Message::text(text)).await,
        None => true,
    }
}

async fn pump(
    outbound: &Outbound,
    store: &WorldStore,
    inbound: &mut SplitStream<WebSocket>,
    shutdown: &mut watch::Receiver<bool>,
    feeds: Feeds,
) -> Ending {
    let Feeds {
        character,
        mut live,
        mut battle,
        mut nearby,
        mut chat,
        mut lease,
    } = feeds;
    let mut ping = interval(PING_INTERVAL);
    let mut last_seen = Instant::now();
    loop {
        let queued = tokio::select! {
            () = wait_shutdown(shutdown) => return Ending::Shutdown,
            () = superseded(&mut lease) => return Ending::Replaced,
            event = live.recv() => match event {
                Ok(event) => push_text(outbound, encode_event(&event)),
                Err(broadcast::error::RecvError::Lagged(_)) => return Ending::Slow,
                Err(broadcast::error::RecvError::Closed) => return Ending::Shutdown,
            },
            message = battle.recv() => match message {
                // 전투 프레임은 그 전투를 치르는 캐릭터의 연결에만 간다.
                Ok(message) if store.battle_owner().is_none_or(|owner| owner == character) => {
                    push_text(outbound, encode_battle(&message))
                }
                Ok(_) => Queued::Ok,
                // 전투 프레임은 재전송 대상이 아니다: 놓치면 다음 프레임·스냅샷이 메운다.
                Err(broadcast::error::RecvError::Lagged(_)) => Queued::Ok,
                Err(broadcast::error::RecvError::Closed) => Queued::Ok,
            },
            message = nearby.recv() => match message {
                Ok(message) => push_text(outbound, encode_nearby(&message)),
                // 놓친 갱신은 다음 갱신·스냅샷이 메운다 (재전송 대상이 아니다).
                Err(broadcast::error::RecvError::Lagged(_)) => Queued::Ok,
                Err(broadcast::error::RecvError::Closed) => return Ending::Shutdown,
            },
            message = chat.recv() => match message {
                Ok(message) => push_text(outbound, encode_chat(&message)),
                // 놓친 글은 재전송 대상이 아니다: `GET …/chat` 이 메운다.
                Err(broadcast::error::RecvError::Lagged(_)) => Queued::Ok,
                Err(broadcast::error::RecvError::Closed) => return Ending::Shutdown,
            },
            frame = inbound.next() => match frame {
                None | Some(Err(_) | Ok(Message::Close(_))) => return Ending::Gone,
                Some(Ok(_)) => {
                    last_seen = Instant::now();
                    store.touch();
                    Queued::Ok
                }
            },
            _ = ping.tick() => {
                if last_seen.elapsed() > PING_INTERVAL + PONG_TIMEOUT {
                    return Ending::Silent;
                }
                outbound.push(Message::Ping(Vec::new().into()))
            }
        };
        match queued {
            Queued::Ok => {}
            Queued::Full => return Ending::Slow,
            Queued::Closed => return Ending::Gone,
        }
    }
}

fn push_text(outbound: &Outbound, frame: Option<String>) -> Queued {
    frame.map_or(Queued::Ok, |text| outbound.push(Message::text(text)))
}

/// 더 새 연결이 이 캐릭터를 이어받을 때까지 기다린다 (자리표가 없으면 영원히).
async fn superseded(lease: &mut Option<Lease>) {
    match lease {
        Some(lease) => lease.superseded().await,
        None => pending::<()>().await,
    }
}

async fn wait_shutdown(shutdown: &mut watch::Receiver<bool>) {
    while !*shutdown.borrow() {
        if shutdown.changed().await.is_err() {
            pending::<()>().await;
        }
    }
}
