//! 전투 use case: 시작(월드 확정 + 틱 루프 기동), 입력 접수, 재접속 스냅샷.

mod input;
mod records;
mod reject;
mod snapshot;
mod start;

pub(super) use input::submit;
pub(crate) use records::{list as list_records, replay as replay_body};
pub(crate) use snapshot::snapshot;
pub(crate) use start::start;
