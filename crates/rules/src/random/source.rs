//! 난수원 계약.

/// 규칙이 쓰는 난수원. 구현은 엔진이 넣는다 (테스트·재현은 `SeededRandom`).
pub trait RandomSource {
    /// `[0, 1)` 범위의 값을 하나 뽑는다.
    fn next_unit(&mut self) -> f64;
}
