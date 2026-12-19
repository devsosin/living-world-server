//! 시작 복원: 저장소에서 가장 최근 저장본과 그 뒤의 이벤트를 읽어 월드 상태를 되살린다.

use std::collections::BTreeMap;
use std::sync::Arc;

use living_world_domain::time::GameTime;
use living_world_protocol::{EventSeq, WorldEvent};
use living_world_storage::{PersistedWorld, WorldStorage};

use super::doc::{character_ids, restore};
use super::errors::PersistError;
use crate::world::constants::RESTORE_EVENT_COUNT;
use crate::world::types::WorldState;

/// 시작 결과: 월드 상태와, 저장본이 있었다면 그 시계 정보.
#[derive(Debug)]
pub struct Opened {
    pub state: WorldState,
    /// 저장소에 있던 저장본 (새 월드면 `None`).
    pub saved: Option<SavedClock>,
}

/// 저장본의 시계 정보 (엔진이 시계 시작 시각과 따라잡기를 정한다).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SavedClock {
    pub game_time: GameTime,
    pub time_scale: f64,
    pub clock_running: bool,
    pub saved_at_ms: u64,
}

impl SavedClock {
    /// 끊긴 전투를 다시 돌려 마친 뒤의 시계: 전투가 멈춰 있던 시간(`paused_ms`)만큼 저장 시각을 미루고 시계는 흐르는 것으로 본다.
    pub fn after_battle(self, paused_ms: u64) -> SavedClock {
        SavedClock {
            clock_running: true,
            saved_at_ms: self.saved_at_ms.saturating_add(paused_ms),
            ..self
        }
    }

    /// 시계가 멈춘 채 저장된 것으로 본다 (운영자 일시정지): 따라잡기가 0 이다.
    pub fn halted(self) -> SavedClock {
        SavedClock {
            clock_running: false,
            ..self
        }
    }

    fn of(saved: &PersistedWorld) -> SavedClock {
        SavedClock {
            game_time: GameTime(saved.game_time),
            time_scale: saved.time_scale,
            clock_running: saved.clock_running,
            saved_at_ms: saved.saved_at_ms,
        }
    }
}

/// 저장본 + 그 뒤 이벤트로 `base`(같은 정적 월드로 새로 만든 상태)를 되살린다. 저장본이 없으면 `base` 그대로.
///
/// # Errors
/// 저장소 오류나 깨진 저장본.
pub async fn open(
    storage: &Arc<dyn WorldStorage>,
    world_id: &str,
    base: WorldState,
) -> Result<Opened, PersistError> {
    let Some(saved) = storage.load(world_id).await? else {
        return Ok(Opened {
            state: base,
            saved: None,
        });
    };
    let mut events = BTreeMap::new();
    for character in character_ids(&saved)? {
        events.insert(character, recent_of(storage, world_id, character).await?);
    }
    let state = restore(base, &saved, events)?;
    Ok(Opened {
        state,
        saved: Some(SavedClock::of(&saved)),
    })
}

/// 캐릭터의 최근 이벤트(순번 순). 저장본과 이벤트는 한 트랜잭션이라 보통 뒤 이벤트가 없다: 있으면(수동 복구 등) 이어 붙인다.
async fn recent_of(
    storage: &Arc<dyn WorldStorage>,
    world_id: &str,
    character: u64,
) -> Result<Vec<WorldEvent>, PersistError> {
    let mut events = storage
        .recent_events(world_id, character, RESTORE_EVENT_COUNT)
        .await?;
    let after = events.last().map_or(EventSeq(0), |event| event.seq);
    events.extend(tail_after(storage, world_id, character, after).await?);
    Ok(events)
}

async fn tail_after(
    storage: &Arc<dyn WorldStorage>,
    world_id: &str,
    character: u64,
    mut after: EventSeq,
) -> Result<Vec<WorldEvent>, PersistError> {
    let mut tail = Vec::new();
    loop {
        let page = storage
            .events_after(world_id, character, after, RESTORE_EVENT_COUNT)
            .await?;
        let Some(last) = page.last() else {
            return Ok(tail);
        };
        after = last.seq;
        tail.extend(page);
    }
}
