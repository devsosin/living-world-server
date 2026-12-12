//! 부대 편입 규칙 (design/06 § PHASE 0 슬롯 규칙): 포획 결과 → 유닛, 편입·방생·교체, 보류 개체.
//! 순수 계산이다. 상태(`Army`·`PendingTamed`)는 인자로 받고 새 값을 돌려준다.

mod convert;
mod enlist;
mod errors;
mod pending;
mod release;
mod settle;

pub use convert::unit_from_tamed;
pub use enlist::enlist;
pub use errors::{ArmyCommandError, ReplaceCandidate};
pub use pending::{enlist_pending, release_pending, replace_with_pending};
pub use release::{release, replace};
pub use settle::{Settlement, settle_tamed};

#[cfg(test)]
mod tests;
