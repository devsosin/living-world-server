//! 식별자·진영 변환.

use living_world_rules::battle as rules;

use super::super::id::{BattleId, BattleSide};

impl From<rules::BattleId> for BattleId {
    fn from(id: rules::BattleId) -> BattleId {
        BattleId(id.0)
    }
}

impl From<rules::Side> for BattleSide {
    fn from(side: rules::Side) -> BattleSide {
        match side {
            rules::Side::Allied => BattleSide::Allied,
            rules::Side::Hostile => BattleSide::Hostile,
        }
    }
}
