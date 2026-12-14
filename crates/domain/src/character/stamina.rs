//! 스태미나: 달리기가 쓰는 자원 (D-005). 소모·회복 비율 같은 규칙은 `rules`, 여기는 값과 산술만.

use serde::{Deserialize, Serialize};

use super::constants::BASE_STAMINA_MAX;
use super::types::Character;

/// 스태미나 현재·최대 값. `current <= max` 를 산술 함수가 지킨다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamina {
    pub current: u32,
    pub max: u32,
}

impl Stamina {
    /// 최대치까지 가득 찬 스태미나.
    pub fn full(max: u32) -> Stamina {
        Stamina { current: max, max }
    }

    /// 바닥났는가.
    pub fn is_empty(self) -> bool {
        self.current == 0
    }

    /// `amount` 만큼 줄인 값 (0 아래로 내려가지 않는다).
    pub fn drained(self, amount: u32) -> Stamina {
        Stamina {
            current: self.current.saturating_sub(amount),
            max: self.max,
        }
    }

    /// `amount` 만큼 채운 값 (최대치를 넘지 않는다).
    pub fn recovered(self, amount: u32) -> Stamina {
        Stamina {
            current: self.current.saturating_add(amount).min(self.max),
            max: self.max,
        }
    }
}

impl Character {
    /// 스태미나. 아직 기록이 없으면(옛 저장분 포함) 기본 최대치로 가득 찬 값이다.
    pub fn stamina_or_full(&self) -> Stamina {
        self.stamina.unwrap_or(Stamina::full(BASE_STAMINA_MAX))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_is_clamped() {
        let stamina = Stamina {
            current: 10,
            max: 20,
        };
        assert_eq!(stamina.drained(15).current, 0);
        assert!(stamina.drained(10).is_empty());
        assert_eq!(stamina.recovered(15).current, 20);
        assert_eq!(stamina.recovered(u32::MAX).current, 20);
        assert_eq!(Stamina::full(7), Stamina { current: 7, max: 7 });
    }
}
