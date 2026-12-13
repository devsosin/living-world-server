//! 영토: 지역 단위 통제권·안정도·분쟁·주둔 병력 (D-008 최소 모델).

mod constants;
mod errors;
mod types;

pub use constants::STABILITY_MAX;
pub use errors::TerritoryError;
pub use types::Territory;

#[cfg(test)]
mod tests;
