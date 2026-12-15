//! 조우 상대 무리 구성 (D-053): 종 기본 무리 크기·지역 위험도·플레이어 쪽 전력에서 마릿수를 정한다. 순수 계산이다.

mod constants;
mod group;

pub use constants::{ABSOLUTE_GROUP_CAP, AFFORD_PERCENT, BASE_RATIO_PERCENT, DANGER_RATIO_PERCENT};
pub use group::{GroupInput, PackPick, group_size, power};

#[cfg(test)]
mod tests;
