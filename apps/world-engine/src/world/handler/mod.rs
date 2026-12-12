//! HTTP 경계: 요청을 꺼내 usecase 하나를 부르고 응답으로 감싼다.

mod actions;
mod snapshot;

pub(super) use actions::actions;
pub(super) use snapshot::snapshot;
