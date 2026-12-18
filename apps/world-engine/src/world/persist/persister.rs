//! 쓰기 길: 월드 액터가 작업 하나를 끝낼 때마다 새 이벤트와 저장본을 outbox 에 넣고(블로킹 없음),
//! 별도 태스크가 모아서 한 트랜잭션으로 쓴다. 저장본은 최신 것만 남기고(coalesce) 이벤트는 순서대로 쌓는다.

use std::collections::BTreeMap;
use std::mem::take;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use living_world_protocol::EventSeq;
use living_world_storage::{CharacterEvent, PersistedWorld, WorldStorage};
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio::time::sleep;

use super::doc::{capture, same_state};
use crate::clock::Clock;
use crate::world::constants::{PERSIST_PENDING_EVENT_LIMIT, PERSIST_RETRY_SECONDS};
use crate::world::types::WorldState;

/// 월드 하나의 영속 손잡이. 복제해도 같은 outbox 를 가리킨다.
#[derive(Debug, Clone)]
pub struct Persister {
    inner: Arc<Inner>,
}

impl Persister {
    /// 쓰기 태스크를 띄운다 (tokio 런타임 안에서 부른다). `stored` 는 캐릭터마다 저장소에 이미 있는 마지막 이벤트 순번
    /// (없는 캐릭터는 0: 새 캐릭터의 기록은 처음부터 저장한다).
    pub fn spawn(
        world_id: String,
        storage: Arc<dyn WorldStorage>,
        clock: Arc<dyn Clock>,
        stored: BTreeMap<u64, EventSeq>,
    ) -> Persister {
        let inner = Arc::new(Inner {
            world_id,
            storage,
            clock,
            outbox: Mutex::new(Outbox {
                queued_seq: stored,
                ..Outbox::default()
            }),
            wake: Notify::new(),
            closing: AtomicBool::new(false),
            task: Mutex::new(None),
        });
        let handle = tokio::spawn(write_loop(Arc::clone(&inner)));
        *lock(&inner.task) = Some(handle);
        Persister { inner }
    }

    /// 액터 작업 하나가 끝난 뒤의 상태를 기록한다. 새 이벤트나 바뀐 상태가 없으면 아무것도 하지 않는다.
    /// 동기·비차단: DB 를 기다리지 않는다 (틱을 막지 않는다).
    pub fn record(&self, state: &WorldState) {
        let Ok(world) = capture(state, self.inner.clock.now()) else {
            tracing::error!("월드 저장본을 만들지 못했다");
            return;
        };
        let mut outbox = lock(&self.inner.outbox);
        let mut new_events = Vec::new();
        for (character_id, log) in state.event_logs() {
            let queued = outbox.queued_seq.entry(character_id).or_insert(EventSeq(0));
            let fresh = log.since(*queued);
            if let Some(last) = fresh.last() {
                *queued = last.seq;
            }
            new_events.extend(fresh.into_iter().map(|event| CharacterEvent {
                character_id,
                event,
            }));
        }
        let unchanged = outbox
            .last_queued
            .as_ref()
            .is_some_and(|last| same_state(last, &world));
        if new_events.is_empty() && unchanged {
            return;
        }
        outbox.events.extend(new_events);
        trim(&mut outbox.events);
        outbox.last_queued = Some(world.clone());
        outbox.world = Some(world);
        drop(outbox);
        self.inner.wake.notify_one();
    }

    /// 남은 것을 모두 쓰고 쓰기 태스크를 끝낸다 (종료 때 부른다).
    pub async fn close(&self) {
        self.inner.closing.store(true, Ordering::SeqCst);
        self.inner.wake.notify_one();
        let handle = lock(&self.inner.task).take();
        if let Some(handle) = handle {
            // 태스크가 패닉했어도 종료는 계속한다.
            let _ = handle.await;
        }
    }
}

/// DB 가 오래 죽어 있어도 메모리가 끝없이 자라지 않게 가장 오래된 것부터 버린다 (저장본에 상태는 남는다).
fn trim(events: &mut Vec<CharacterEvent>) {
    if events.len() > PERSIST_PENDING_EVENT_LIMIT {
        let excess = events.len() - PERSIST_PENDING_EVENT_LIMIT;
        tracing::error!(
            dropped = excess,
            "저장 대기 이벤트가 한도를 넘어 오래된 것을 버린다"
        );
        events.drain(..excess);
    }
}

async fn write_loop(inner: Arc<Inner>) {
    loop {
        inner.wake.notified().await;
        loop {
            let closing = inner.closing.load(Ordering::SeqCst);
            let (events, world) = {
                let mut outbox = lock(&inner.outbox);
                (take(&mut outbox.events), outbox.world.take())
            };
            let Some(world) = world else {
                break;
            };
            if let Err(error) = inner.storage.commit(&inner.world_id, &events, &world).await {
                tracing::error!(%error, "월드 저장 실패, 다시 시도한다");
                requeue(&inner, events, world);
                if closing {
                    return;
                }
                sleep(Duration::from_secs(PERSIST_RETRY_SECONDS)).await;
            }
        }
        if inner.closing.load(Ordering::SeqCst) {
            return;
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // outbox 는 값만 바꾸는 단순 구조라 poison 이어도 그대로 쓴다.
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// 쓰기에 실패한 묶음을 앞에 되돌린다 (그 사이 들어온 더 새로운 저장본이 있으면 그것을 쓴다).
fn requeue(inner: &Inner, mut events: Vec<CharacterEvent>, world: PersistedWorld) {
    let mut outbox = lock(&inner.outbox);
    events.append(&mut outbox.events);
    trim(&mut events);
    outbox.events = events;
    outbox.world.get_or_insert(world);
}

#[derive(Debug)]
struct Inner {
    world_id: String,
    storage: Arc<dyn WorldStorage>,
    clock: Arc<dyn Clock>,
    outbox: Mutex<Outbox>,
    wake: Notify,
    closing: AtomicBool,
    task: Mutex<Option<JoinHandle<()>>>,
}

/// 아직 쓰지 못한 것과 마지막으로 outbox 에 넣은 저장본.
#[derive(Debug, Default)]
struct Outbox {
    events: Vec<CharacterEvent>,
    world: Option<PersistedWorld>,
    /// 마지막으로 outbox 에 넣은 저장본 (바뀐 게 없으면 다시 넣지 않는다).
    last_queued: Option<PersistedWorld>,
    /// 캐릭터마다 outbox 에 넣은 마지막 이벤트 순번.
    queued_seq: BTreeMap<u64, EventSeq>,
}
