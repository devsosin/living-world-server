//! 전투 중 후보의 자리. 스킬·테이밍·후퇴 등은 server#16 이 이 함수를 채운다.

use super::types::{ActionContext, ActionOption};

/// 전투 중 후보. 지금은 비어 있다: 이동은 거부되고 전투 행동은 아직 없다.
pub(super) fn combat_options(_ctx: &ActionContext<'_>) -> Vec<ActionOption> {
    Vec::new()
}
