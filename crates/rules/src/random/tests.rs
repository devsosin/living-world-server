use super::*;

#[test]
fn same_seed_gives_same_sequence() {
    let mut a = SeededRandom::new(42);
    let mut b = SeededRandom::new(42);
    for _ in 0..16 {
        assert_eq!(a.next_unit(), b.next_unit());
    }
}

#[test]
fn values_stay_in_unit_range_and_seeds_differ() {
    let mut a = SeededRandom::new(1);
    let mut b = SeededRandom::new(2);
    let first_a: Vec<f64> = (0..8).map(|_| a.next_unit()).collect();
    let first_b: Vec<f64> = (0..8).map(|_| b.next_unit()).collect();
    assert!(first_a.iter().all(|v| (0.0..1.0).contains(v)));
    assert_ne!(first_a, first_b);
}
