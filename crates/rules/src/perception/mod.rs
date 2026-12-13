//! 지각 규칙 (D-010·D-011): 배회 개체의 위치 함수, 유효 반경, 표시 단계 분류.
//! 순수 함수만 둔다 — 시각·시드·지도는 모두 인자로 받는다.

mod constants;
mod contact;
mod labels;
mod perceive;
mod position;
mod radius;

pub use constants::{BASE_RADIUS_KM, MAX_RADIUS_KM, MIN_RADIUS_KM, TREND_WINDOW_MINUTES};
pub use contact::{approach_reached, notices, respawn_at};
pub use labels::{far_label, sign_label};
pub use perceive::{
    Perception, SightKind, Sighting, Subject, Viewpoint, perceive, roamer_tier, round_for,
};
pub use position::roamer_point;
pub use radius::{DayPhase, effective_radius_km, terrain_multiplier};

#[cfg(test)]
mod tests;
