//! HTTP 경계: 전투 입력 접수 (`POST /worlds/{world_id}/actions` 에서 `battle_id` 가 있는 본문).

mod input;
mod records;

pub(crate) use input::submit_input;
pub(super) use records::{battles, replay};
