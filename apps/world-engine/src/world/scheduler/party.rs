//! 파티 틱: 초대 만료·파티장 자동 위임·자동 탈퇴는 게임 시계가 아니라 실시간이라 예약 작업 큐를 쓰지 않고 몇 초마다 돈다.

use std::sync::Arc;
use std::time::Duration;

use tokio::time::interval;

use crate::clock::Clock;
use crate::world::repository::WorldStore;
use crate::world::usecase::{PARTY_TICK_SECONDS, party_tick};

/// 파티 틱 태스크를 띄운다 (tokio 런타임 안에서 부른다). 월드 액터가 멈추면 끝난다.
pub fn spawn(store: WorldStore, clock: Arc<dyn Clock>) {
    tokio::spawn(async move {
        let mut every = interval(Duration::from_secs(PARTY_TICK_SECONDS));
        loop {
            every.tick().await;
            let now_ms = clock.now().server_time_ms;
            if store
                .run(move |state| party_tick(state, now_ms))
                .await
                .is_err()
            {
                return;
            }
        }
    });
}
