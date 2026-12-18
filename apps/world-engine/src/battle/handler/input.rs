//! 전투 입력 응답 조립.

use axum::Json;
use living_world_protocol::{BattleActionRequest, BattleActionResponse};

use crate::app::AppState;
use crate::battle::usecase::submit;
use crate::world::{Player, Seat, WorldError};

pub(crate) async fn submit_input(
    app: &AppState,
    world_id: &str,
    player: &Player,
    request: BattleActionRequest,
) -> Result<Json<BattleActionResponse>, WorldError> {
    let seat = Seat::new(app.world(world_id)?, player);
    let accepted = submit(world_id, &seat, app.battles(), request).await?;
    Ok(Json(BattleActionResponse::Accepted(accepted)))
}
