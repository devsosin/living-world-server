//! 드롭 굴림과 전리품 정산 규칙 (design/20 "드롭과 전리품"). 순수 계산이다.
//!
//! 굴림은 월드 시드·전투 ID·적 개체 ID 에서 난수원을 파생해 재현한다. 가방 반영은 가방 칸이 있는 만큼
//! 넣고 나머지를 보류 목록으로 돌린다. 한 전투 ID 당 한 번만 정산하는 장부는 `battle::RewardLedger` 다.

mod claim;
mod deposit;
mod roll;

pub use claim::{ClaimError, ClaimOutcome, claim};
pub use deposit::{Deposited, deposit, hold};
pub use roll::roll_drops;

#[cfg(test)]
mod tests;
