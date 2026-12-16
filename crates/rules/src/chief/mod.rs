//! Chief 규칙 기반 정책 (D-003, design/07): 세력 자원·병력·외교 상태를 입력으로 허용 행동 중 효용이 가장 높은 것을 고른다.
//! 순수 함수다: I/O·시계가 없고 난수는 인자로 받아 같은 시드·상태면 같은 결정이다.
//! 행동의 검증(`validate`)은 AI 제안(PHASE 2)도 같은 함수를 거친다.

mod constants;
mod decide;
mod errors;
mod inputs;
mod types;
mod utility;
mod validate;

pub use constants::*;
pub use decide::{allowed_actions, decide};
pub use errors::ChiefError;
pub use inputs::chief_inputs;
pub use types::{
    ActionEffect, ChiefAction, ChiefDecision, ChiefWorld, DiplomacyChange, SupplyKind, Temperament,
};
pub use utility::{temperament_of, utility};
pub use validate::validate;

#[cfg(test)]
mod tests;
