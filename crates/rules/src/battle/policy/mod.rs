//! 자동 행동 정책: 입력이 없을 때 유닛이 하는 행동. 프리셋은 정책 데이터의 기본 묶음이다.

mod data;
mod decide;
mod presets;
mod target;

pub use data::{AutoPolicy, TargetRule};
pub(super) use decide::{Action, decide};
pub(super) use target::{choose as choose_target, nearest_enemy};
