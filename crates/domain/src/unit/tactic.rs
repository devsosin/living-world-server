//! 위임 전투의 전술 프리셋.

use serde::{Deserialize, Serialize};

/// 전술 프리셋 3종. 전투 시작 전에 고르며 균형이 기본이다 (design/05).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tactic {
    Attack,
    #[default]
    Balanced,
    Retreat,
}
