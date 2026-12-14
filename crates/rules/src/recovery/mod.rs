//! HP/MP 회복 규칙 (D-020): 휴식은 거점에서 빠르고 야외에서 느리며, 이동·대기 중에는 느린 자연 회복만 있다.
//! 최대치의 분당 비율(‰)로 계산해 레벨이 올라도 걸리는 시간이 같다. 시각·난수 없이 초 단위 길이만 받는 순수 함수다.

mod calc;
mod constants;
mod rest;

pub use calc::{Vitals, full_seconds, slowest_full_seconds, unit_vitals, vitals_after};
pub use constants::{FIELD_REST_PERMILLE, NATURAL_PERMILLE, SETTLEMENT_REST_PERMILLE};
pub use rest::{Activity, RestError, RestPlace, RestState, can_rest, rest_place};

#[cfg(test)]
mod tests;
