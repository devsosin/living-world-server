//! 진행 중인 국경전의 영속: 저장소 포트(메모리·PostgreSQL)로 저장했다 되살려도 같은 전쟁이 이어진다.

use std::sync::Arc;

use living_world_domain::time::GameTime;
use living_world_protocol::EventSeq;
use living_world_storage::{MemoryStorage, PgStorage, WorldStorage};
use sqlx::PgPool;

use super::super::doc::capture;
use super::{own, restore};
use crate::clock::ClockReading;
use crate::world::repository::builtin_state;
use crate::world::scheduler::JobKind;
use crate::world::war::tests::{advance, conflict_world, log};

const NOW: ClockReading = ClockReading {
    game_time: GameTime(5_000),
    time_scale: 6.0,
    server_time_ms: 123,
};

/// 전쟁 중간(2 단계 뒤)에 저장소로 저장했다 되살려 이어 돌려도, 끊기지 않은 월드와 같은 로그·결과다.
async fn a_war_survives_a_restart(storage: Arc<dyn WorldStorage>) {
    let (mut live, id) = conflict_world(3);
    advance(&mut live, 7);
    assert_eq!(live.politics.wars.len(), 1);
    let mid = live.politics.wars[0].clone();
    assert_eq!(mid.war.phase, 2);

    let saved = capture(&live, NOW).unwrap();
    storage
        .commit(
            "war",
            &own(live.character.id.0, live.events.since(EventSeq(0))),
            &saved,
        )
        .await
        .unwrap();
    let loaded = storage.load("war").await.unwrap().unwrap();
    let events = storage
        .events_after("war", live.character.id.0, EventSeq(0), 1_000)
        .await
        .unwrap();
    let mut restored = restore(builtin_state().unwrap(), &loaded, events).unwrap();
    // 이 시험은 세력 틱을 꺼 둔 월드다: 복원이 (옛 저장본용으로) 붙이는 틱 예약은 뺀다.
    restored.jobs.cancel(JobKind::FactionTick);
    assert_eq!(restored.politics.wars, vec![mid]);
    assert_eq!(restored.jobs.entries(), live.jobs.entries());
    assert_eq!(restored.politics.factions, live.politics.factions);
    assert_eq!(restored.politics.territories, live.politics.territories);

    advance(&mut live, 48);
    advance(&mut restored, 48);
    assert_eq!(log(&restored), log(&live));
    assert_eq!(restored.politics.territories, live.politics.territories);
    assert!(restored.politics.event(&id).unwrap().state.is_terminal());
    assert!(restored.politics.wars.is_empty());
}

#[tokio::test]
async fn memory_storage_war_survives_a_restart() {
    a_war_survives_a_restart(Arc::new(MemoryStorage::new())).await;
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL (scripts/verify-db.sh)"]
async fn postgres_war_survives_a_restart(pool: PgPool) {
    a_war_survives_a_restart(Arc::new(PgStorage::from_pool(pool))).await;
}

#[test]
fn a_save_from_before_wars_restores_without_a_war() {
    let (live, _) = conflict_world(3);
    let mut saved = capture(&live, NOW).unwrap();
    saved.state.as_object_mut().unwrap().remove("wars");
    let restored = restore(builtin_state().unwrap(), &saved, Vec::new()).unwrap();
    assert!(restored.politics.wars.is_empty());
}
