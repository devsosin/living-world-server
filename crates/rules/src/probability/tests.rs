use super::*;

#[test]
fn probability_is_clamped() {
    assert_eq!(clamp_probability(1.5), 1.0);
    assert_eq!(clamp_probability(-0.2), 0.0);
    assert_eq!(clamp_probability(0.4), 0.4);
}
