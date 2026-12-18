//! `POST /admin/accounts/{id}/claim-character` (SRV-513, D-184): 계정 도입 전부터 있던 소유 없는 캐릭터(8701 소유자 캐릭터 등)를
//! 관리자 토큰으로만 계정에 묶는다. 먼저 접속한 사람이 가져갈 길이 없다. 묶기와 감사 기록은 저장소의 한 트랜잭션이다.

use axum::Json;
use axum::extract::{Path, State};
use living_world_domain::ids::AccountId;
use living_world_storage::AssignOutcome;
use serde::Deserialize;
use serde_json::{Value, json};

use super::AdminError;
use crate::app::AppState;
use crate::world::DEV_WORLD_ID;

/// 계정 ID 길이 상한.
const ACCOUNT_ID_MAX_LEN: usize = 128;

#[derive(Debug, Deserialize)]
pub(super) struct ClaimRequest {
    character_id: u64,
}

/// 같은 계정에 같은 캐릭터를 되풀이하면 200 `already_owned`(멱등). 다른 계정의 캐릭터면 409 `owned_by_other`, 없는 캐릭터면 404.
pub(super) async fn claim_character(
    State(app): State<AppState>,
    Path(account): Path<String>,
    Json(request): Json<ClaimRequest>,
) -> Result<Json<Value>, AdminError> {
    if !valid_account_id(&account) {
        return Err(AdminError::BadRequest("bad_account_id"));
    }
    let owner = AccountId::new(account);
    let character_id = request.character_id;
    let now_ms = app.clock().now().server_time_ms;
    let outcome = app
        .characters()
        .claim_character(DEV_WORLD_ID, character_id, &owner, now_ms)
        .await
        .map_err(|error| {
            tracing::error!(%error, "캐릭터 claim 을 저장하지 못했다");
            AdminError::Unavailable
        })?;
    match outcome {
        AssignOutcome::Assigned | AssignOutcome::AlreadyOwned => {
            app.world(DEV_WORLD_ID)
                .map_err(|_| AdminError::Unavailable)?
                .run({
                    let owner = owner.clone();
                    move |state| state.roster.set_owner(character_id, Some(owner))
                })
                .await
                .map_err(|_| AdminError::Unavailable)?;
            tracing::info!(
                character_id,
                outcome = outcome.as_str(),
                "캐릭터를 계정에 묶었다"
            );
            Ok(Json(json!({
                "account_id": owner.0,
                "character_id": character_id,
                "outcome": outcome.as_str(),
            })))
        }
        AssignOutcome::OwnedByOther => Err(AdminError::Conflict("owned_by_other")),
        AssignOutcome::NoSuchCharacter => Err(AdminError::NotFound),
    }
}

/// 비어 있지 않고 길이 상한 안이며 공백·제어 문자가 없는 불투명 문자열.
fn valid_account_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= ACCOUNT_ID_MAX_LEN
        && !id.chars().any(|c| c.is_whitespace() || c.is_control())
}
