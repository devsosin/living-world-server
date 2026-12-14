//! 재접속 요약 (D-019): 모두 끊긴 뒤 긴 시간이 지나 다시 접속하면 그 사이 중요한 일을 요약한다.

use std::sync::Arc;

use living_world_protocol::{EventBody, EventKind, EventSeq};

use super::fixture::{Rig, tracked_rig};
use crate::clock::Clock;
use crate::world::{self, DEV_WORLD_ID};

async fn kinds_after(rig: &Rig, seq: EventSeq) -> Vec<EventKind> {
    rig.world(move |s| s.events.since(seq).iter().map(|e| e.body.kind()).collect())
        .await
}

async fn leave_and_arrive(rig: &Rig) {
    let store = rig.app.world(DEV_WORLD_ID).unwrap();
    let clock: Arc<dyn Clock> = rig.clock.clone();
    world::note_away(store, clock).await.unwrap();
    rig.world(|s| {
        s.events.append(
            s.state_version,
            "성문에 도착했다.".into(),
            EventBody::MoveCompleted {
                location: None,
                point: None,
            },
        );
    })
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_long_absence_gets_a_summary_on_the_next_connection() {
    let rig = tracked_rig();
    let before = rig.world(|s| s.events.last_seq()).await;
    leave_and_arrive(&rig).await;
    // 게임 시간 1시간(배율 6 → 실제 10분) 이상.
    rig.time.advance_seconds(700);
    let store = rig.app.world(DEV_WORLD_ID).unwrap();
    world::welcome_back(store, rig.clock.clone()).await.unwrap();
    let kinds = kinds_after(&rig, before).await;
    assert_eq!(kinds.last(), Some(&EventKind::CatchUpCompleted));
}

#[tokio::test(start_paused = true)]
async fn a_short_absence_gets_no_summary() {
    let rig = tracked_rig();
    let before = rig.world(|s| s.events.last_seq()).await;
    leave_and_arrive(&rig).await;
    rig.time.advance_seconds(60);
    let store = rig.app.world(DEV_WORLD_ID).unwrap();
    world::welcome_back(store, rig.clock.clone()).await.unwrap();
    assert!(
        !kinds_after(&rig, before)
            .await
            .contains(&EventKind::CatchUpCompleted)
    );
}
