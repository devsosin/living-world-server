//! 가방·장비 규칙 (design/20): 착용·해제·소모품 사용. 순수 계산이다.
//! 상태(`Character`)는 인자로 받고 새 값을 돌려주며, 거절되면 입력은 그대로다.

mod consume;
mod discard;
mod equip;
mod errors;

pub use consume::{UseOutcome, use_item};
pub use discard::discard;
pub use equip::{EquipOutcome, equip, unequip};
pub use errors::{ItemCommandError, Situation};

#[cfg(test)]
mod tests;
