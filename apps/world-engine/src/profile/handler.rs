//! `/me`·`/characters` 핸들러. 얇게: 요청자를 확인하고 월드 액터에서 한 작업으로 처리한다.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use living_world_domain::ids::AccountId;
use living_world_domain::time::GameTime;
use living_world_protocol::{
    CharacterBrief, CharacterCreated, CreateCharacter, ErrorCode, Me, StateVersion,
};

use super::name::clean;
use crate::app::AppState;
use crate::auth::unauthenticated;
use crate::world::{Caller, DEV_WORLD_ID, EnrollError, Player, WorldError, WorldState};

/// `GET /me`: 계정과 그 캐릭터들.
pub(super) async fn me(
    State(app): State<AppState>,
    player: Player,
) -> Result<Json<Me>, WorldError> {
    let account = account_of(&player)?;
    let me = app
        .world(DEV_WORLD_ID)?
        .run(move |state| Me {
            characters: briefs(state, &account),
            can_create_character: can_create(state, &account),
            account_id: account,
        })
        .await?;
    Ok(Json(me))
}

/// `POST /characters`: 계정의 첫 캐릭터를 시작 상태로 만든다 (201). 계정당 하나, 이름은 월드에서 유일.
pub(super) async fn create_character(
    State(app): State<AppState>,
    player: Player,
    Json(request): Json<CreateCharacter>,
) -> Result<(StatusCode, Json<CharacterCreated>), WorldError> {
    let account = account_of(&player)?;
    let name = clean(&request.name)
        .ok_or_else(|| {
            WorldError::rejected(
                ErrorCode::InvalidAction,
                "이름은 공백을 뺀 1~16자여야 한다",
                StateVersion(0),
            )
        })?
        .to_owned();
    let now = app.clock().now().game_time;
    let created = app
        .world(DEV_WORLD_ID)?
        .run(move |state| enroll(state, &name, account, now))
        .await??;
    Ok((
        StatusCode::CREATED,
        Json(CharacterCreated { character: created }),
    ))
}

/// 월드 액터 안의 한 작업: 이미 캐릭터가 있는지 보고 더한다 (확인과 더하기 사이에 다른 가입이 끼어들 수 없다).
fn enroll(
    state: &mut WorldState,
    name: &str,
    account: AccountId,
    now: GameTime,
) -> Result<CharacterBrief, WorldError> {
    let version = state.state_version;
    if state.roster.owned_by(&account).next().is_some() {
        return Err(WorldError::rejected(
            ErrorCode::InvalidAction,
            "이미 캐릭터가 있다",
            version,
        ));
    }
    let id = state
        .enroll(name, account, now)
        .map_err(|error| match error {
            EnrollError::Signup(error) => error.rejection(version),
            EnrollError::NameTaken => {
                WorldError::rejected(ErrorCode::InvalidAction, "이미 쓰는 이름이다", version)
            }
            EnrollError::NoStartingKit => WorldError::Unavailable,
        })?;
    brief(state, id).ok_or(WorldError::Unavailable)
}

/// 로그인한 계정. 세션 없는 호출자는 계정이 없다.
fn account_of(player: &Player) -> Result<AccountId, WorldError> {
    match &player.caller {
        Caller::Account(account) => Ok(account.clone()),
        Caller::Legacy => Err(unauthenticated()),
    }
}

fn briefs(state: &WorldState, account: &AccountId) -> Vec<CharacterBrief> {
    state
        .roster
        .owned_by(account)
        .filter_map(|id| brief(state, id))
        .collect()
}

fn brief(state: &WorldState, id: u64) -> Option<CharacterBrief> {
    let character = state.personal_of(id)?.character;
    Some(CharacterBrief {
        character_id: id,
        name: character.name.clone(),
        level: character.level,
    })
}

/// 가입이 열려 있고 정원이 남았고 이 계정에 캐릭터가 아직 없다.
fn can_create(state: &WorldState, account: &AccountId) -> bool {
    state.roster.owned_by(account).next().is_none() && state.roster.check_signup().is_ok()
}
