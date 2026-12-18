//! 시작 태스크: 조우 알림을 기다렸다가 전투를 시작한다 (월드마다 하나).

use std::sync::Arc;

use tokio::sync::Notify;

use super::setup::prepare;
use crate::app::AppState;
use crate::world::WorldError;
use crate::world::repository::WorldStore;
use crate::world::usecase::battle::abort_engaging;

/// 태스크를 띄운다 (tokio 런타임 안에서 부른다). 월드 액터가 멈추면 끝난다.
pub(crate) fn spawn(app: AppState, world_id: String, store: WorldStore, notify: Arc<Notify>) {
    tokio::spawn(async move {
        loop {
            notify.notified().await;
            if engage(&app, &world_id, &store).await.is_err() {
                return;
            }
        }
    });
}

/// 조우를 전투로 잇는다. 시작에 실패하면 잠금을 풀고 조우는 상태로 남긴다.
async fn engage(app: &AppState, world_id: &str, store: &WorldStore) -> Result<(), WorldError> {
    let Some(request) = store.run_battle(prepare).await? else {
        return Ok(());
    };
    if let Err(error) = app.start_battle(world_id, request).await {
        tracing::warn!(%error, world = world_id, "조우에서 전투를 시작하지 못했다");
        abort_engaging(store).await?;
    }
    Ok(())
}
