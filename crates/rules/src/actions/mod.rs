//! 행동 후보 생성. 엔진이 위치·상태를 검사해 만든 후보가 유일한 선택지이며,
//! AI 는 이 목록을 정렬·묘사만 할 수 있고 후보를 추가할 수 없다 (11 문서 § 행동 선택지 생성 규칙).

mod army;
mod available;
mod combat;
mod exploration;
mod types;

pub use available::available_actions;
pub use combat::{battle_options, battle_options_for};
pub use types::{
    ActionContext, ActionOption, ArmyOption, Availability, CombatAction, CombatOption, InfoView,
};

#[cfg(test)]
mod tests;
