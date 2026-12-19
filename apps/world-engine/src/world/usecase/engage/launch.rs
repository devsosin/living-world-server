//! 시작 태스크: 조우 알림을 기다렸다가 줄 선 조우를 차례로 전투로 시작한다 (월드마다 하나).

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
            if drain(&app, &world_id, &store).await.is_err() {
                return;
            }
        }
    });
}

/// 줄 선 조우를 모두 전투로 잇는다. 알림은 합쳐질 수 있어 줄이 빌 때까지 돈다.
async fn drain(app: &AppState, world_id: &str, store: &WorldStore) -> Result<(), WorldError> {
    while let Some(character) = store.run(|state| state.roster.next_launch()).await? {
        match store.run_as(character, prepare).await {
            Ok(Some(request)) => {
                let members = request.members.clone();
                if let Err(error) = app.start_battle(world_id, request).await {
                    tracing::warn!(%error, world = world_id, "조우에서 전투를 시작하지 못했다");
                    abort_engaging(store, members).await?;
                }
            }
            // 줄 서는 사이 캐릭터가 사라졌거나 조우가 풀렸다: 건너뛴다.
            Ok(None) | Err(WorldError::Rejected(_)) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}
