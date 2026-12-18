//! 파티 규칙 (SRV-74, design/12 "파티", D-186): 만들기·초대(60초 만료)·정원 4·수락·나가기·내보내기·파티장 위임
//! (직접, 또는 파티장이 120초 끊기면 자동)·30분 끊기면 자동 탈퇴. 순수 함수라 I/O·시계가 없다:
//! 상태(`PartyBook`)와 시각(실시간 밀리초)은 인자로 받고, 일어난 변화(`PartyChange`)를 돌려준다. 거절되면 상태는 그대로다.
//! 명령·영속·이벤트 연결은 엔진 (#515).

mod commands;
mod constants;
mod errors;
mod events;
mod membership;
mod travel;
mod upkeep;

pub use commands::{accept, create, decline, disband, invite, kick, leave, transfer};
pub use constants::{
    AUTO_LEAVE_MS, CAPACITY, INVITE_TTL_MS, LEADER_GRACE_MS, MIN_GROUP, READY_CHECK_MS,
};
pub use errors::PartyError;
pub use events::{DisbandReason, LeaderReason, LeaveReason, PartyChange};
pub use travel::{Departure, Draft, MoveOutcome, answer, due, open_party, propose, settle};
pub use upkeep::{set_offline, set_online, tick};

#[cfg(test)]
mod tests;
