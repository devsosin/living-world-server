//! 전투 입력 응답 조립.

use axum::Json;
use living_world_protocol::{BattleActionRequest, BattleActionResponse};

use crate::app::AppState;
use crate::battle::usecase::submit;
use crate::world::WorldError;

pub(crate) async fn submit_input(
    app: &AppState,
    world_id: &str,
    request: BattleActionRequest,
) -> Result<Json<BattleActionResponse>, WorldError> {
    let store = app.world(world_id)?;
    let accepted = submit(world_id, store, app.battles(), request).await?;
    Ok(Json(BattleActionResponse::Accepted(accepted)))
}
