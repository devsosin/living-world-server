//! 전투 거절을 월드 오류로: 최신 `state_version` 을 함께 준다.

use living_world_protocol::ErrorCode;

use crate::world::{WorldError, WorldStore};

pub(super) async fn reject(
    store: &WorldStore,
    code: ErrorCode,
    message: impl Into<String>,
) -> WorldError {
    let message = message.into();
    match store.run(|state| state.state_version).await {
        Ok(version) => WorldError::rejected(code, message, version),
        Err(error) => error,
    }
}
