//! 확률 범위 제한.

/// 확률을 0.0..=1.0 범위로 제한한다.
pub fn clamp_probability(p: f64) -> f64 {
    p.clamp(0.0, 1.0)
}
