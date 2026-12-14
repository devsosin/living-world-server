//! 재접속 요약 (D-019): 접속이 모두 끊길 때 표식을 남기고, 긴 시간 뒤 다시 접속하면 그 뒤 일을 요약한다.

use std::sync::Arc;

use living_world_protocol::CatchUpReason;

use super::{mark, summarize};
use crate::clock::Clock;
use crate::world::constants::AWAY_SUMMARY_MIN_GAME_SECONDS;
use crate::world::errors::WorldError;
use crate::world::repository::WorldStore;
use crate::world::usecase::settle::settle_due;

/// 마지막 접속이 끊겼다: 지금을 기준 표식으로 남긴다.
pub async fn note_away(store: &WorldStore, clock: Arc<dyn Clock>) -> Result<(), WorldError> {
    store
        .run(move |state| {
            let now = clock.now().game_time;
            settle_due(state, now);
            state.away = Some(mark(state, now));
        })
        .await
}

/// 첫 접속이 열렸다: 부재가 충분히 길었고 중요한 일이 있었으면 요약을 남긴다 (구독 전에 불러, 새 연결이 받는다).
pub async fn welcome_back(store: &WorldStore, clock: Arc<dyn Clock>) -> Result<(), WorldError> {
    store
        .run(move |state| {
            let now = clock.now().game_time;
            settle_due(state, now);
            let Some(away) = state.away.take() else {
                return;
            };
            if now.0.saturating_sub(away.time.0) >= AWAY_SUMMARY_MIN_GAME_SECONDS {
                summarize(state, away, CatchUpReason::Reconnect, now);
            }
        })
        .await
}
