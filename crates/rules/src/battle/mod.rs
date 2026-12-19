//! 실시간 틱 전투 시뮬레이션 코어 (헤드리스). 서버 권위·결정적: 시드와 `(틱, 명령)` 로그가 같으면
//! 결과가 같다. 전투 시간은 월드 시계에 반영하지 않으며 틱 번호로만 센다.
//! 플레이어 입력은 `input`(검증)·`direct`(적용), 테이밍 판정은 `tame`, 실행(엔진·워커)은 server#18 이 이 코어를 호출한다.

mod ally_skill;
mod attack;
mod autopilot;
mod config;
pub mod constants;
mod counters;
mod direct;
mod enemy_skill;
mod errors;
mod events;
mod flee;
mod formation;
mod geometry;
mod initiative;
mod input;
mod loadout;
mod logged;
mod look;
mod outcome;
mod policy;
mod range;
mod record;
mod replay;
mod skills;
mod spatial;
pub mod split;
mod state;
mod step;
mod tame;
mod types;
mod unit_skill;
mod withdraw;

pub use attack::{damage, damage_at, hit_chance, hit_chance_at};
pub use config::BattleConfig;
pub use counters::BattleCounters;
pub use errors::BattleError;
pub use events::{BattleEvent, TickResult, UnitFrame};
pub use formation::{FormationError, allowed_cells, cell_center, validate_formation};
pub use geometry::Vec2;
pub use input::{Accepted, BattleCommand, CommandError, validate_command};
pub use loadout::{AbilityGrant, SkillLoadout};
pub use logged::LoggedCommand;
pub use look::UnitLook;
pub use outcome::{
    BattleOutcome, BattleReward, DefeatPenalty, RewardLedger, experience_after_defeat,
};
pub use policy::{AutoPolicy, TargetRule};
pub use range::{line_attack_range, weapon_attack_range};
pub use record::UnitRecord;
pub use replay::{replay, replay_logged};
pub use skills::{
    Ability, AbilityCooldown, AbilitySpec, Cooldowns, fireball_damage, strike_damage,
    strike_damage_at,
};
pub use state::{BattleState, Combatant, start_battle};
pub use step::{step, step_logged};
pub use types::{BattleId, BattleParticipant, BattleSetup, Bounty, Side, Temper, Tick, UnitCombat};

#[cfg(test)]
mod tests;
