//! 포획(테이밍) 규칙: 성공률 식, 종 정의 매핑, 포획 개체와 중복 지급 방지 장부 (design/06).
//! 순수 계산이다. 시도 조건·비용·판정 호출은 `battle::tame` 이 맡는다.

mod chance;
pub mod constants;
mod ledger;
mod profile;

pub use chance::{capture_chance, timidity_capture_modifier};
pub use ledger::{TameLedger, TamedMonster};
pub use profile::TameProfile;

#[cfg(test)]
mod tests;
