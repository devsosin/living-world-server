//! 난수 입력: 규칙은 난수원을 직접 만들지 않고 `RandomSource` 로 받는다.

mod seeded;
mod source;

pub use seeded::SeededRandom;
pub use source::RandomSource;

#[cfg(test)]
mod tests;
