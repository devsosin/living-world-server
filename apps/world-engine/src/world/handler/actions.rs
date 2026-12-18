//! `POST /worlds/{world_id}/actions`. 본문에 `battle_id` 가 있으면 전투 입력이다 (`crate::battle`).

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use living_world_protocol::{ActionRequest, ActionResponse, BattleActionRequest};
use serde_json::{Value, from_value};

use crate::app::AppState;
use crate::battle::submit_input;
use crate::world::errors::WorldError;
use crate::world::roster::{Player, Seat};
use crate::world::usecase;

/// 본문에서 전투 입력을 가르는 필드.
const BATTLE_FIELD: &str = "battle_id";

pub(in crate::world) async fn actions(
    State(app): State<AppState>,
    Path(world_id): Path<String>,
    player: Player,
    body: Result<Json<Value>, JsonRejection>,
) -> Result<Response, WorldError> {
    let store = app.world(&world_id)?;
    let value = match body {
        Ok(Json(value)) => value,
        Err(rejection) => return Err(usecase::malformed(store, rejection.body_text()).await),
    };
    if value.get(BATTLE_FIELD).is_some() {
        return match from_value::<BattleActionRequest>(value) {
            Ok(request) => Ok(submit_input(&app, &world_id, &player, request)
                .await?
                .into_response()),
            Err(error) => Err(usecase::malformed(store, error.to_string()).await),
        };
    }
    let request = match from_value::<ActionRequest>(value) {
        Ok(request) => request,
        Err(error) => return Err(usecase::malformed(store, error.to_string()).await),
    };
    let accepted = usecase::act(Seat::new(store, &player), app.clock(), request).await?;
    Ok(Json(ActionResponse::Accepted(accepted)).into_response())
}
