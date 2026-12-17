//! 시작 무기·직업 선택·전직 규칙 (design/21, D-029 정정·D-040). 순수 계산이다.
//! 요건표(`living_world_domain::character::CLASSES`)는 서버 전용이고, 이 모듈은 요건을 채운 직업만 돌려준다.

mod choose;
mod offers;
mod options;
mod weapon;

pub use choose::{ClassChange, ClassError, advance_class, choose_class};
pub use offers::{OpenOffer, open_offers};
pub use options::{advance_options, basic_options, locked_options};
pub use weapon::{STARTING_WEAPONS, StartingWeaponError, choose_starting_weapon, starting_weapons};

#[cfg(test)]
mod tests;
