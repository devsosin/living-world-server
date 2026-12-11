//! 순수 규칙: 전투, 포획, 이동, 확률 계산. I/O 를 하지 않는다.

pub use living_world_domain::EntityId;

/// 확률을 0.0..=1.0 범위로 제한한다.
pub fn clamp_probability(p: f64) -> f64 {
    p.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probability_is_clamped() {
        assert_eq!(clamp_probability(1.5), 1.0);
        assert_eq!(clamp_probability(-0.2), 0.0);
        assert_eq!(clamp_probability(0.4), 0.4);
    }
}
