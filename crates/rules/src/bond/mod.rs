//! 포획 몬스터 유대감 규칙 (design/26, D-043 C). 순수 계산이다.
//!
//! 사기가 내려갈 때는 하락량을 [`soften_morale_drop`] 에 통과시킨다 (정산은 `army::upkeep`).

mod constants;
mod rules;

pub use constants::{BOND_MAX, BOND_MIN};
pub use rules::{
    BondChange, BondEvent, apply_bond_event, apply_bond_event_boosted, bond_delta,
    soften_morale_drop,
};

#[cfg(test)]
mod tests;
