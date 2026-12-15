//! 포획 몬스터의 경험치·레벨 성장 (design/26, D-042 A). 순수 계산이다.

mod constants;
mod xp;

pub use constants::MONSTER_XP_PERCENT;
pub use xp::{
    XpGain, grant_xp, is_xp_eligible, level_cap, monster_xp_share, party_xp_percent,
    party_xp_share, xp_ceiling, xp_split,
};

#[cfg(test)]
mod tests;
